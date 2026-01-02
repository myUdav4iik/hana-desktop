use super::config::OAuthConfig;
use super::pkce::{generate_code_challenge, generate_code_verifier, generate_state};
use super::storage::TokenStorage;
use super::types::{
    OAuthState, OAuthTokens, RefreshTokenRequest, RevokeTokenRequest, TokenExchangeRequest,
    UserInfo,
};
use reqwest;
use url::Url;

/// OAuth client for handling the authentication flow
pub struct OAuthClient {
    config: OAuthConfig,
    http_client: reqwest::Client,
}

impl OAuthClient {
    /// Create a new OAuth client with the given configuration
    pub fn new(config: OAuthConfig) -> Self {
        Self {
            config,
            http_client: reqwest::Client::new(),
        }
    }

    /// Generate authorization URL and return it along with the OAuth state
    pub fn build_authorization_url(&self) -> Result<(String, OAuthState), String> {
        let code_verifier = generate_code_verifier();
        let code_challenge = generate_code_challenge(&code_verifier);
        let state = generate_state();

        let mut auth_url = Url::parse(&self.config.authorization_endpoint())
            .map_err(|e| format!("Invalid authorization endpoint: {}", e))?;

        auth_url
            .query_pairs_mut()
            .append_pair("response_type", "code")
            .append_pair("client_id", &self.config.client_id)
            .append_pair("redirect_uri", &self.config.redirect_uri)
            .append_pair("code_challenge", &code_challenge)
            .append_pair("code_challenge_method", "S256")
            .append_pair("state", &state)
            .append_pair("scope", &self.config.scope);

        let oauth_state = OAuthState {
            code_verifier,
            state: state.clone(),
        };

        Ok((auth_url.to_string(), oauth_state))
    }

    /// Exchange authorization code for tokens
    pub async fn exchange_code_for_tokens(
        &self,
        code: &str,
        code_verifier: &str,
    ) -> Result<OAuthTokens, String> {
        let request = TokenExchangeRequest {
            grant_type: "authorization_code".to_string(),
            code: code.to_string(),
            code_verifier: code_verifier.to_string(),
            client_id: self.config.client_id.clone(),
            redirect_uri: self.config.redirect_uri.clone(),
        };

        dbg!("{}", &request);

        let response = self
            .http_client
            .post(&self.config.token_endpoint())
            .json(&request)
            .send()
            .await
            .map_err(|e| format!("Failed to send token request: {}", e))?;

        if !response.status().is_success() {
            let error_text = response
                .text()
                .await
                .unwrap_or_else(|_| "Unknown error".to_string());
            return Err(format!("Token exchange failed: {}", error_text));
        }

        let body_text = response.text().await.unwrap_or_default();

        dbg!("{}", &body_text);

        let tokens: OAuthTokens = serde_json::from_str(&body_text)
            .map_err(|e| format!("Failed to parse token response: {}", e))?;

        // Store tokens securely
        TokenStorage::store_tokens(&tokens)?;

        Ok(tokens)
    }

    /// Refresh access token using refresh token
    pub async fn refresh_access_token(&self) -> Result<OAuthTokens, String> {
        let refresh_token = TokenStorage::get_refresh_token()?;

        let request = RefreshTokenRequest {
            grant_type: "refresh_token".to_string(),
            refresh_token,
            client_id: self.config.client_id.clone(),
        };

        let response = self
            .http_client
            .post(&self.config.token_endpoint())
            .json(&request)
            .send()
            .await
            .map_err(|e| format!("Failed to send refresh request: {}", e))?;

        if !response.status().is_success() {
            let error_text = response
                .text()
                .await
                .unwrap_or_else(|_| "Unknown error".to_string());
            return Err(format!("Token refresh failed: {}", error_text));
        }

        let tokens: OAuthTokens = response
            .json()
            .await
            .map_err(|e| format!("Failed to parse token response: {}", e))?;

        // Update stored access token
        TokenStorage::store_access_token(&tokens.access_token)?;

        Ok(tokens)
    }

    /// Fetch user information using access token
    pub async fn fetch_user_info(&self) -> Result<UserInfo, String> {
        let access_token = TokenStorage::get_access_token()?;

        let response = self
            .http_client
            .get(&self.config.userinfo_endpoint())
            .header("Authorization", format!("Bearer {}", access_token))
            .send()
            .await
            .map_err(|e| format!("Failed to fetch user info: {}", e))?;

        if !response.status().is_success() {
            let error_text = response
                .text()
                .await
                .unwrap_or_else(|_| "Unknown error".to_string());
            return Err(format!("Failed to fetch user info: {}", error_text));
        }

        let body = response
            .text()
            .await
            .map_err(|e| format!("Failed to read response: {}", e))?;
        let user_info: UserInfo =
            serde_json::from_str(&body).map_err(|e| format!("Failed to parse JSON: {}", e))?;

        dbg!("{}", &body);

        // Store user info
        TokenStorage::store_user_info(&user_info)?;

        Ok(user_info)
    }

    /// Revoke a token (access or refresh)
    pub async fn revoke_token(&self, token: &str, token_type_hint: &str) -> Result<(), String> {
        let request = RevokeTokenRequest {
            token: token.to_string(),
            token_type_hint: token_type_hint.to_string(),
            client_id: self.config.client_id.clone(),
        };

        let response = self
            .http_client
            .post(&self.config.revoke_endpoint())
            .json(&request)
            .send()
            .await
            .map_err(|e| format!("Failed to revoke token: {}", e))?;

        if !response.status().is_success() {
            let error_text = response
                .text()
                .await
                .unwrap_or_else(|_| "Unknown error".to_string());
            return Err(format!("Token revocation failed: {}", error_text));
        }

        Ok(())
    }

    /// Logout - revoke tokens and clear stored data
    pub async fn logout(&self) -> Result<(), String> {
        // Try to revoke refresh token
        if let Ok(refresh_token) = TokenStorage::get_refresh_token() {
            let _ = self.revoke_token(&refresh_token, "refresh_token").await;
        }

        // Try to revoke access token
        if let Ok(access_token) = TokenStorage::get_access_token() {
            let _ = self.revoke_token(&access_token, "access_token").await;
        }

        // Clear all stored tokens and user data
        TokenStorage::clear_all()?;

        Ok(())
    }
}
