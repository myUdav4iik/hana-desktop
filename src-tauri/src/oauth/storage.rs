use crate::security::credentials::{delete, retrieve, store};

use super::types::{OAuthTokens, UserInfo};
use serde_json;

const ACCESS_TOKEN_KEY: &str = "oauth_access_token";
const REFRESH_TOKEN_KEY: &str = "oauth_refresh_token";
const USER_INFO_KEY: &str = "oauth_user_info";

/// Secure token storage using system keychain/credential manager
pub struct TokenStorage;

impl TokenStorage {
    /// Store access token securely
    pub fn store_access_token(access_token: &str) -> Result<(), String> {
        store(ACCESS_TOKEN_KEY, Some(access_token))
    }

    /// Retrieve access token
    pub fn get_access_token() -> Result<String, String> {
        retrieve(ACCESS_TOKEN_KEY)
    }

    /// Store refresh token securely
    pub fn store_refresh_token(refresh_token: &str) -> Result<(), String> {
        store(REFRESH_TOKEN_KEY, Some(refresh_token))
    }

    /// Retrieve refresh token
    pub fn get_refresh_token() -> Result<String, String> {
        retrieve(REFRESH_TOKEN_KEY)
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
        store(USER_INFO_KEY, None)?;

        let json = serde_json::to_string(user_info)
            .map_err(|e| format!("Failed to serialize user info: {}", e))?;

        store(USER_INFO_KEY, Some(json.as_str()))
    }

    /// Retrieve user info
    pub fn get_user_info() -> Result<UserInfo, String> {
        let json = retrieve(USER_INFO_KEY).map_err(|e| format!("Failed to retrieve user information: {}", e))?;

        serde_json::from_str(&json)
            .map_err(|e| format!("Failed to deserialize user info: {}", e))
    }

    /// Store a Vault's password (by Vault UID)
    pub fn store_vault_password(vault_uid: &str, password: &str) -> Result<(), String> {
        store(&format!("vault_password_{}", vault_uid), Some(password))
    }

    /// Retrieve a Vault's password (by Vault UID)
    pub fn get_vault_password(vault_uid: &str) -> Result<String, String> {
        retrieve(&format!("vault_password_{}", vault_uid))
    }

    /// Clear all stored tokens and user data
    pub fn clear_all() -> Result<(), String> {
        // Clear access token
        delete(ACCESS_TOKEN_KEY);

        // Clear refresh token
        delete(REFRESH_TOKEN_KEY);

        // Clear user info
        delete(USER_INFO_KEY);

        Ok(())
    }

    /// Check if user is authenticated (has valid tokens)
    pub fn is_authenticated() -> bool {
        Self::get_access_token().is_ok()
    }
}
