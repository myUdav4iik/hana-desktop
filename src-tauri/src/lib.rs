/*
    Hana is a modern, fast and beautiful desktop SSH client made
    in Tauri and Svelte.

    Copyright (C) 2026  Maciej "mcjk" Gomoła

    This program is free software: you can redistribute it and/or modify
    it under the terms of the GNU General Public License as published by
    the Free Software Foundation, either version 3 of the License, or
    (at your option) any later version.

    This program is distributed in the hope that it will be useful,
    but WITHOUT ANY WARRANTY; without even the implied warranty of
    MERCHANTABILITY or FITNESS FOR A PARTICULAR PURPOSE.  See the
    GNU General Public License for more details.

    You should have received a copy of the GNU General Public License
    along with this program.  If not, see <https://www.gnu.org/licenses/>.

    You can contact the legal owner of this software through e-mail at
    <me@mcjk.cc>.
*/

use std::sync::Arc;
use tauri::{
    menu::{Menu, MenuItem},
    tray::TrayIconBuilder,
    Emitter, Manager, TitleBarStyle, WebviewUrl, WebviewWindowBuilder,
};
use tauri_plugin_deep_link::DeepLinkExt;
use tauri_plugin_store::StoreExt;
use tokio::sync::Mutex;

mod agent;
mod commands;
mod keystore;
mod oauth;
mod security;
mod ssh;
mod utils;
mod vault;

use commands::agent_commands::AgentManagerState;
use commands::auth_commands::AuthState;
use commands::pty_commands::{PtyManager, PtyManagerState};
use commands::serial_commands::{SerialManager, SerialManagerState};
use commands::ssh_commands::SSHManagerState;
use commands::vault_commands::KeyStoreManagerState;
use commands::notification_commands::{NotificationManager, NotificationState};

use oauth::OAuthConfig;
use ssh::manager::SSHManager;

use security::UniversalEncryption;

// Learn more about Tauri commands at https://tauri.app/develop/calling-rust/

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
                            "errorDescription": error_description
                        }),
                    );
                }
            }
        }
    }
}

