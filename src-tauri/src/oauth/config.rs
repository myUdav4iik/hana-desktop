use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OAuthConfig {
    pub base_uri: String,
    pub client_id: String,
    pub redirect_uri: String,
    pub scope: String,
}

impl OAuthConfig {
    /// Create a new OAuth configuration
    pub fn new(base_uri: String) -> Self {
        let client_id = if base_uri.contains("localhost") {
            "hana-desktop-dev".to_string()
        } else {
            "hana-desktop".to_string()
        };

        let redirect_uri = if base_uri.contains("localhost") {
            "hanassh-dev://callback".to_string()
        } else {
            "hanassh://callback".to_string()
        };

        Self {
            base_uri,
            client_id,
            redirect_uri,
            scope: "profile".to_string(),
        }
    }

    /// Get the authorization endpoint URL
    pub fn authorization_endpoint(&self) -> String {
        format!("{}/api/v1/oauth/authorize", self.base_uri)
    }

    /// Get the token endpoint URL
    pub fn token_endpoint(&self) -> String {
        format!("{}/api/v1/oauth/token", self.base_uri)
    }

    /// Get the userinfo endpoint URL
    pub fn userinfo_endpoint(&self) -> String {
        format!("{}/api/v1/oauth/userinfo", self.base_uri)
    }

    /// Get the revoke endpoint URL
    pub fn revoke_endpoint(&self) -> String {
        format!("{}/api/v1/oauth/revoke", self.base_uri)
    }

    /// Load configuration from environment or use defaults
    /// Checks build-time env var first, then runtime, then defaults to production
    pub fn load() -> Self {
        // First check build-time environment variable (set during cargo build)
        let base_uri = option_env!("HANA_BASE_URI")
            .map(|s| s.to_string())
            // Then check runtime environment variable
            .or_else(|| std::env::var("HANA_BASE_URI").ok())
            // Finally default to production
            .unwrap_or_else(|| "https://hanassh.com".to_string());

        Self::new(base_uri)
    }

    /// Load development configuration
    pub fn development() -> Self {
        Self::new("http://localhost:3000".to_string())
    }

    /// Load production configuration
    pub fn production() -> Self {
        Self::new("https://hanassh.com".to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_production_config() {
        let config = OAuthConfig::production();
        assert_eq!(config.client_id, "hana-desktop");
        assert_eq!(config.redirect_uri, "hanassh://callback");
        assert_eq!(config.authorization_endpoint(), "https://hanassh.com/api/v1/oauth/authorize");
    }

    #[test]
    fn test_development_config() {
        let config = OAuthConfig::development();
        assert_eq!(config.client_id, "hana-desktop-dev");
        assert_eq!(config.redirect_uri, "hanassh-dev://callback");
        assert_eq!(config.token_endpoint(), "http://localhost:3000/api/v1/oauth/token");
    }
}
