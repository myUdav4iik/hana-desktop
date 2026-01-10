use crate::{oauth::TokenStorage, vault::{VaultManager, VaultType}};
use std::{collections::HashMap, sync::Arc};
use hana_vault::Vault;
use serde_json::{json, Value};
use tauri::State;
use keyring::Entry;

pub type VaultManagerState = Arc<tauri::async_runtime::Mutex<VaultManager>>;

#[tauri::command]
pub async fn list_vaults(app_handle: tauri::AppHandle, vault_manager: State<'_, VaultManagerState>) -> Result<Vec<HashMap<String, Value>>, String> {
  let mut manager = vault_manager.inner().lock().await;
  let vaults = manager.get_vaults(app_handle).await;

  let vaults_frontend: Vec<HashMap<String, Value>> = vaults.iter().enumerate().map(|(index, vault_item)| {
    let mut map = HashMap::new();
    map.insert("name".to_string(), Value::String(vault_item.storage.get_name()));
    let type_str = match vault_item.vault_type {
      VaultType::Local => "local",
      VaultType::Cloud => "cloud",
    };
    map.insert("sourceType".to_string(), Value::String(type_str.to_string()));
    map.insert("id".to_string(), Value::Number(index.into()));
    map
  }).collect();

  Ok(vaults_frontend)
}

#[tauri::command]
pub async fn select_vault(
    vault_manager: State<'_, VaultManagerState>,
    vault_id: usize,
    password: Option<String>,
) -> Result<(), String> {
    let mut manager = vault_manager.inner().lock().await;
    
    if vault_id >= manager.get_cached_vaults().len() {
        return Err("Invalid vault ID".to_string());
    }

    let uid = manager.get_cached_vaults()[vault_id].storage.get_uid().map_err(|e| e.to_string())?;
    let pass_to_use = TokenStorage::get_vault_password(&uid)?;

    match manager.unlock_vault(vault_id, &pass_to_use) {
        Ok(_) => {
             if password.is_some() {
                 let _ = TokenStorage::store_vault_password(&uid, &pass_to_use);
             }
             Ok(())
        },
        Err(e) => Err(e),
    }
}

#[tauri::command]
pub async fn create_vault(
    app_handle: tauri::AppHandle,
    vault_manager: State<'_, VaultManagerState>,
    name: String,
    vault_type: VaultType,
    password: String,
    config: Option<Value>,
) -> Result<(), String> {
    let mut manager = vault_manager.inner().lock().await;
    manager
        .create_vault(app_handle, name, vault_type, password, config)
        .await
}

#[tauri::command]
pub async fn get_hosts(vault_manager: State<'_, VaultManagerState>) -> Result<Vec<hana_vault::Host>, String> {
    let manager = vault_manager.inner().lock().await;
    let vault = manager.get_current_vault().ok_or("No vault selected".to_string())?;
    
    vault.list_hosts().map_err(|e| e.to_string())
}