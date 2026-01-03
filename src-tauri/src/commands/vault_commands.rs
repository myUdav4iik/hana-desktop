use crate::vault::{VaultManager, VaultType};
use std::{collections::HashMap, sync::Arc};
use serde_json::Value;
use tauri::State;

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
pub async fn select_vault(vault_id: usize, vault_manager: State<'_, VaultManagerState>) -> Result<(), String> {
  let mut manager = vault_manager.inner().lock().await;
  if vault_id >= manager.get_cached_vaults().len() {
    return Err("Invalid vault ID".to_string());
  }
  manager.set_selected_vault(vault_id);
  Ok(())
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