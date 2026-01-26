use hana_vault::{Result, SecretKey, Vault, VaultError};
use super::VaultStorage; // relative import since we are in storage module
use reqwest::header::{ACCEPT, AUTHORIZATION};
use sha2::{Digest, Sha256};

use crate::{get_config_env, oauth::TokenStorage};

/// Helper function to run async code in a blocking context without nested runtime issues.
/// Spawns a new thread with its own runtime to avoid "Cannot start a runtime from within a runtime" errors.
fn run_blocking<F, T>(future: F) -> std::result::Result<T, String>
where
    F: std::future::Future<Output = std::result::Result<T, String>> + Send + 'static,
    T: Send + 'static,
{
    std::thread::spawn(move || {
        tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .map_err(|e| format!("Failed to create runtime: {}", e))?
            .block_on(future)
    })
    .join()
    .map_err(|_| "Thread join error".to_string())?
}

pub struct CloudStorage {
    access_token: String,
    id: String,
    name: String,
    base_uri: String,
}

impl CloudStorage {
    pub fn new(
        id: impl Into<String>,
        access_token: impl Into<String>,
        name: impl Into<String>,
    ) -> Self {
        Self {
            id: id.into(),
            access_token: access_token.into(),
            name: name.into(),
            base_uri: get_config_env!("HANA_BASE_URI").or(Some("https://hanassh.com".to_string())).unwrap(),
        }
    }
}

impl VaultStorage for CloudStorage {
    fn fetch(&self, key: &SecretKey) -> Result<Vault> {
        let url = format!("{}/api/v1/vaults/{}", self.base_uri, self.id);
        let access_token = self.access_token.clone();
        let key = key.clone();
        
        let (bytes, server_hash) = run_blocking(async move {
            let client = reqwest::Client::new();
            let response = client
                .get(&url)
                .header(AUTHORIZATION, format!("Bearer {}", access_token))
                .header(ACCEPT, "application/octet-stream")
                .send()
                .await
                .map_err(|e| format!("Network error: {}", e))?;

            if !response.status().is_success() {
                return Err(format!(
                    "Failed to fetch vault: {}",
                    response.status()
                ));
            }

            let server_hash = response.headers()
                .get("X-Vault-Hash")
                .and_then(|h| h.to_str().ok())
                .unwrap_or("")
                .to_string();

            let bytes = response.bytes().await
                .map_err(|e| format!("Failed to read bytes: {}", e))?;

            Ok((bytes, server_hash))
        })
        .map_err(|e| VaultError::NotFound(e))?;

        // Verify hash
        let mut hasher = Sha256::new();
        hasher.update(&bytes);
        let computed_hash = hex::encode(hasher.finalize());

        if !server_hash.is_empty() && computed_hash != server_hash {
            return Err(VaultError::NotFound(
                "Hash mismatch: data corruption detected".to_string(),
            ));
        }

        Vault::load_from_bytes(&bytes, key)
    }

    fn save(&self, _vault: &Vault) -> Result<()> {
        // Placeholder implementation
        Err(VaultError::NotFound(
            "Cloud storage save not implemented".to_string(),
        ))
    }

    fn delete(&self) -> Result<()> {
        let url = format!("{}/api/v1/vaults/{}", self.base_uri, self.id);
        let access_token = self.access_token.clone();

        run_blocking(async move {
            let client = reqwest::Client::new();
            let response = client
                .delete(&url)
                .header(AUTHORIZATION, format!("Bearer {}", access_token))
                .send()
                .await
                .map_err(|e| format!("Network error: {}", e))?;

            if !response.status().is_success() {
                return Err(format!(
                    "Failed to delete vault: {}",
                    response.status()
                ));
            }
            Ok(())
        })
        .map_err(|e| VaultError::NotFound(e))
    }

    fn get_name(&self) -> String {
        self.name.clone()
    }

    fn set_name(&self, _name: &str) -> () {
        // Placeholder implementation
    }

