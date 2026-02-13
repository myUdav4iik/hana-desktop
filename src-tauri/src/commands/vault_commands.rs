use crate::vault::{VaultManager, VaultType};
use crate::database::DatabaseManager;
use std::sync::Arc;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use tauri::State;

pub type VaultManagerState = Arc<tauri::async_runtime::Mutex<VaultManager>>;
pub type DatabaseManagerState = Arc<DatabaseManager>;

#[derive(Serialize)]
pub struct VaultInfo {
    pub id: String,
    pub name: String,
    #[serde(rename = "sourceType")]
    pub source_type: String,
    #[serde(rename = "isUnlocked")]
    pub is_unlocked: bool,
}

#[derive(Serialize)]
pub struct HostInfo {
    pub id: String,
    pub name: String,
    pub hostname: String,
    pub port: u16,
    pub username: Option<String>,
    #[serde(rename = "startupCommand")]
    pub startup_command: Option<String>,
}

#[derive(Serialize)]
pub struct CredentialInfo {
    pub id: String,
    pub name: String,
    #[serde(rename = "credentialType")]
    pub credential_type: String,
    #[serde(rename = "hasPassphrase")]
    pub has_passphrase: bool,
    pub username: Option<String>,
}

#[derive(Deserialize)]
pub struct CreateHostInput {
    pub name: String,
    pub hostname: String,
    pub port: u16,
    pub username: Option<String>,
    #[serde(rename = "startupCommand")]
    pub startup_command: Option<String>,
}

#[derive(Deserialize)]
pub struct CreateCredentialInput {
    pub name: String,
    #[serde(rename = "credentialType")]
    pub credential_type: String,
    pub username: Option<String>,
    pub password: Option<String>,
    #[serde(rename = "privateKey")]
    pub private_key: Option<String>,
    #[serde(rename = "publicKey")]
    pub public_key: Option<String>,
    pub passphrase: Option<String>,
}

#[tauri::command]
pub async fn list_vaults(
    vault_manager: State<'_, VaultManagerState>,
    db: State<'_, DatabaseManagerState>,
) -> Result<Vec<VaultInfo>, String> {
    let manager = vault_manager.inner().lock().await;
    let selected_id = manager.get_selected_vault_id().map(|s| s.to_string());

    let vaults = db.list_vaults()?;

    Ok(vaults.into_iter().map(|v| {
        let is_unlocked = selected_id.as_deref() == Some(&v.id);
        VaultInfo {
            id: v.id,
            name: v.name,
            source_type: v.source_type,
            is_unlocked,
        }
    }).collect())
}

#[tauri::command]
pub async fn select_vault(
    vault_manager: State<'_, VaultManagerState>,
    db: State<'_, DatabaseManagerState>,
    vault_id: String,
) -> Result<(), String> {
    // Verify the vault exists
    db.get_vault(&vault_id)?
        .ok_or_else(|| "Vault not found".to_string())?;

    let mut manager = vault_manager.inner().lock().await;
    manager.set_selected_vault(vault_id);
    Ok(())
}

/// Get the currently selected vault ID
#[tauri::command]
pub async fn get_selected_vault_id(
    vault_manager: State<'_, VaultManagerState>,
) -> Result<Option<String>, String> {
    let manager = vault_manager.inner().lock().await;
    Ok(manager.get_selected_vault_id().map(|s| s.to_string()))
}

/// Lock the current vault (clear it from memory)
#[tauri::command]
pub async fn lock_vault(
    vault_manager: State<'_, VaultManagerState>,
) -> Result<(), String> {
    let mut manager = vault_manager.inner().lock().await;
    manager.lock_vault();
    Ok(())
}

/// Create a new vault
#[tauri::command]
pub async fn create_vault(
    vault_manager: State<'_, VaultManagerState>,
    db: State<'_, DatabaseManagerState>,
    name: String,
    vault_type: VaultType,
) -> Result<VaultInfo, String> {
    let source_type = match vault_type {
        VaultType::Local => "local",
        VaultType::Cloud => "cloud",
    };

    let vault_row = db.create_vault(&name, source_type)?;

    let mut manager = vault_manager.inner().lock().await;
    manager.set_selected_vault(vault_row.id.clone());

    Ok(VaultInfo {
        id: vault_row.id,
        name: vault_row.name,
        source_type: vault_row.source_type,
        is_unlocked: true,
    })
}

// ============ HOST COMMANDS ============

#[tauri::command]
pub async fn get_hosts(
    vault_manager: State<'_, VaultManagerState>,
    db: State<'_, DatabaseManagerState>,
) -> Result<Vec<HostInfo>, String> {
    let manager = vault_manager.inner().lock().await;
    let vault_id = manager.get_selected_vault_id().ok_or("No vault selected")?;

    let hosts = db.list_hosts(vault_id)?;

    Ok(hosts.into_iter().map(|h| HostInfo {
        id: h.id,
        name: h.name,
        hostname: h.hostname,
        port: h.port,
        username: h.username,
        startup_command: h.startup_command,
    }).collect())
}

