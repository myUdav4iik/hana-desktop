use crate::oauth::{OAuthClient, OAuthConfig, OAuthState, TokenStorage, UserInfo};
use std::sync::{Arc, Mutex};
use tauri::State;

/// Shared OAuth state across the application
pub struct AuthState {
    pub oauth_state: Arc<Mutex<Option<OAuthState>>>,
    pub oauth_client: Arc<OAuthClient>,
}

impl AuthState {
    pub fn new(config: OAuthConfig) -> Self {
        Self {
            oauth_state: Arc::new(Mutex::new(None)),
            oauth_client: Arc::new(OAuthClient::new(config)),
        }
    }
}

/// Start the OAuth login flow - generates authorization URL and opens browser
#[tauri::command]
pub async fn start_oauth_login(state: State<'_, AuthState>) -> Result<String, String> {
    let (auth_url, oauth_state) = state.oauth_client.build_authorization_url()?;

    // Store OAuth state for later validation
    *state.oauth_state.lock().unwrap() = Some(oauth_state);

    println!("Opening browser to URL: {}", auth_url);

    // Open browser to authorization URL
    open::that(&auth_url).map_err(|e| format!("Failed to open browser: {}", e))?;

    Ok(auth_url)
}

/// Handle OAuth callback - exchange code for tokens
#[tauri::command]
pub async fn handle_oauth_callback(
    code: String,
    state_param: String,
    state: State<'_, AuthState>,
) -> Result<UserInfo, String> {
    // Validate state (CSRF protection)
    let stored_state = state
        .oauth_state
        .lock()
        .unwrap()
        .take()
        .ok_or("No OAuth state found")?;

    if state_param != stored_state.state {
        return Err("State mismatch - possible CSRF attack".to_string());
    }

    // Exchange code for tokens
    let _tokens = state
        .oauth_client
        .exchange_code_for_tokens(&code, &stored_state.code_verifier)
        .await?;

    // Fetch user info
    let user_info = state.oauth_client.fetch_user_info().await?;

    Ok(user_info)
}

/// Check if user is authenticated
#[tauri::command]
pub fn is_authenticated() -> Result<bool, String> {
    Ok(TokenStorage::is_authenticated())
}

/// Get current user info from storage
#[tauri::command]
pub async fn get_user_info(state: State<'_, AuthState>) -> Result<UserInfo, String> {
    match TokenStorage::get_user_info() {
        Ok(info) => Ok(info),
        Err(_) => {
            // If missing from storage, try to fetch it from the server
            state.oauth_client.fetch_user_info().await
        }
    }
}

/// Fetch fresh user info from the server and update storage
#[tauri::command]
pub async fn fetch_fresh_user_info(state: State<'_, AuthState>) -> Result<UserInfo, String> {
    state.oauth_client.fetch_user_info().await
}

/// Refresh access token
#[tauri::command]
pub async fn refresh_token(state: State<'_, AuthState>) -> Result<(), String> {
    state.oauth_client.refresh_access_token().await?;
    Ok(())
}

/// Validate the current session and refresh tokens if needed
/// Returns true if the session is valid (or was successfully refreshed), false otherwise
#[tauri::command]
pub async fn validate_session(state: State<'_, AuthState>) -> Result<bool, String> {
    // First check if we have any tokens at all
    if !TokenStorage::is_authenticated() {
        return Ok(false);
    }

    // Try to fetch user info to validate the access token
    match state.oauth_client.fetch_user_info().await {
        Ok(_) => Ok(true),
        Err(_) => {
            // Access token might be expired, try to refresh
            match state.oauth_client.refresh_access_token().await {
                Ok(_) => {
                    // Token refreshed, try fetching user info again
                    match state.oauth_client.fetch_user_info().await {
                        Ok(_) => Ok(true),
                        Err(_) => {
                            // Still failing, session is invalid
                            TokenStorage::clear_all()?;
                            Ok(false)
                        }
                    }
                }
                Err(_) => {
                    // Refresh failed, session is invalid
                    TokenStorage::clear_all()?;
                    Ok(false)
                }
            }
        }
    }
}

/// Logout - revoke tokens and clear stored data
#[tauri::command]
pub async fn logout(state: State<'_, AuthState>) -> Result<(), String> {
    state.oauth_client.logout().await
}

/// Legacy command for compatibility
#[tauri::command]
pub fn get_authorization_status() -> Result<String, String> {
    if TokenStorage::is_authenticated() {
        Ok("Authorized".into())
    } else {
        Ok("Unauthorized".into())
    }
}

/// DEBUG ONLY: Manually trigger OAuth callback event
/// This is useful for dev mode on macOS where deep links don't work
/// Usage: Call with the full callback URL (e.g., "hanassh-dev://callback?code=xxx&state=yyy")
#[tauri::command]
pub fn debug_trigger_oauth_callback(
    app: tauri::AppHandle,
    callback_url: String,
) -> Result<(), String> {
    use tauri::Emitter;

    println!("[DEBUG] Received callback URL: {}", callback_url);

    // Parse the URL
    let url = url::Url::parse(&callback_url)
        .map_err(|e| {
            let error_msg = format!("Invalid URL: {}", e);
            println!("[ERROR] {}", error_msg);
            error_msg
        })?;

    // Extract query parameters
    let query_pairs: std::collections::HashMap<String, String> = url
        .query_pairs()
        .map(|(k, v)| (k.to_string(), v.to_string()))
        .collect();

    println!("[DEBUG] Query parameters: {:?}", query_pairs);

    if let Some(code) = query_pairs.get("code") {
        let state = query_pairs.get("state").cloned().unwrap_or_default();

        println!("[DEBUG] Emitting oauth-callback event with code={}, state={}", code, state);

        // Emit the same event as the deep link handler
        app.emit_to(
            tauri::EventTarget::app(),
            "oauth-callback",
            serde_json::json!({
                "code": code,
                "state": state
            })
        ).map_err(|e| {
            let error_msg = format!("Failed to emit event: {}", e);
            println!("[ERROR] {}", error_msg);
            error_msg
        })?;

        println!("[DEBUG] Successfully emitted oauth-callback event");
        Ok(())
    } else if let Some(error) = query_pairs.get("error") {
        let error_description = query_pairs
            .get("error_description")
            .cloned()
            .unwrap_or_else(|| "Unknown error".to_string());

        println!("[DEBUG] Emitting oauth-error event with error={}, description={}", error, error_description);

        app.emit_to(
            tauri::EventTarget::app(),
            "oauth-error",
            serde_json::json!({
                "error": error,
                "error_description": error_description
            })
        ).map_err(|e| {
            let error_msg = format!("Failed to emit event: {}", e);
            println!("[ERROR] {}", error_msg);
            error_msg
        })?;

        println!("[DEBUG] Successfully emitted oauth-error event");
        Ok(())
    } else {
        let error_msg = "URL must contain either 'code' or 'error' parameter".to_string();
        println!("[ERROR] {}", error_msg);
        Err(error_msg)
    }
}
