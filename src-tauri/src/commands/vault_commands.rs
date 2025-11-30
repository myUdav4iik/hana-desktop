use crate::vault::manager::VaultManager;
use crate::vault::types::{ConflictStrategy, VaultState, VaultStorageType};
use std::sync::Arc;
use tauri::State;
use tokio::sync::Mutex;

pub type VaultManagerState = Arc<Mutex<VaultManager>>;

/// Create a new vault
#[tauri::command]
pub async fn create_vault(
    name: String,
    password: String,
    storage_type: VaultStorageType,
    file_path: Option<String>,
    vault_manager: State<'_, VaultManagerState>,
) -> Result<String, String> {
    let manager = vault_manager.lock().await;
    manager
        .create_vault(name, password, storage_type, file_path)
        .await
}

/// Load a vault from a file
#[tauri::command]
pub async fn load_vault_from_file(
    file_path: String,
    password: String,
    vault_manager: State<'_, VaultManagerState>,
) -> Result<String, String> {
    let manager = vault_manager.lock().await;
    manager.load_vault_from_file(file_path, password).await
}

/// Sync all cloud vaults from server
#[tauri::command]
pub async fn sync_cloud_vaults(
    vault_manager: State<'_, VaultManagerState>,
) -> Result<Vec<String>, String> {
    let manager = vault_manager.lock().await;
    manager.sync_cloud_vaults().await
}

/// Sync a specific vault
#[tauri::command]
pub async fn sync_vault(
    vault_id: String,
    vault_manager: State<'_, VaultManagerState>,
) -> Result<String, String> {
    let manager = vault_manager.lock().await;
    let result = manager.sync_vault(vault_id).await?;

    match result {
        crate::vault::sync_engine::SyncResult::Success { new_hash } => {
            Ok(format!("success:{}", new_hash))
        }
        crate::vault::sync_engine::SyncResult::NoChanges => Ok("no-changes".to_string()),
        crate::vault::sync_engine::SyncResult::Conflict => Ok("conflict".to_string()),
    }
}

/// Resolve a vault conflict
#[tauri::command]
pub async fn resolve_vault_conflict(
    vault_id: String,
    strategy: ConflictStrategy,
    password: Option<String>,
    vault_manager: State<'_, VaultManagerState>,
) -> Result<(), String> {
    let manager = vault_manager.lock().await;
    manager.resolve_conflict(vault_id, strategy, password).await
}

/// List all vaults
#[tauri::command]
pub async fn list_vaults(
    vault_manager: State<'_, VaultManagerState>,
) -> Result<Vec<VaultState>, String> {
    let manager = vault_manager.lock().await;
    manager.list_vaults().await
}

/// Get a specific vault state
#[tauri::command]
pub async fn get_vault_state(
    vault_id: String,
    vault_manager: State<'_, VaultManagerState>,
) -> Result<VaultState, String> {
    let manager = vault_manager.lock().await;
    manager.get_vault_state(vault_id).await
}

/// Delete a vault
#[tauri::command]
pub async fn delete_vault(
    vault_id: String,
    vault_manager: State<'_, VaultManagerState>,
) -> Result<(), String> {
    let manager = vault_manager.lock().await;
    manager.delete_vault(vault_id).await
}

/// Mark vault as dirty (modified)
#[tauri::command]
pub async fn mark_vault_dirty(
    vault_id: String,
    vault_manager: State<'_, VaultManagerState>,
) -> Result<(), String> {
    let manager = vault_manager.lock().await;
    manager.mark_vault_dirty(vault_id).await
}

/// Get vault credentials (requires password)
#[tauri::command]
pub async fn get_vault_credentials(
    vault_id: String,
    password: String,
    vault_manager: State<'_, VaultManagerState>,
) -> Result<String, String> {
    let manager = vault_manager.lock().await;
    let vault = manager.get_vault(vault_id, password).await?;

    let credentials = vault.list_credentials().map_err(|e| e.to_string())?;

    serde_json::to_string(&credentials).map_err(|e| format!("Failed to serialize credentials: {}", e))
}

/// Get vault hosts (requires password)
#[tauri::command]
pub async fn get_vault_hosts(
    vault_id: String,
    password: String,
    vault_manager: State<'_, VaultManagerState>,
) -> Result<String, String> {
    let manager = vault_manager.lock().await;
    let vault = manager.get_vault(vault_id, password).await?;

    let hosts = vault.list_hosts().map_err(|e| e.to_string())?;

    serde_json::to_string(&hosts).map_err(|e| format!("Failed to serialize hosts: {}", e))
}

