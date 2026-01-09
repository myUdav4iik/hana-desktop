use super::types::{OAuthTokens, UserInfo};
use keyring::Entry;
use serde_json;

const SERVICE_NAME: &str = "com.hanassh.desktop";
const ACCESS_TOKEN_KEY: &str = "oauth_access_token";
const REFRESH_TOKEN_KEY: &str = "oauth_refresh_token";
const USER_INFO_KEY: &str = "oauth_user_info";

/// Secure token storage using system keychain/credential manager
pub struct TokenStorage;

impl TokenStorage {
    /// Store access token securely
    pub fn store_access_token(access_token: &str) -> Result<(), String> {
        let entry = Entry::new(SERVICE_NAME, ACCESS_TOKEN_KEY)
            .map_err(|e| format!("Failed to create keyring entry: {}", e))?;

        entry
            .set_password(access_token)
            .map_err(|e| format!("Failed to store access token: {}", e))
    }

    /// Retrieve access token
    pub fn get_access_token() -> Result<String, String> {
        let entry = Entry::new(SERVICE_NAME, ACCESS_TOKEN_KEY)
            .map_err(|e| format!("Failed to create keyring entry: {}", e))?;

        entry
            .get_password()
            .map_err(|e| format!("Failed to retrieve access token: {}", e))
    }

    /// Store refresh token securely
    pub fn store_refresh_token(refresh_token: &str) -> Result<(), String> {
        let entry = Entry::new(SERVICE_NAME, REFRESH_TOKEN_KEY)
            .map_err(|e| format!("Failed to create keyring entry: {}", e))?;

        entry
            .set_password(refresh_token)
            .map_err(|e| format!("Failed to store refresh token: {}", e))
    }

    /// Retrieve refresh token
    pub fn get_refresh_token() -> Result<String, String> {
        let entry = Entry::new(SERVICE_NAME, REFRESH_TOKEN_KEY)
            .map_err(|e| format!("Failed to create keyring entry: {}", e))?;

        entry
            .get_password()
            .map_err(|e| format!("Failed to retrieve refresh token: {}", e))
    }

    /// Store OAuth tokens
    pub fn store_tokens(tokens: &OAuthTokens) -> Result<(), String> {
        Self::store_access_token(&tokens.access_token)?;

        if let Some(ref refresh_token) = tokens.refresh_token {
            Self::store_refresh_token(refresh_token)?;
        }

        Ok(())
    }

    /// Store user info
    pub fn store_user_info(user_info: &UserInfo) -> Result<(), String> {
        let entry = Entry::new(SERVICE_NAME, USER_INFO_KEY)
            .map_err(|e| format!("Failed to create keyring entry: {}", e))?;

        let json = serde_json::to_string(user_info)
            .map_err(|e| format!("Failed to serialize user info: {}", e))?;

        entry
            .set_password(&json)
            .map_err(|e| format!("Failed to store user info: {}", e))
    }

    /// Retrieve user info
    pub fn get_user_info() -> Result<UserInfo, String> {
        let entry = Entry::new(SERVICE_NAME, USER_INFO_KEY)
            .map_err(|e| format!("Failed to create keyring entry: {}", e))?;

        let json = entry
            .get_password()
            .map_err(|e| format!("Failed to retrieve user info: {}", e))?;

        serde_json::from_str(&json)
            .map_err(|e| format!("Failed to deserialize user info: {}", e))
    }

    /// Store a Vault's password (by Vault UID)
    pub fn store_vault_password(vault_uid: &str, password: &str) -> Result<(), String> {
        let entry = Entry::new(SERVICE_NAME, &format!("vault_password_{}", vault_uid))
            .map_err(|e| format!("Failed to create keyring entry: {}", e))?;

        entry
            .set_password(password)
            .map_err(|e| format!("Failed to store vault password: {}", e))
    }

    /// Retrieve a Vault's password (by Vault UID)
    pub fn get_vault_password(vault_uid: &str) -> Result<String, String> {
        let entry = Entry::new(SERVICE_NAME, &format!("vault_password_{}", vault_uid))
            .map_err(|e| format!("Failed to create keyring entry: {}", e))?;

        entry
            .get_password()
            .map_err(|e| format!("Failed to retrieve vault password: {}", e))
    }

    /// Clear all stored tokens and user data
    pub fn clear_all() -> Result<(), String> {
        // Clear access token
        if let Ok(entry) = Entry::new(SERVICE_NAME, ACCESS_TOKEN_KEY) {
            let _ = entry.delete_credential();
        }

        // Clear refresh token
        if let Ok(entry) = Entry::new(SERVICE_NAME, REFRESH_TOKEN_KEY) {
            let _ = entry.delete_credential();
        }

        // Clear user info
        if let Ok(entry) = Entry::new(SERVICE_NAME, USER_INFO_KEY) {
            let _ = entry.delete_credential();
        }

        Ok(())
    }

    /// Check if user is authenticated (has valid tokens)
    pub fn is_authenticated() -> bool {
        Self::get_access_token().is_ok()
    }
}
