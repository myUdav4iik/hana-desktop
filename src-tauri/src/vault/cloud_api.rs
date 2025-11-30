use super::types::{
    ServerVaultListResponse, ServerVaultRequest, ServerVaultResponse, VaultMetadata,
};
use crate::oauth::storage::TokenStorage;
use crate::oauth::config::OAuthConfig;
use base64::{engine::general_purpose, Engine as _};
use reqwest::Client;
use std::time::Duration;

pub struct CloudVaultAPI {
    client: Client,
    base_url: String,
}

impl CloudVaultAPI {
    pub fn new() -> Self {
        let config = OAuthConfig::load();
        let base_url = config.base_uri.clone();

        Self {
            client: Client::builder()
                .timeout(Duration::from_secs(30))
                .build()
                .expect("Failed to create HTTP client"),
            base_url,
        }
    }

    /// Get access token from storage
    fn get_access_token(&self) -> Result<String, String> {
        TokenStorage::get_access_token()
    }

    /// Fetch all vaults (metadata only)
    pub async fn list_vaults(&self) -> Result<Vec<VaultMetadata>, String> {
        let access_token = self.get_access_token()?;

        let response = self
            .client
            .get(format!("{}/api/v1/vaults", self.base_url))
            .header("Authorization", format!("Bearer {}", access_token))
            .send()
            .await
            .map_err(|e| format!("Failed to fetch vaults: {}", e))?;

        if !response.status().is_success() {
            let status = response.status();
            let error_text = response.text().await.unwrap_or_default();
            return Err(format!("Failed to fetch vaults: {} - {}", status, error_text));
        }

        let vault_list: ServerVaultListResponse = response
            .json()
            .await
            .map_err(|e| format!("Failed to parse vaults response: {}", e))?;

        Ok(vault_list.vaults)
    }

    /// Download a specific vault (binary data)
    pub async fn download_vault(&self, vault_id: &str) -> Result<(VaultMetadata, Vec<u8>), String> {
        let access_token = self.get_access_token()?;

        let response = self
            .client
            .get(format!("{}/api/v1/vaults/{}", self.base_url, vault_id))
            .header("Authorization", format!("Bearer {}", access_token))
            .header("Accept", "application/octet-stream")
            .send()
            .await
            .map_err(|e| format!("Failed to download vault: {}", e))?;

        if !response.status().is_success() {
            let status = response.status();
            let error_text = response.text().await.unwrap_or_default();
            return Err(format!("Failed to download vault: {} - {}", status, error_text));
        }

        // Extract metadata from headers
        let name = response
            .headers()
            .get("X-Vault-Name")
            .and_then(|v| v.to_str().ok())
            .unwrap_or("Unnamed Vault")
            .to_string();

        let hash = response
            .headers()
            .get("X-Vault-Hash")
            .and_then(|v| v.to_str().ok())
            .unwrap_or("")
            .to_string();

        let size_bytes = response
            .headers()
            .get("X-Vault-Size")
            .and_then(|v| v.to_str().ok())
            .and_then(|s| s.parse::<u64>().ok())
            .unwrap_or(0);

        // Get binary data
        let encrypted_data = response
            .bytes()
            .await
            .map_err(|e| format!("Failed to read vault data: {}", e))?
            .to_vec();

        // Verify hash
        let computed_hash = Self::compute_sha256(&encrypted_data);
        if computed_hash != hash {
            return Err("Hash mismatch: data corruption detected".to_string());
        }

        let metadata = VaultMetadata {
            id: vault_id.to_string(),
            name,
            hash,
            size_bytes,
            metadata: super::types::VaultCustomMetadata {
                secrets_count: None,
                extra: std::collections::HashMap::new(),
            },
            created_at: None,
            updated_at: None,
            last_synced_at: None,
        };

        Ok((metadata, encrypted_data))
    }

    /// Create a new vault on the server
    pub async fn create_vault(
        &self,
        id: &str,
        name: &str,
        encrypted_data: &[u8],
        metadata: super::types::VaultCustomMetadata,
    ) -> Result<ServerVaultResponse, String> {
        let access_token = self.get_access_token()?;
        let hash = Self::compute_sha256(encrypted_data);
        let data_base64 = general_purpose::STANDARD.encode(encrypted_data);

        let request = ServerVaultRequest {
            id: id.to_string(),
            name: name.to_string(),
            data: data_base64,
            hash,
            current_hash: None,
            metadata,
        };

        let response = self
            .client
            .post(format!("{}/api/v1/vaults", self.base_url))
            .header("Authorization", format!("Bearer {}", access_token))
            .header("Content-Type", "application/json")
            .json(&request)
            .send()
            .await
            .map_err(|e| format!("Failed to create vault: {}", e))?;

        if !response.status().is_success() {
            let status = response.status();
            let error_text = response.text().await.unwrap_or_default();
            return Err(format!("Failed to create vault: {} - {}", status, error_text));
        }

        response
            .json()
            .await
            .map_err(|e| format!("Failed to parse vault response: {}", e))
    }

    /// Update an existing vault
    pub async fn update_vault(
        &self,
        id: &str,
        name: &str,
        encrypted_data: &[u8],
        current_hash: &str,
        metadata: super::types::VaultCustomMetadata,
    ) -> Result<ServerVaultResponse, String> {
        let access_token = self.get_access_token()?;
        let hash = Self::compute_sha256(encrypted_data);
        let data_base64 = general_purpose::STANDARD.encode(encrypted_data);

        let request = ServerVaultRequest {
            id: id.to_string(),
            name: name.to_string(),
            data: data_base64,
            hash,
            current_hash: Some(current_hash.to_string()),
            metadata,
        };

        let response = self
            .client
            .put(format!("{}/api/v1/vaults/{}", self.base_url, id))
            .header("Authorization", format!("Bearer {}", access_token))
            .header("Content-Type", "application/json")
            .json(&request)
            .send()
            .await
            .map_err(|e| format!("Failed to update vault: {}", e))?;

        // Check for conflict
        if response.status() == reqwest::StatusCode::CONFLICT {
            return Err("CONFLICT".to_string());
        }

        if !response.status().is_success() {
            let status = response.status();
            let error_text = response.text().await.unwrap_or_default();
            return Err(format!("Failed to update vault: {} - {}", status, error_text));
        }

        response
            .json()
            .await
            .map_err(|e| format!("Failed to parse vault response: {}", e))
    }

    /// Delete a vault
    pub async fn delete_vault(&self, vault_id: &str) -> Result<(), String> {
        let access_token = self.get_access_token()?;

        let response = self
            .client
            .delete(format!("{}/api/v1/vaults/{}", self.base_url, vault_id))
            .header("Authorization", format!("Bearer {}", access_token))
            .send()
            .await
            .map_err(|e| format!("Failed to delete vault: {}", e))?;

        if !response.status().is_success() {
            let status = response.status();
            let error_text = response.text().await.unwrap_or_default();
            return Err(format!("Failed to delete vault: {} - {}", status, error_text));
        }

        Ok(())
    }

    /// Compute SHA-256 hash
    fn compute_sha256(data: &[u8]) -> String {
        use sha2::{Digest, Sha256};
        let mut hasher = Sha256::new();
        hasher.update(data);
        let result = hasher.finalize();
        hex::encode(result)
    }
}

impl Default for CloudVaultAPI {
    fn default() -> Self {
        Self::new()
    }
}
