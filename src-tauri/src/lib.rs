use std::sync::Arc;
use tauri::{Emitter, TitleBarStyle, WebviewUrl, WebviewWindowBuilder, Manager};
use tauri_plugin_deep_link::DeepLinkExt;
use tokio::sync::Mutex;

mod commands;
mod oauth;
mod ssh;
mod vault;

use commands::auth_commands::AuthState;
use commands::ssh_commands::SSHManagerState;
use commands::vault_commands::VaultManagerState;
use commands::workspace_commands::{WorkspaceManager, WorkspaceManagerState};
use oauth::OAuthConfig;
use ssh::manager::SSHManager;
use vault::manager::VaultManager;

// Learn more about Tauri commands at https://tauri.app/develop/calling-rust/
#[tauri::command]
fn platform() -> String {
    return std::env::consts::OS.to_string();
}

#[cfg(mobile)]
#[tauri::mobile_entry_point]
pub fn run() {
    let mut builder = tauri::Builder::default().plugin(tauri_plugin_store::Builder::new().build());

    #[cfg(desktop)]
    {
        builder = builder.plugin(tauri_plugin_single_instance::init(|_app, argv, _cwd| {
          println!("a new app instance was opened with {argv:?} and the deep link event was already triggered");
          // when defining deep link schemes at runtime, you must also check `argv` here
        }));
    }

    builder = builder.plugin(tauri_plugin_deep_link::init());
}

fn handle_runtime_deep_link(app: &tauri::AppHandle, urls: Vec<tauri::Url>) {
    // Handle the deep link URL as needed
    for url in urls {
        println!("Received deep link URL at runtime: {}", url);

        // Check if this is an OAuth callback
        if url.scheme() == "hanassh" || url.scheme() == "hanassh-dev" {
            if url.host_str() == Some("callback") {
                // Extract OAuth parameters
                let query_pairs: std::collections::HashMap<String, String> = url
                    .query_pairs()
                    .map(|(k, v)| (k.to_string(), v.to_string()))
                    .collect();

                if let Some(code) = query_pairs.get("code") {
                    let state = query_pairs.get("state").cloned().unwrap_or_default();

                    // Emit event to frontend with OAuth callback data
                    let _ = app.emit_to(
                        tauri::EventTarget::app(),
                        "oauth-callback",
                        serde_json::json!({
                            "code": code,
                            "state": state
                        }),
                    );
                } else if let Some(error) = query_pairs.get("error") {
                    let error_description = query_pairs
                        .get("error_description")
                        .cloned()
                        .unwrap_or_else(|| "Unknown error".to_string());

                    // Emit error event to frontend
                    let _ = app.emit_to(
                        tauri::EventTarget::app(),
                        "oauth-error",
                        serde_json::json!({
                            "error": error,
                            "error_description": error_description
                        }),
                    );
                }
            }
        }
    }
}

