use super::cloud_api::CloudVaultAPI;
use super::types::{ConflictStrategy, LocalVault, SyncStatus, VaultStorageType};
use sha2::{Digest, Sha256};
use std::sync::Arc;
use tokio::sync::Mutex;

pub struct SyncEngine {
    cloud_api: CloudVaultAPI,
    sync_status: Arc<Mutex<SyncStatus>>,
}

impl SyncEngine {
    pub fn new() -> Self {
        Self {
            cloud_api: CloudVaultAPI::new(),
            sync_status: Arc::new(Mutex::new(SyncStatus::Idle)),
        }
    }

    pub async fn get_sync_status(&self) -> SyncStatus {
        *self.sync_status.lock().await
    }

    async fn set_sync_status(&self, status: SyncStatus) {
        *self.sync_status.lock().await = status;
    }

    /// Sync a single vault to cloud
    pub async fn sync_vault_to_cloud(
        &self,
        vault: &LocalVault,
    ) -> Result<SyncResult, String> {
        if vault.storage_type != VaultStorageType::Cloud {
            return Err("Vault is not a cloud vault".to_string());
        }

        if !vault.is_dirty {
            return Ok(SyncResult::NoChanges);
        }

        self.set_sync_status(SyncStatus::Syncing).await;

        let new_hash = Self::compute_sha256(&vault.encrypted_data);

        // Try to update with optimistic locking
        match self
            .cloud_api
            .update_vault(
                &vault.id,
                &vault.name,
                &vault.encrypted_data,
                &vault.last_sync_hash,
                vault.metadata.clone(),
            )
            .await
        {
            Ok(response) => {
                self.set_sync_status(SyncStatus::Idle).await;
                Ok(SyncResult::Success {
                    new_hash: response.hash,
                })
            }
            Err(e) if e == "CONFLICT" => {
                self.set_sync_status(SyncStatus::Conflict).await;
                Ok(SyncResult::Conflict)
            }
            Err(e) => {
                self.set_sync_status(SyncStatus::Error).await;
                Err(e)
            }
        }
    }

    /// Download vault from cloud
    pub async fn download_vault_from_cloud(
        &self,
        vault_id: &str,
    ) -> Result<LocalVault, String> {
        self.set_sync_status(SyncStatus::Syncing).await;

        let (metadata, encrypted_data) = self.cloud_api.download_vault(vault_id).await?;

        self.set_sync_status(SyncStatus::Idle).await;

        Ok(LocalVault {
            id: metadata.id,
            name: metadata.name,
            storage_type: VaultStorageType::Cloud,
            encrypted_data,
            last_sync_hash: metadata.hash,
            metadata: metadata.metadata,
            is_dirty: false,
            file_path: None,
        })
    }

    /// Fetch all cloud vaults
    pub async fn fetch_cloud_vaults(&self) -> Result<Vec<super::types::VaultMetadata>, String> {
        self.cloud_api.list_vaults().await
    }

    /// Create a new cloud vault
    pub async fn create_cloud_vault(
        &self,
        id: &str,
        name: &str,
        encrypted_data: &[u8],
        metadata: super::types::VaultCustomMetadata,
    ) -> Result<String, String> {
        self.set_sync_status(SyncStatus::Syncing).await;

        let response = self
            .cloud_api
            .create_vault(id, name, encrypted_data, metadata)
            .await?;

        self.set_sync_status(SyncStatus::Idle).await;

        Ok(response.hash)
    }

    /// Delete a cloud vault
    pub async fn delete_cloud_vault(&self, vault_id: &str) -> Result<(), String> {
        self.set_sync_status(SyncStatus::Syncing).await;
        let result = self.cloud_api.delete_vault(vault_id).await;
        self.set_sync_status(SyncStatus::Idle).await;
        result
    }

    /// Resolve conflict by downloading latest from server
    pub async fn resolve_conflict_keep_remote(
        &self,
        vault_id: &str,
    ) -> Result<LocalVault, String> {
        self.download_vault_from_cloud(vault_id).await
    }

    /// Resolve conflict by force-pushing local version
    /// This downloads the server version first to get the current hash,
    /// then uploads the local version with that hash
    pub async fn resolve_conflict_keep_local(
        &self,
        vault: &LocalVault,
    ) -> Result<String, String> {
        // Download current server version to get latest hash
        let (server_metadata, _) = self.cloud_api.download_vault(&vault.id).await?;

        // Now upload our local version with the server's hash
        let response = self
            .cloud_api
            .update_vault(
                &vault.id,
                &vault.name,
                &vault.encrypted_data,
                &server_metadata.hash, // Use server's current hash
                vault.metadata.clone(),
            )
            .await?;

        Ok(response.hash)
    }

    /// Auto-merge strategy (simplified union merge for now)
    /// In a real implementation, you'd decrypt both versions and merge the secrets
    pub async fn resolve_conflict_auto_merge(
        &self,
        _local_vault: &LocalVault,
        _password: &str,
    ) -> Result<LocalVault, String> {
        // This would require:
        // 1. Download server version
        // 2. Decrypt both versions using the password
        // 3. Merge the secrets (e.g., union with last-modified priority)
        // 4. Re-encrypt merged data
        // 5. Upload with server's hash
        //
        // For now, we'll return an error directing users to use manual resolution
        Err("Auto-merge not yet implemented. Please choose keep-local or keep-remote.".to_string())
    }

    fn compute_sha256(data: &[u8]) -> String {
        let mut hasher = Sha256::new();
        hasher.update(data);
        let result = hasher.finalize();
        hex::encode(result)
    }
}

impl Default for SyncEngine {
    fn default() -> Self {
        Self::new()
    }
}

#[derive(Debug, Clone)]
pub enum SyncResult {
    Success { new_hash: String },
    NoChanges,
    Conflict,
}