/// Add a credential to a vault
#[tauri::command]
pub async fn add_vault_credential(
    vault_id: String,
    password: String,
    credential_json: String,
    auto_sync: bool,
    vault_manager: State<'_, VaultManagerState>,
) -> Result<(), String> {
    let manager = vault_manager.lock().await;
    let vault = manager.get_vault(vault_id.clone(), password).await?;

    // Deserialize credential
    let credential: hana_vault::Credential = serde_json::from_str(&credential_json)
        .map_err(|e| format!("Failed to deserialize credential: {}", e))?;

    vault.add_credential(&credential).map_err(|e| e.to_string())?;

    manager.update_vault(vault_id, &vault, auto_sync).await
}

/// Add a host to a vault
#[tauri::command]
pub async fn add_vault_host(
    vault_id: String,
    password: String,
    host_json: String,
    auto_sync: bool,
    vault_manager: State<'_, VaultManagerState>,
) -> Result<(), String> {
    let manager = vault_manager.lock().await;
    let vault = manager.get_vault(vault_id.clone(), password).await?;

    // Deserialize host
    let host: hana_vault::Host = serde_json::from_str(&host_json)
        .map_err(|e| format!("Failed to deserialize host: {}", e))?;

    vault.add_host(&host).map_err(|e| e.to_string())?;

    manager.update_vault(vault_id, &vault, auto_sync).await
}

/// Update a credential in a vault
#[tauri::command]
pub async fn update_vault_credential(
    vault_id: String,
    password: String,
    credential_json: String,
    auto_sync: bool,
    vault_manager: State<'_, VaultManagerState>,
) -> Result<(), String> {
    let manager = vault_manager.lock().await;
    let vault = manager.get_vault(vault_id.clone(), password).await?;

    let credential: hana_vault::Credential = serde_json::from_str(&credential_json)
        .map_err(|e| format!("Failed to deserialize credential: {}", e))?;

    vault.update_credential(&credential).map_err(|e| e.to_string())?;

    manager.update_vault(vault_id, &vault, auto_sync).await
}

/// Delete a credential from a vault
#[tauri::command]
pub async fn delete_vault_credential(
    vault_id: String,
    password: String,
    credential_id: String,
    auto_sync: bool,
    vault_manager: State<'_, VaultManagerState>,
) -> Result<(), String> {
    let manager = vault_manager.lock().await;
    let vault = manager.get_vault(vault_id.clone(), password).await?;

    // Parse credential_id as UUID
    let cred_uuid = uuid::Uuid::parse_str(&credential_id)
        .map_err(|e| format!("Invalid credential ID: {}", e))?;

    vault.delete_credential(cred_uuid).map_err(|e| e.to_string())?;

    manager.update_vault(vault_id, &vault, auto_sync).await
}

/// Update a host in a vault
#[tauri::command]
pub async fn update_vault_host(
    vault_id: String,
    password: String,
    host_json: String,
    auto_sync: bool,
    vault_manager: State<'_, VaultManagerState>,
) -> Result<(), String> {
    let manager = vault_manager.lock().await;
    let vault = manager.get_vault(vault_id.clone(), password).await?;

    let host: hana_vault::Host = serde_json::from_str(&host_json)
        .map_err(|e| format!("Failed to deserialize host: {}", e))?;

    vault.update_host(&host).map_err(|e| e.to_string())?;

    manager.update_vault(vault_id, &vault, auto_sync).await
}

/// Delete a host from a vault
#[tauri::command]
pub async fn delete_vault_host(
    vault_id: String,
    password: String,
    host_id: String,
    auto_sync: bool,
    vault_manager: State<'_, VaultManagerState>,
) -> Result<(), String> {
    let manager = vault_manager.lock().await;
    let vault = manager.get_vault(vault_id.clone(), password).await?;

    // Parse host_id as UUID
    let host_uuid = uuid::Uuid::parse_str(&host_id)
        .map_err(|e| format!("Invalid host ID: {}", e))?;

    vault.delete_host(host_uuid).map_err(|e| e.to_string())?;

    manager.update_vault(vault_id, &vault, auto_sync).await
}
