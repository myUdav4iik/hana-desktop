use super::sync_engine::{SyncEngine, SyncResult};
use super::types::{ConflictStrategy, LocalVault, SyncStatus, VaultCustomMetadata, VaultState, VaultStorageType};
use hana_vault::Vault;
use sha2::{Digest, Sha256};
use std::collections::HashMap;
use std::path::Path;
use std::sync::Arc;
use tokio::sync::Mutex;
use uuid::Uuid;

pub struct VaultManager {
    vaults: Arc<Mutex<HashMap<String, LocalVault>>>,
    sync_engine: SyncEngine,
    /// File watcher handles for local file vaults
    file_watchers: Arc<Mutex<HashMap<String, tokio::task::JoinHandle<()>>>>,
}

impl VaultManager {
    pub fn new() -> Self {
        Self {
            vaults: Arc::new(Mutex::new(HashMap::new())),
            sync_engine: SyncEngine::new(),
            file_watchers: Arc::new(Mutex::new(HashMap::new())),
        }
    }

    /// Create a new vault
    pub async fn create_vault(
        &self,
        name: String,
        password: String,
        storage_type: VaultStorageType,
        file_path: Option<String>,
    ) -> Result<String, String> {
        let vault_id = Uuid::new_v4().to_string();

        // Create a new hana-vault instance
        let vault = Vault::new(&name, &password).map_err(|e| e.to_string())?;

        // Export to encrypted bytes
        let encrypted_data = vault.export_to_bytes().map_err(|e| e.to_string())?;

        // Compute hash
        let hash = Self::compute_sha256(&encrypted_data);

        let local_vault = LocalVault {
            id: vault_id.clone(),
            name: name.clone(),
            storage_type: storage_type.clone(),
            encrypted_data: encrypted_data.clone(),
            last_sync_hash: hash.clone(),
            metadata: VaultCustomMetadata {
                secrets_count: Some(0),
                extra: HashMap::new(),
            },
            is_dirty: false,
            file_path: file_path.clone(),
        };

        // Handle different storage types
        match storage_type {
            VaultStorageType::Cloud => {
                // Create on server
                let server_hash = self
                    .sync_engine
                    .create_cloud_vault(
                        &vault_id,
                        &name,
                        &encrypted_data,
                        local_vault.metadata.clone(),
                    )
                    .await?;

                let mut vault_with_hash = local_vault;
                vault_with_hash.last_sync_hash = server_hash;

                // Store locally
                self.vaults.lock().await.insert(vault_id.clone(), vault_with_hash);
            }
            VaultStorageType::Local => {
                if let Some(ref path) = file_path {
                    // Save to file
                    vault
                        .save_to_file(Path::new(path))
                        .map_err(|e| e.to_string())?;

                    // Start file watcher
                    self.start_file_watcher(&vault_id, path).await?;
                }

                // Store locally
                self.vaults.lock().await.insert(vault_id.clone(), local_vault);
            }
            VaultStorageType::SelfHosted => {
                return Err("Self-hosted vaults not yet supported".to_string());
            }
        }

        Ok(vault_id)
    }

    /// Load a vault from file
    pub async fn load_vault_from_file(
        &self,
        file_path: String,
        password: String,
    ) -> Result<String, String> {
        let path = Path::new(&file_path);

        // Load vault using hana-vault
        let vault = Vault::load_from_file(path, &password).map_err(|e| e.to_string())?;

        // Export to bytes to get encrypted data
        let encrypted_data = vault.export_to_bytes().map_err(|e| e.to_string())?;
        let hash = Self::compute_sha256(&encrypted_data);

        // Get vault credentials count
        let credentials = vault.list_credentials().map_err(|e| e.to_string())?;

        let vault_id = Uuid::new_v4().to_string();

        let local_vault = LocalVault {
            id: vault_id.clone(),
            name: "Vault".to_string(), // Default name, will be updated if metadata is available
            storage_type: VaultStorageType::Local,
            encrypted_data,
            last_sync_hash: hash,
            metadata: VaultCustomMetadata {
                secrets_count: Some(credentials.len() as u32),
                extra: HashMap::new(),
            },
            is_dirty: false,
            file_path: Some(file_path.clone()),
        };

        // Start file watcher
        self.start_file_watcher(&vault_id, &file_path).await?;

        // Store locally
        self.vaults.lock().await.insert(vault_id.clone(), local_vault);

        Ok(vault_id)
    }

