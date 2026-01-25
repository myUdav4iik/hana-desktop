use crate::{keystore::{KeyStoreManager, VaultEncryptionKey, VAULT_KEY_SIZE}, vault::{VaultManager, VaultType}};
use std::sync::Arc;
use hana_vault::{Host, Credential, CredentialType, SecretKey};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use tauri::State;
use uuid::Uuid;

pub type VaultManagerState = Arc<tauri::async_runtime::Mutex<VaultManager>>;
pub type KeyStoreManagerState = Arc<tauri::async_runtime::Mutex<KeyStoreManager>>;

#[derive(Serialize)]
pub struct VaultInfo {
    pub id: usize,
    pub name: String,
    #[serde(rename = "sourceType")]
    pub source_type: String,
    #[serde(rename = "isUnlocked")]
    pub is_unlocked: bool,
    #[serde(rename = "canAutoUnlock")]
    pub can_auto_unlock: bool,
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

fn credential_type_to_string(cred_type: &CredentialType) -> String {
    match cred_type {
        CredentialType::UsernamePassword => "password".to_string(),
        CredentialType::Rsa => "rsa".to_string(),
        CredentialType::OpenSsh => "openssh".to_string(),
        CredentialType::Ed25519 => "ed25519".to_string(),
        CredentialType::Ecdsa => "ecdsa".to_string(),
        CredentialType::Certificate => "certificate".to_string(),
        CredentialType::Custom => "custom".to_string(),
    }
}

fn string_to_credential_type(s: &str) -> CredentialType {
    match s.to_lowercase().as_str() {
        "password" | "usernamepassword" => CredentialType::UsernamePassword,
        "rsa" => CredentialType::Rsa,
        "openssh" => CredentialType::OpenSsh,
        "ed25519" => CredentialType::Ed25519,
        "ecdsa" => CredentialType::Ecdsa,
        "certificate" => CredentialType::Certificate,
        _ => CredentialType::Custom,
    }
}

#[tauri::command]
pub async fn list_vaults(
    app_handle: tauri::AppHandle, 
    vault_manager: State<'_, VaultManagerState>,
    keystore_manager: State<'_, KeyStoreManagerState>,
) -> Result<Vec<VaultInfo>, String> {
    let mut manager = vault_manager.inner().lock().await;
    let keystore = keystore_manager.inner().lock().await;
    
    // First get vaults (mutable borrow)
    let _ = manager.get_vaults(app_handle).await;
    
    // Now work with cached vaults (immutable operations)
    let selected = manager.get_selected_vault_index();
    let has_current = manager.get_current_vault().is_some();
    let cached_vaults = manager.get_cached_vaults();

    let vaults_frontend: Vec<VaultInfo> = cached_vaults.iter().enumerate().map(|(index, vault_item)| {
        let source_type = match vault_item.vault_type {
            VaultType::Local => "local",
            VaultType::Cloud => "cloud",
        };
        
        // Check if we have a key for this vault in the keystore
        let can_auto_unlock = vault_item.storage.get_uid()
            .map(|uid| keystore.has_vault_key(&uid))
            .unwrap_or(false);
        
        VaultInfo {
            id: index,
            name: vault_item.storage.get_name(),
            source_type: source_type.to_string(),
            is_unlocked: selected == Some(index) && has_current,
            can_auto_unlock,
        }
    }).collect();

    Ok(vaults_frontend)
}

/// Check if a vault key exists in the KeyStore
#[tauri::command]
pub async fn check_vault_password_exists(
    vault_manager: State<'_, VaultManagerState>,
    keystore_manager: State<'_, KeyStoreManagerState>,
    vault_id: usize,
) -> Result<bool, String> {
    let manager = vault_manager.inner().lock().await;
    let keystore = keystore_manager.inner().lock().await;
    
    if vault_id >= manager.get_cached_vaults().len() {
        return Err("Invalid vault ID".to_string());
    }

    let uid = manager.get_cached_vaults()[vault_id].storage.get_uid().map_err(|e| e.to_string())?;
    Ok(keystore.has_vault_key(&uid))
}

/// Select and unlock a vault - tries KeyStore first, then uses provided key
/// 
/// The `key` parameter should be a base64-encoded 32-byte AES-256-GCM key.
/// If not provided, attempts to retrieve the key from the KeyStore.
#[tauri::command]
pub async fn select_vault(
    vault_manager: State<'_, VaultManagerState>,
    keystore_manager: State<'_, KeyStoreManagerState>,
    vault_id: usize,
    key: Option<String>,
    save_key: Option<bool>,
) -> Result<(), String> {
    let mut manager = vault_manager.inner().lock().await;
    let mut keystore = keystore_manager.inner().lock().await;

    if vault_id >= manager.get_cached_vaults().len() {
        return Err("Invalid vault ID".to_string());
    }

    let uid = manager.get_cached_vaults()[vault_id].storage.get_uid().map_err(|e| e.to_string())?;
    let vault_name = manager.get_cached_vaults()[vault_id].storage.get_name();

    // Get key bytes - either from provided base64 string or from KeyStore
    let key_bytes: [u8; VAULT_KEY_SIZE] = if let Some(key_base64) = key.clone() {
        // Decode base64 key from frontend
        let key_obj = VaultEncryptionKey::from_base64(&key_base64)
            .map_err(|e| format!("Invalid key format: {}", e))?;
        *key_obj.as_bytes()
    } else {
        // Try to get from KeyStore
        keystore.get_vault_key(&uid).ok_or("Key required - vault not in KeyStore".to_string())?
    };

    // Convert to SecretKey for hana_vault
    let secret_key = SecretKey::from_bytes(&key_bytes);

    match manager.unlock_vault(vault_id, &secret_key) {
        Ok(_) => {
            // Save key to KeyStore if requested (default is true for new vaults)
            if save_key.unwrap_or(true) && key.is_some() {
                keystore.upsert_vault_key_bytes(&uid, key_bytes, &vault_name)
                    .map_err(|e| format!("Failed to save key to KeyStore: {}", e))?;
            }
            
            // Mark as used
            let _ = keystore.mark_vault_used(&uid);
            
            Ok(())
        },
        Err(e) => Err(e),
    }
}

/// Remove a vault key from the KeyStore (for manual unlock requirement)
#[tauri::command]
pub async fn remove_vault_from_keystore(
    vault_manager: State<'_, VaultManagerState>,
    keystore_manager: State<'_, KeyStoreManagerState>,
    vault_id: usize,
) -> Result<bool, String> {
    let manager = vault_manager.inner().lock().await;
    let mut keystore = keystore_manager.inner().lock().await;
    
    if vault_id >= manager.get_cached_vaults().len() {
        return Err("Invalid vault ID".to_string());
    }

    let uid = manager.get_cached_vaults()[vault_id].storage.get_uid().map_err(|e| e.to_string())?;
    keystore.remove_vault_key(&uid)
        .map_err(|e| format!("Failed to remove vault key from KeyStore: {}", e))
}

/// Get the currently selected vault index
#[tauri::command]
pub async fn get_selected_vault_id(
    vault_manager: State<'_, VaultManagerState>,
) -> Result<Option<usize>, String> {
    let manager = vault_manager.inner().lock().await;
    Ok(manager.get_selected_vault_index())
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

/// Create a new vault with a randomly generated AES-256-GCM key
/// 
/// Returns the vault info. The generated key is automatically stored in the KeyStore.
#[tauri::command]
pub async fn create_vault(
    app_handle: tauri::AppHandle,
    vault_manager: State<'_, VaultManagerState>,
    keystore_manager: State<'_, KeyStoreManagerState>,
    name: String,
    vault_type: VaultType,
    config: Option<Value>,
) -> Result<VaultInfo, String> {
    let mut manager = vault_manager.inner().lock().await;
    let mut keystore = keystore_manager.inner().lock().await;
    
    // Generate a new random encryption key for this vault
    let vault_key = VaultEncryptionKey::generate();
    let key_bytes = *vault_key.as_bytes();
    let secret_key = SecretKey::from_bytes(&key_bytes);
    
    manager
        .create_vault(app_handle.clone(), name.clone(), vault_type.clone(), secret_key, config)
        .await?;

    let vault_index = manager.get_cached_vaults().len() - 1;
    
    // Always save key to KeyStore for new vaults
    if let Ok(uid) = manager.get_cached_vaults()[vault_index].storage.get_uid() {
        keystore.upsert_vault_key(&uid, vault_key, &name)
            .map_err(|e| format!("Failed to save key to KeyStore: {}", e))?;
    }

    let source_type = match vault_type {
        VaultType::Local => "local",
        VaultType::Cloud => "cloud",
    };

    Ok(VaultInfo {
        id: vault_index,
        name,
        source_type: source_type.to_string(),
        is_unlocked: true,
        can_auto_unlock: true, // New vaults always have their key stored in KeyStore
    })
}

// ============ HOST COMMANDS ============

#[tauri::command]
pub async fn get_hosts(vault_manager: State<'_, VaultManagerState>) -> Result<Vec<HostInfo>, String> {
    let manager = vault_manager.inner().lock().await;
    let vault = manager.get_current_vault().ok_or("No vault selected".to_string())?;
    
    let hosts = vault.list_hosts().map_err(|e| e.to_string())?;
    
    Ok(hosts.into_iter().map(|host| {
        HostInfo {
            id: host.id.to_string(),
            name: host.name.clone(),
            hostname: host.hostname.clone(),
            port: host.port,
            username: host.username.clone(),
            startup_command: host.startup_command.clone(),
        }
    }).collect())
}

#[tauri::command]
pub async fn get_host(
    vault_manager: State<'_, VaultManagerState>,
    host_id: String,
) -> Result<HostInfo, String> {
    let manager = vault_manager.inner().lock().await;
    let vault = manager.get_current_vault().ok_or("No vault selected".to_string())?;
    
    let uuid = Uuid::parse_str(&host_id).map_err(|e| e.to_string())?;
    let host = vault.get_host(uuid).map_err(|e| e.to_string())?.ok_or("Host not found".to_string())?;
    
    Ok(HostInfo {
        id: host.id.to_string(),
        name: host.name.clone(),
        hostname: host.hostname.clone(),
        port: host.port,
        username: host.username.clone(),
        startup_command: host.startup_command.clone(),
    })
}

#[tauri::command]
pub async fn add_host(
    vault_manager: State<'_, VaultManagerState>,
    input: CreateHostInput,
) -> Result<HostInfo, String> {
    let manager = vault_manager.inner().lock().await;
    let vault = manager.get_current_vault().ok_or("No vault selected".to_string())?;
    
    let mut host = Host::new(input.name.clone(), input.hostname.clone(), input.port);
    
    if let Some(username) = input.username.clone() {
        host = host.with_username(username);
    }
    if let Some(cmd) = input.startup_command.clone() {
        host = host.with_startup_command(cmd);
    }
    
    vault.add_host(&host).map_err(|e| e.to_string())?;
    
    // Save vault after modification
    if let Some(selected_idx) = manager.get_selected_vault_index() {
        let _ = manager.get_cached_vaults()[selected_idx].storage.save(vault);
    }
    
    Ok(HostInfo {
        id: host.id.to_string(),
        name: host.name,
        hostname: host.hostname,
        port: host.port,
        username: host.username,
        startup_command: host.startup_command,
    })
}

#[tauri::command]
pub async fn update_host(
    vault_manager: State<'_, VaultManagerState>,
    host_id: String,
    input: CreateHostInput,
) -> Result<HostInfo, String> {
    let manager = vault_manager.inner().lock().await;
    let vault = manager.get_current_vault().ok_or("No vault selected".to_string())?;
    
    let uuid = Uuid::parse_str(&host_id).map_err(|e| e.to_string())?;
    let mut host = vault.get_host(uuid).map_err(|e| e.to_string())?.ok_or("Host not found".to_string())?;
    
    host.name = input.name;
    host.hostname = input.hostname;
    host.port = input.port;
    host.username = input.username;
    host.startup_command = input.startup_command;
    
    vault.update_host(&host).map_err(|e| e.to_string())?;
    
    // Save vault after modification
    if let Some(selected_idx) = manager.get_selected_vault_index() {
        let _ = manager.get_cached_vaults()[selected_idx].storage.save(vault);
    }
    
    Ok(HostInfo {
        id: host.id.to_string(),
        name: host.name,
        hostname: host.hostname,
        port: host.port,
        username: host.username,
        startup_command: host.startup_command,
    })
}

#[tauri::command]
pub async fn delete_host(
    vault_manager: State<'_, VaultManagerState>,
    host_id: String,
) -> Result<(), String> {
    let manager = vault_manager.inner().lock().await;
    let vault = manager.get_current_vault().ok_or("No vault selected".to_string())?;
    
    let uuid = Uuid::parse_str(&host_id).map_err(|e| e.to_string())?;
    vault.delete_host(uuid).map_err(|e| e.to_string())?;
    
    // Save vault after modification
    if let Some(selected_idx) = manager.get_selected_vault_index() {
        let _ = manager.get_cached_vaults()[selected_idx].storage.save(vault);
    }
    
    Ok(())
}

// ============ CREDENTIAL COMMANDS ============

#[tauri::command]
pub async fn get_credentials(vault_manager: State<'_, VaultManagerState>) -> Result<Vec<CredentialInfo>, String> {
    let manager = vault_manager.inner().lock().await;
    let vault = manager.get_current_vault().ok_or("No vault selected".to_string())?;
    
    let credentials = vault.list_credentials().map_err(|e| e.to_string())?;
    
    Ok(credentials.into_iter().map(|cred| {
        CredentialInfo {
            id: cred.id.to_string(),
            name: cred.name.clone(),
            credential_type: credential_type_to_string(&cred.credential_type),
            has_passphrase: cred.passphrase.is_some(),
            username: cred.username.clone(),
        }
    }).collect())
}

#[tauri::command]
pub async fn add_credential(
    vault_manager: State<'_, VaultManagerState>,
    input: CreateCredentialInput,
) -> Result<CredentialInfo, String> {
    let manager = vault_manager.inner().lock().await;
    let vault = manager.get_current_vault().ok_or("No vault selected".to_string())?;
    
    let cred_type = string_to_credential_type(&input.credential_type);
    
    let credential = match cred_type {
        CredentialType::UsernamePassword => {
            Credential::new_username_password(
                input.name.clone(),
                input.username.ok_or("Username required for password credential")?,
                input.password.ok_or("Password required for password credential")?,
            )
        },
        _ => {
            Credential::new_ssh_key(
                input.name.clone(),
                cred_type.clone(),
                input.private_key.ok_or("Private key required for SSH key credential")?,
                input.public_key,
                input.passphrase.clone(),
            )
        }
    };
    
    vault.add_credential(&credential).map_err(|e| e.to_string())?;
    
    // Save vault after modification
    if let Some(selected_idx) = manager.get_selected_vault_index() {
        let _ = manager.get_cached_vaults()[selected_idx].storage.save(vault);
    }
    
    Ok(CredentialInfo {
        id: credential.id.to_string(),
        name: credential.name,
        credential_type: credential_type_to_string(&credential.credential_type),
        has_passphrase: credential.passphrase.is_some(),
        username: credential.username,
    })
}

#[tauri::command]
pub async fn delete_credential(
    vault_manager: State<'_, VaultManagerState>,
    credential_id: String,
) -> Result<(), String> {
    let manager = vault_manager.inner().lock().await;
    let vault = manager.get_current_vault().ok_or("No vault selected".to_string())?;
    
    let uuid = Uuid::parse_str(&credential_id).map_err(|e| e.to_string())?;
    vault.delete_credential(uuid).map_err(|e| e.to_string())?;
    
    // Save vault after modification
    if let Some(selected_idx) = manager.get_selected_vault_index() {
        let _ = manager.get_cached_vaults()[selected_idx].storage.save(vault);
    }
    
    Ok(())
}

// ============ HOST-CREDENTIAL LINKING ============

#[tauri::command]
pub async fn get_host_credentials(
    vault_manager: State<'_, VaultManagerState>,
    host_id: String,
) -> Result<Vec<(CredentialInfo, bool)>, String> {
    let manager = vault_manager.inner().lock().await;
    let vault = manager.get_current_vault().ok_or("No vault selected".to_string())?;
    
    let uuid = Uuid::parse_str(&host_id).map_err(|e| e.to_string())?;
    let linked = vault.get_host_credentials(uuid).map_err(|e| e.to_string())?;
    
    Ok(linked.into_iter().map(|(cred, is_default)| {
        (CredentialInfo {
            id: cred.id.to_string(),
            name: cred.name.clone(),
            credential_type: credential_type_to_string(&cred.credential_type),
            has_passphrase: cred.passphrase.is_some(),
            username: cred.username.clone(),
        }, is_default)
    }).collect())
}

#[tauri::command]
pub async fn link_credential_to_host(
    vault_manager: State<'_, VaultManagerState>,
    host_id: String,
    credential_id: String,
    is_default: bool,
) -> Result<(), String> {
    let manager = vault_manager.inner().lock().await;
    let vault = manager.get_current_vault().ok_or("No vault selected".to_string())?;
    
    let host_uuid = Uuid::parse_str(&host_id).map_err(|e| e.to_string())?;
    let cred_uuid = Uuid::parse_str(&credential_id).map_err(|e| e.to_string())?;
    
    vault.link_credential_to_host(host_uuid, cred_uuid, is_default).map_err(|e| e.to_string())?;
    
    // Save vault after modification
    if let Some(selected_idx) = manager.get_selected_vault_index() {
        let _ = manager.get_cached_vaults()[selected_idx].storage.save(vault);
    }
    
    Ok(())
}

#[tauri::command]
pub async fn unlink_credential_from_host(
    vault_manager: State<'_, VaultManagerState>,
    host_id: String,
    credential_id: String,
) -> Result<(), String> {
    let manager = vault_manager.inner().lock().await;
    let vault = manager.get_current_vault().ok_or("No vault selected".to_string())?;
    
    let host_uuid = Uuid::parse_str(&host_id).map_err(|e| e.to_string())?;
    let cred_uuid = Uuid::parse_str(&credential_id).map_err(|e| e.to_string())?;
    
    vault.unlink_credential_from_host(host_uuid, cred_uuid).map_err(|e| e.to_string())?;
    
    // Save vault after modification
    if let Some(selected_idx) = manager.get_selected_vault_index() {
        let _ = manager.get_cached_vaults()[selected_idx].storage.save(vault);
    }
    
    Ok(())
}