#[cfg(desktop)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, args, cwd| {
            // This callback runs when a second instance is attempted
            println!("A second instance was opened with args: {:?}", args);
            println!("Working directory: {}", cwd);

            // Focus the existing window
            if let Some(window) = app.get_webview_window("main") {
                let _ = window.set_focus();
                let _ = window.unminimize();
            }
        }))
        .plugin(tauri_plugin_deep_link::init())
        .setup(|app| {
            use tauri::Manager;

            let start_urls = app.deep_link().get_current()?;
            if let Some(urls) = start_urls {
                // app was likely started by a deep link
                println!("deep link URLs: {:?}", urls);
            }

            let app_handle = app.handle().clone();
            app.deep_link().on_open_url(move |event| {
                handle_runtime_deep_link(&app_handle, event.urls());
            });

            // Create SSH manager and start event bridge
            let ssh_manager = SSHManager::new();
            ssh_manager.start_event_bridge(app.handle().clone());
            app.manage(Arc::new(Mutex::new(ssh_manager)) as SSHManagerState);

            app.manage(AuthState::new(OAuthConfig::load()));
            app.manage(Arc::new(std::sync::Mutex::new(WorkspaceManager::new())) as WorkspaceManagerState);

            // Create Vault manager
            app.manage(Arc::new(Mutex::new(VaultManager::new())) as VaultManagerState);

            #[cfg(target_os = "macos")]
            let win_builder = WebviewWindowBuilder::new(app, "main", WebviewUrl::default())
                .title("Hana")
                .inner_size(1000.0, 600.0)
                .min_inner_size(700.0, 445.0)
                .resizable(true)
                .decorations(true)
                .title_bar_style(TitleBarStyle::Overlay)
                .hidden_title(true)
                .accept_first_mouse(true)
                .traffic_light_position(tauri::LogicalPosition::new(10.0, 26.0));

            #[cfg(target_os = "windows")]
            let win_builder = WebviewWindowBuilder::new(app, "main", WebviewUrl::default())
                .title("Hana")
                .inner_size(1000.0, 600.0)
                .min_inner_size(700.0, 445.0)
                .resizable(true)
                .decorations(false)
                .accept_first_mouse(true);

            #[cfg(any(windows, target_os = "linux"))]
            {
                use tauri_plugin_deep_link::DeepLinkExt;
                app.deep_link().register_all()?;
            }

            let _window = win_builder.build().map_err(|e| {
                eprintln!("Failed to build the window: {}", e);
                e
            })?;

            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            platform,
            commands::misc_commands::open_url,

            commands::ssh_commands::create_ssh_connection,
            commands::ssh_commands::connect_ssh,
            commands::ssh_commands::disconnect_ssh,
            commands::ssh_commands::remove_ssh_connection,
            commands::ssh_commands::get_connection_state,
            commands::ssh_commands::list_connection_states,
            commands::ssh_commands::create_ssh_channel,
            commands::ssh_commands::request_pty,
            commands::ssh_commands::request_shell,
            commands::ssh_commands::send_terminal_input,
            commands::ssh_commands::resize_terminal,
            commands::ssh_commands::close_ssh_channel,
            commands::ssh_commands::list_ssh_connections,
            commands::ssh_commands::create_terminal_session,
            commands::ssh_commands::send_terminal_input_to_session,
            commands::ssh_commands::resize_terminal_session,
            commands::ssh_commands::close_terminal_session,
            commands::ssh_commands::get_terminal_session,
            commands::ssh_commands::list_terminal_sessions,

            commands::auth_commands::start_oauth_login,
            commands::auth_commands::handle_oauth_callback,
            commands::auth_commands::is_authenticated,
            commands::auth_commands::get_user_info,
            commands::auth_commands::fetch_fresh_user_info,
            commands::auth_commands::refresh_token,
            commands::auth_commands::validate_session,
            commands::auth_commands::logout,
            commands::auth_commands::get_authorization_status,
            commands::auth_commands::debug_trigger_oauth_callback,

            commands::workspace_commands::get_workspaces,
            commands::workspace_commands::add_workspace,
            commands::workspace_commands::remove_workspace,
            commands::workspace_commands::set_active_workspace,
            commands::workspace_commands::get_active_workspace,
            commands::workspace_commands::load_workspace,
            commands::workspace_commands::save_workspaces,
            commands::workspace_commands::load_workspaces_from_storage,

            commands::vault_commands::create_vault,
            commands::vault_commands::load_vault_from_file,
            commands::vault_commands::sync_cloud_vaults,
            commands::vault_commands::sync_vault,
            commands::vault_commands::resolve_vault_conflict,
            commands::vault_commands::list_vaults,
            commands::vault_commands::get_vault_state,
            commands::vault_commands::delete_vault,
            commands::vault_commands::mark_vault_dirty,
            commands::vault_commands::get_vault_credentials,
            commands::vault_commands::get_vault_hosts,
            commands::vault_commands::add_vault_credential,
            commands::vault_commands::add_vault_host,
            commands::vault_commands::update_vault_credential,
            commands::vault_commands::delete_vault_credential,
            commands::vault_commands::update_vault_host,
            commands::vault_commands::delete_vault_host
        ])
        .plugin(tauri_plugin_store::Builder::default().build())
        .plugin(tauri_plugin_dialog::init())
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