    /// Sync all cloud vaults from server
    pub async fn sync_cloud_vaults(&self) -> Result<Vec<String>, String> {
        // Fetch all cloud vaults from server
        let server_vaults = self.sync_engine.fetch_cloud_vaults().await?;

        let mut synced_ids = Vec::new();
        let vaults = self.vaults.lock().await;
        let local_vault_ids: Vec<String> = vaults
            .values()
            .filter(|v| v.storage_type == VaultStorageType::Cloud)
            .map(|v| v.id.clone())
            .collect();
        drop(vaults);

        // Download any vaults that don't exist locally
        for server_vault in server_vaults {
            if !local_vault_ids.contains(&server_vault.id) {
                match self
                    .sync_engine
                    .download_vault_from_cloud(&server_vault.id)
                    .await
                {
                    Ok(vault) => {
                        synced_ids.push(vault.id.clone());
                        self.vaults.lock().await.insert(vault.id.clone(), vault);
                    }
                    Err(e) => {
                        eprintln!("Failed to download vault {}: {}", server_vault.id, e);
                    }
                }
            }
        }

        Ok(synced_ids)
    }

    /// Sync a specific vault
    pub async fn sync_vault(&self, vault_id: String) -> Result<SyncResult, String> {
        let vault = {
            let vaults = self.vaults.lock().await;
            vaults
                .get(&vault_id)
                .ok_or_else(|| format!("Vault {} not found", vault_id))?
                .clone()
        };

        match vault.storage_type {
            VaultStorageType::Cloud => self.sync_engine.sync_vault_to_cloud(&vault).await,
            VaultStorageType::Local => {
                // Local vaults don't need syncing
                Ok(SyncResult::NoChanges)
            }
            VaultStorageType::SelfHosted => {
                Err("Self-hosted vaults not yet supported".to_string())
            }
        }
    }

    /// Resolve a conflict
    pub async fn resolve_conflict(
        &self,
        vault_id: String,
        strategy: ConflictStrategy,
        password: Option<String>,
    ) -> Result<(), String> {
        let vault = {
            let vaults = self.vaults.lock().await;
            vaults
                .get(&vault_id)
                .ok_or_else(|| format!("Vault {} not found", vault_id))?
                .clone()
        };

        match strategy {
            ConflictStrategy::KeepRemote => {
                let updated_vault = self
                    .sync_engine
                    .resolve_conflict_keep_remote(&vault_id)
                    .await?;
                self.vaults.lock().await.insert(vault_id, updated_vault);
                Ok(())
            }
            ConflictStrategy::KeepLocal => {
                let new_hash = self
                    .sync_engine
                    .resolve_conflict_keep_local(&vault)
                    .await?;

                let mut vaults = self.vaults.lock().await;
                if let Some(v) = vaults.get_mut(&vault_id) {
                    v.last_sync_hash = new_hash;
                    v.is_dirty = false;
                }
                Ok(())
            }
            ConflictStrategy::AutoMerge => {
                let password = password.ok_or("Password required for auto-merge")?;
                let merged_vault = self
                    .sync_engine
                    .resolve_conflict_auto_merge(&vault, &password)
                    .await?;
                self.vaults.lock().await.insert(vault_id, merged_vault);
                Ok(())
            }
        }
    }

    /// Get all vaults as VaultState
    pub async fn list_vaults(&self) -> Result<Vec<VaultState>, String> {
        let vaults = self.vaults.lock().await;
        Ok(vaults
            .values()
            .map(|v| VaultState {
                id: v.id.clone(),
                name: v.name.clone(),
                storage_type: v.storage_type.clone(),
                sync_status: SyncStatus::Idle, // Could be enhanced with real-time status
                last_synced_at: None,
                secrets_count: v.metadata.secrets_count,
                is_dirty: v.is_dirty,
            })
            .collect())
    }

    /// Get a specific vault state
    pub async fn get_vault_state(&self, vault_id: String) -> Result<VaultState, String> {
        let vaults = self.vaults.lock().await;
        let vault = vaults
            .get(&vault_id)
            .ok_or_else(|| format!("Vault {} not found", vault_id))?;

        Ok(VaultState {
            id: vault.id.clone(),
            name: vault.name.clone(),
            storage_type: vault.storage_type.clone(),
            sync_status: SyncStatus::Idle,
            last_synced_at: None,
            secrets_count: vault.metadata.secrets_count,
            is_dirty: vault.is_dirty,
        })
    }

