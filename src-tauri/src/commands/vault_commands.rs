use crate::vault::{VaultManager, VaultType};
use std::{collections::HashMap, sync::Arc};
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
    vault_id: usize,
    password: Option<String>,
    vault_manager: State<'_, VaultManagerState>
) -> Result<(), String> {
    let mut manager = vault_manager.inner().lock().await;
    
    if vault_id >= manager.get_cached_vaults().len() {
        return Err("Invalid vault ID".to_string());
    }

    let vault_name = manager.get_cached_vaults()[vault_id].storage.get_name();
    let entry_key = format!("vault_{}", vault_name);
    let entry = Entry::new("com.hanassh.desktop", &entry_key).map_err(|e| e.to_string())?;

    let pass_to_use = if let Some(pass) = password.clone() {
        pass
    } else {
        entry.get_password().map_err(|_| "Password not found and not provided".to_string())?
    };

    match manager.unlock_vault(vault_id, &pass_to_use) {
        Ok(_) => {
             if password.is_some() {
                 let _ = entry.set_password(&pass_to_use);
             }
             Ok(())
        },
        Err(e) => Err(e),
    }
}

#[tauri::command]
pub async fn create_vault(
    app_handle: tauri::AppHandle,
    name: String,
    vault_type: VaultType,
    password: String,
    config: Option<Value>,
    vault_manager: State<'_, VaultManagerState>,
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