#[tauri::command]
pub async fn get_host(
    db: State<'_, DatabaseManagerState>,
    host_id: String,
) -> Result<HostInfo, String> {
    let host = db.get_host(&host_id)?
        .ok_or("Host not found")?;

    Ok(HostInfo {
        id: host.id,
        name: host.name,
        hostname: host.hostname,
        port: host.port,
        username: host.username,
        startup_command: host.startup_command,
    })
}

#[tauri::command]
pub async fn add_host(
    vault_manager: State<'_, VaultManagerState>,
    db: State<'_, DatabaseManagerState>,
    input: CreateHostInput,
) -> Result<HostInfo, String> {
    let manager = vault_manager.inner().lock().await;
    let vault_id = manager.get_selected_vault_id().ok_or("No vault selected")?;

    let host = db.add_host(
        vault_id,
        &input.name,
        &input.hostname,
        input.port,
        input.username.as_deref(),
        input.startup_command.as_deref(),
    )?;

    Ok(HostInfo {
        id: host.id,
        name: host.name,
        hostname: host.hostname,
        port: host.port,
        username: host.username,
        startup_command: host.startup_command,
    })
}

#[tauri::command]
pub async fn update_host(
    db: State<'_, DatabaseManagerState>,
    host_id: String,
    input: CreateHostInput,
) -> Result<HostInfo, String> {
    let host = db.update_host(
        &host_id,
        &input.name,
        &input.hostname,
        input.port,
        input.username.as_deref(),
        input.startup_command.as_deref(),
    )?;

    Ok(HostInfo {
        id: host.id,
        name: host.name,
        hostname: host.hostname,
        port: host.port,
        username: host.username,
        startup_command: host.startup_command,
    })
}

#[tauri::command]
pub async fn delete_host(
    db: State<'_, DatabaseManagerState>,
    host_id: String,
) -> Result<(), String> {
    db.delete_host(&host_id)
}

// ============ CREDENTIAL COMMANDS ============

#[tauri::command]
pub async fn get_credentials(
    vault_manager: State<'_, VaultManagerState>,
    db: State<'_, DatabaseManagerState>,
) -> Result<Vec<CredentialInfo>, String> {
    let manager = vault_manager.inner().lock().await;
    let vault_id = manager.get_selected_vault_id().ok_or("No vault selected")?;

    let credentials = db.list_credentials(vault_id)?;

    Ok(credentials.into_iter().map(|c| CredentialInfo {
        id: c.id,
        name: c.name,
        credential_type: c.credential_type,
        has_passphrase: c.passphrase.is_some(),
        username: c.username,
    }).collect())
}

#[tauri::command]
pub async fn add_credential(
    vault_manager: State<'_, VaultManagerState>,
    db: State<'_, DatabaseManagerState>,
    input: CreateCredentialInput,
) -> Result<CredentialInfo, String> {
    let manager = vault_manager.inner().lock().await;
    let vault_id = manager.get_selected_vault_id().ok_or("No vault selected")?;

    let cred = db.add_credential(
        vault_id,
        &input.name,
        &input.credential_type,
        input.username.as_deref(),
        input.password.as_deref(),
        input.private_key.as_deref(),
        input.public_key.as_deref(),
        input.passphrase.as_deref(),
    )?;

    Ok(CredentialInfo {
        id: cred.id,
        name: cred.name,
        credential_type: cred.credential_type,
        has_passphrase: cred.passphrase.is_some(),
        username: cred.username,
    })
}

#[tauri::command]
pub async fn delete_credential(
    db: State<'_, DatabaseManagerState>,
    credential_id: String,
) -> Result<(), String> {
    db.delete_credential(&credential_id)
}

// ============ HOST-CREDENTIAL LINKING ============

#[tauri::command]
pub async fn get_host_credentials(
    db: State<'_, DatabaseManagerState>,
    host_id: String,
) -> Result<Vec<(CredentialInfo, bool)>, String> {
    let linked = db.get_host_credentials(&host_id)?;

    Ok(linked.into_iter().map(|(c, is_default)| {
        (CredentialInfo {
            id: c.id,
            name: c.name,
            credential_type: c.credential_type,
            has_passphrase: c.passphrase.is_some(),
            username: c.username,
        }, is_default)
    }).collect())
}

#[tauri::command]
pub async fn link_credential_to_host(
    db: State<'_, DatabaseManagerState>,
    host_id: String,
    credential_id: String,
    is_default: bool,
) -> Result<(), String> {
    db.link_credential_to_host(&host_id, &credential_id, is_default)
}

#[tauri::command]
pub async fn unlink_credential_from_host(
    db: State<'_, DatabaseManagerState>,
    host_id: String,
    credential_id: String,
) -> Result<(), String> {
    db.unlink_credential_from_host(&host_id, &credential_id)
}