    /// Delete a vault
    pub async fn delete_vault(&self, vault_id: String) -> Result<(), String> {
        let vault = {
            let vaults = self.vaults.lock().await;
            vaults
                .get(&vault_id)
                .ok_or_else(|| format!("Vault {} not found", vault_id))?
                .clone()
        };

        // Stop file watcher if exists
        if let Some(handle) = self.file_watchers.lock().await.remove(&vault_id) {
            handle.abort();
        }

        // Delete from cloud if cloud vault
        if vault.storage_type == VaultStorageType::Cloud {
            self.sync_engine.delete_cloud_vault(&vault_id).await?;
        }

        // Delete local file if file vault
        if let Some(ref file_path) = vault.file_path {
            let _ = std::fs::remove_file(file_path);
        }

        // Remove from local storage
        self.vaults.lock().await.remove(&vault_id);

        Ok(())
    }

    /// Mark vault as dirty (modified)
    pub async fn mark_vault_dirty(&self, vault_id: String) -> Result<(), String> {
        let mut vaults = self.vaults.lock().await;
        if let Some(vault) = vaults.get_mut(&vault_id) {
            vault.is_dirty = true;
            Ok(())
        } else {
            Err(format!("Vault {} not found", vault_id))
        }
    }

    /// Start file watcher for a local vault
    async fn start_file_watcher(&self, vault_id: &str, file_path: &str) -> Result<(), String> {
        let vault_id_clone = vault_id.to_string();
        let file_path_clone = file_path.to_string();
        let vaults = self.vaults.clone();

        // Spawn a background task to watch the file
        let handle = tokio::spawn(async move {
            let vault_id = vault_id_clone;
            let file_path = file_path_clone;
            // For now, we'll use a simple polling mechanism
            // In production, you'd use notify or similar crate
            let mut last_hash = String::new();

            loop {
                tokio::time::sleep(tokio::time::Duration::from_secs(5)).await;

                // Check if file was modified
                if let Ok(data) = tokio::fs::read(&file_path).await {
                    let hash = Self::compute_sha256(&data);

                    if hash != last_hash {
                        last_hash = hash.clone();

                        // Update vault in storage
                        let mut vaults_lock = vaults.lock().await;
                        if let Some(vault) = vaults_lock.get_mut(&vault_id) {
                            vault.encrypted_data = data;
                            vault.last_sync_hash = hash;
                            vault.is_dirty = false;
                        }
                    }
                }
            }
        });

        self.file_watchers.lock().await.insert(vault_id.to_string(), handle);

        Ok(())
    }

    fn compute_sha256(data: &[u8]) -> String {
        let mut hasher = Sha256::new();
        hasher.update(data);
        let result = hasher.finalize();
        hex::encode(result)
    }

    /// Get vault data for operations (e.g., reading credentials)
    pub async fn get_vault(&self, vault_id: String, password: String) -> Result<Vault, String> {
        let vault_data = {
            let vaults = self.vaults.lock().await;
            vaults
                .get(&vault_id)
                .ok_or_else(|| format!("Vault {} not found", vault_id))?
                .clone()
        };

        // Load vault from encrypted bytes
        Vault::load_from_bytes(&vault_data.encrypted_data, &password).map_err(|e| e.to_string())
    }

    /// Update vault data after modifications
    pub async fn update_vault(
        &self,
        vault_id: String,
        vault: &Vault,
        auto_sync: bool,
    ) -> Result<(), String> {
        // Export to bytes
        let encrypted_data = vault.export_to_bytes().map_err(|e| e.to_string())?;
        let hash = Self::compute_sha256(&encrypted_data);

        let credentials = vault.list_credentials().map_err(|e| e.to_string())?;

        let mut vaults = self.vaults.lock().await;
        if let Some(local_vault) = vaults.get_mut(&vault_id) {
            local_vault.encrypted_data = encrypted_data.clone();
            // Keep existing name
            local_vault.metadata.secrets_count = Some(credentials.len() as u32);
            local_vault.is_dirty = true;

            // Save to file if local file vault
            if let Some(ref file_path) = local_vault.file_path {
                vault
                    .save_to_file(Path::new(file_path))
                    .map_err(|e| e.to_string())?;
                local_vault.last_sync_hash = hash;
                local_vault.is_dirty = false;
            }

            let storage_type = local_vault.storage_type.clone();
            drop(vaults);

            // Auto-sync cloud vaults
            if auto_sync && storage_type == VaultStorageType::Cloud {
                self.sync_vault(vault_id).await?;
            }

            Ok(())
        } else {
            Err(format!("Vault {} not found", vault_id))
        }
    }
}

impl Default for VaultManager {
    fn default() -> Self {
        Self::new()
    }
}