fn open_default_window(app: &tauri::AppHandle) {
    if app.webview_windows().len() > 0 {
        app.webview_windows()
            .values()
            .next()
            .unwrap()
            .show()
            .unwrap();
        return;
    }

    let store = app
        .store("preferences.json")
        .map_err(|e| hana_vault::VaultError::NotFound(e.to_string()));

    let width = store
        .as_ref()
        .ok()
        .and_then(|s| s.get("windowSizeX"))
        .and_then(|v| v.as_f64())
        .unwrap_or(1150.0);

    let height = store
        .as_ref()
        .ok()
        .and_then(|s| s.get("windowSizeY"))
        .and_then(|v| v.as_f64())
        .unwrap_or(650.0);

    #[cfg(target_os = "macos")]
    let win_builder = WebviewWindowBuilder::new(app, "main", WebviewUrl::default())
        .title("Hana")
        .inner_size(width, height)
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
        .inner_size(width, height)
        .min_inner_size(700.0, 445.0)
        .resizable(true)
        .decorations(false)
        .accept_first_mouse(true);

    #[cfg(any(windows, target_os = "linux"))]
    let win_builder = WebviewWindowBuilder::new(app, "main", WebviewUrl::default())
        .title("Hana")
        .inner_size(width, height)
        .min_inner_size(700.0, 445.0)
        .resizable(true)
        .decorations(false)
        .accept_first_mouse(true);

    let _window = win_builder.build().map_err(|e| {
        eprintln!("Failed to build the window: {}", e);
        e
    });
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
            } else {
                open_default_window(app);
            }
        }))
        .plugin(tauri_plugin_deep_link::init())
        .on_window_event(|window, event| match event {
            tauri::WindowEvent::Resized(size) => {
                if let Ok(store) = window.app_handle().store("preferences.json") {
                    store.set("windowSizeX", size.width);
                    store.set("windowSizeY", size.height);
                }
            }
            _ => {}
        })
        .on_menu_event(|app, event| match event.id().as_ref() {
            "quit" => {
                app.exit(0);
            }
            "open" => {
                open_default_window(app);
            }
            _ => {}
        })
        .setup(|app| {
            use tauri::Manager;

            use crate::commands::VaultManagerState;

            let quit_i = MenuItem::with_id(app, "quit", "Quit", true, None::<&str>)?;
            let open_i = MenuItem::with_id(app, "open", "Open Hana", true, None::<&str>)?;
            let menu = Menu::with_items(app, &[&open_i, &quit_i])?;

            let tray = TrayIconBuilder::new()
                .icon(app.default_window_icon().unwrap().clone())
                .menu(&menu)
                .build(app)?;

            let start_urls = match app.deep_link().get_current() {
                Ok(urls) => urls,
                Err(e) => {
                    println!("Failed to get current deep link: {}", e);
                    None
                }
            };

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
            let ssh_manager_state = Arc::new(Mutex::new(ssh_manager)) as SSHManagerState;
            app.manage(ssh_manager_state.clone());

            // Create a Vault manager and manage its state
            let vault_manager = vault::manager::VaultManager::new();
            app.manage(Arc::new(Mutex::new(vault_manager)) as VaultManagerState);

            // Initialize KeyStore manager
            let keystore_manager = keystore::KeyStoreManager::init(app.handle())
                .expect("Failed to initialize KeyStore");
            app.manage(Arc::new(Mutex::new(keystore_manager)) as KeyStoreManagerState);

            // Create PTY manager for local terminals
            let pty_manager = Arc::new(Mutex::new(PtyManager::new())) as PtyManagerState;
            app.manage(pty_manager.clone());

            // Create Serial manager for serial port connections
            let serial_manager = Arc::new(Mutex::new(SerialManager::new())) as SerialManagerState;
            app.manage(serial_manager);

            // Create Agent manager with SSH and PTY manager references
            let agent_manager = AgentManagerState::new(ssh_manager_state, pty_manager);
            app.manage(agent_manager);

            let notification_manager = NotificationManager::new();
            app.manage(NotificationState(Arc::new(notification_manager)));

            app.manage(AuthState::new(OAuthConfig::load()));

            #[cfg(any(windows, target_os = "linux"))]
            {
                use tauri_plugin_deep_link::DeepLinkExt;
                if let Err(e) = app.deep_link().register_all() {
                    println!("Failed to register deep link: {}", e);
                }
            }

            open_default_window(app.handle());

            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            commands::misc_commands::platform,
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
            commands::vault_commands::list_vaults,
            commands::vault_commands::create_vault,
            commands::vault_commands::select_vault,
            commands::agent_commands::get_ai_config,
            commands::agent_commands::set_ai_config,
            commands::agent_commands::check_ai_available,
            commands::agent_commands::start_agent_session,
            commands::agent_commands::send_agent_message,
            commands::agent_commands::clear_agent_history,
            commands::agent_commands::stop_agent_session,
            commands::agent_commands::feed_agent_terminal_output,
            commands::agent_commands::submit_agent_user_input,
            commands::vault_commands::check_vault_password_exists,
            commands::vault_commands::remove_vault_from_keystore,
            commands::vault_commands::get_selected_vault_id,
            commands::vault_commands::lock_vault,
            commands::vault_commands::get_hosts,
            commands::vault_commands::get_host,
            commands::vault_commands::add_host,
            commands::vault_commands::update_host,
            commands::vault_commands::delete_host,
            commands::vault_commands::get_credentials,
            commands::vault_commands::add_credential,
            commands::vault_commands::delete_credential,
            commands::vault_commands::get_host_credentials,
            commands::vault_commands::link_credential_to_host,
            commands::vault_commands::unlink_credential_from_host,
            commands::pty_commands::create_local_pty,
            commands::pty_commands::write_to_pty,
            commands::pty_commands::resize_pty,
            commands::pty_commands::close_pty,
            commands::serial_commands::list_serial_ports,
            commands::serial_commands::open_serial_port,
            commands::serial_commands::write_to_serial,
            commands::serial_commands::close_serial_port,
            commands::serial_commands::get_common_baud_rates,
            commands::serial_commands::get_data_bits_options,
            commands::serial_commands::get_stop_bits_options,
            commands::serial_commands::get_parity_options,
            commands::serial_commands::get_flow_control_options,
            commands::serial_commands::get_charset_options,
            commands::notification_commands::get_notifications,
            commands::notification_commands::mark_as_read,
            commands::notification_commands::clear_notifications,
            commands::notification_commands::send_notification,
        ])
        .plugin(tauri_plugin_store::Builder::default().build())
        .plugin(tauri_plugin_dialog::init())
        .build(tauri::generate_context!())
        .expect("error while running tauri application")
        .run(|_app_handle, event| match event {
            tauri::RunEvent::ExitRequested { api, code, .. } => {
                if code.is_none() {
                    api.prevent_exit();
                } else {
                    println!("exit code: {:?}", code);
                }
            }
            #[cfg(target_os = "macos")]
            tauri::RunEvent::Reopen {
                has_visible_windows,
                ..
            } => {
                if !has_visible_windows {
                    open_default_window(&_app_handle);
                }
            }
            _ => {
                // println!("event: {:?}", event);
            }
        });
}