    fn get_uid(&self) -> Result<String> {
        let url = format!("{}/api/v1/vaults/{}", self.base_uri, self.id);
        let access_token = self.access_token.clone();

        let bytes = run_blocking(async move {
            let client = reqwest::Client::new();
            let response = client
                .get(&url)
                .header(AUTHORIZATION, format!("Bearer {}", access_token))
                .header(ACCEPT, "application/octet-stream")
                .send()
                .await
                .map_err(|e| format!("Network error: {}", e))?;

            if !response.status().is_success() {
                return Err(format!(
                    "Failed to fetch vault: {}",
                    response.status()
                ));
            }

            response.bytes().await
                .map_err(|e| format!("Failed to read bytes: {}", e))
        })
        .map_err(|e| VaultError::NotFound(e))?;
        
        Vault::get_id_from_bytes(&bytes).map(|uid| uid.to_string())
    }
}

#[derive(serde::Deserialize)]
struct VaultMetadata {
    id: String,
    name: String,
}

#[derive(serde::Deserialize)]
struct VaultListResponse {
    vaults: Vec<VaultMetadata>,
}

pub async fn find_vaults(_app_handle: &tauri::AppHandle) -> Result<Vec<Box<dyn VaultStorage + Send>>> {
    let access_token = TokenStorage::get_access_token()
        .map_err(|e| VaultError::NotFound(format!("Failed to get access token: {}", e)))?;
    let client = reqwest::Client::new();
    let base_uri = get_config_env!("HANA_BASE_URI").or(Some("https://hanassh.com".to_string())).unwrap();
    let response = client
        .get(&format!("{}/api/v1/vaults", base_uri))
        .header(AUTHORIZATION, format!("Bearer {}", access_token))
        .send()
        .await
        .map_err(|e| VaultError::NotFound(format!("Network error: {}", e)))?;

    if !response.status().is_success() {
        return Err(VaultError::NotFound(format!(
            "Failed to list vaults: {}",
            response.status()
        )));
    }

    let list_response: VaultListResponse = response
        .json()
        .await
        .map_err(|e| VaultError::NotFound(format!("Failed to parse vaults list: {}", e)))?;

    let vaults: Vec<Box<dyn VaultStorage + Send>> = list_response
        .vaults
        .into_iter()
        .map(|v| {
            Box::new(CloudStorage::new(v.id, access_token.clone(), v.name))
                as Box<dyn VaultStorage + Send>
        })
        .collect();

    Ok(vaults)
}

pub async fn create_vault(
    _app_handle: &tauri::AppHandle,
    name: String,
    key: SecretKey,
) -> Result<CloudStorage> {
    let access_token = TokenStorage::get_access_token()
        .map_err(|e| VaultError::NotFound(format!("Failed to get access token: {}", e)))?;
    let client = reqwest::Client::new();
    let base_uri = get_config_env!("HANA_BASE_URI")
        .or(Some("https://hanassh.com".to_string()))
        .unwrap();

    // Create a new vault and export it
    let vault = Vault::new(key)
        .map_err(|e| VaultError::NotFound(format!("Failed to create local vault: {}", e)))?;
    
    let bytes = vault.export_to_bytes()
        .map_err(|e| VaultError::NotFound(format!("Failed to export vault: {}", e)))?;

    // Calculate hash
    let mut hasher = Sha256::new();
    hasher.update(&bytes);
    let hash = hex::encode(hasher.finalize());

    let response = client
        .post(&format!("{}/api/v1/vaults?name={}&hash={}", base_uri, name, hash))
        .header(AUTHORIZATION, format!("Bearer {}", access_token))
        .header("Content-Type", "application/octet-stream")
        // .query(&[("name", &name), ("hash", &hash)])
        .body(bytes)
        .send()
        .await
        .map_err(|e| VaultError::NotFound(format!("Network error: {}", e)))?;

    if !response.status().is_success() {
        return Err(VaultError::NotFound(format!(
            "Failed to create vault: {}",
            response.status()
        )));
    }

    dbg!(&response);

    let metadata: VaultMetadata = response
        .json()
        .await
        .map_err(|e| VaultError::NotFound(format!("Failed to parse response: {}", e)))?;

    Ok(CloudStorage::new(metadata.id, access_token, metadata.name))
}