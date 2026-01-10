use hana_vault::{Result, Vault};
use crate::vault::storage::VaultStorage;
use tauri_plugin_store::StoreExt;
use serde_json::Value;

use crate::vault::storage::cloud;

use super::storage::cloud::find_vaults as find_cloud_vaults;
use super::storage::local::find_vaults as find_local_vaults;

#[derive(serde::Deserialize, Debug, Clone)]
pub enum VaultType {
    Local,
    Cloud,
}

pub struct VaultItem {
    pub storage: Box<dyn VaultStorage + Send>,
    pub vault_type: VaultType,
}

pub struct VaultManager {
    vaults: Vec<VaultItem>,
    selected_vault: Option<usize>,
    current_vault: Option<Vault>,
}

impl VaultManager {
    pub fn new() -> Self {
        Self {
            vaults: Vec::new(),
            selected_vault: None,
            current_vault: None,
        }
    }

    pub fn get_cached_vaults(&self) -> &Vec<VaultItem> {
        &self.vaults
    }

    pub fn get_selected_vault(&self) -> Option<&VaultItem> {
        self.selected_vault.and_then(|index| self.vaults.get(index))
    }

    pub fn get_selected_vault_index(&self) -> Option<usize> {
        self.selected_vault
    }

    pub fn get_current_vault(&self) -> Option<&Vault> {
        self.current_vault.as_ref()
    }

    pub fn set_selected_vault(&mut self, index: usize) {
        if index < self.vaults.len() {
            self.selected_vault = Some(index);
        }
    }

    pub fn lock_vault(&mut self) {
        self.current_vault = None;
        self.selected_vault = None;
    }

    pub fn unlock_vault(&mut self, index: usize, password: &str) -> std::result::Result<(), String> {
        if index >= self.vaults.len() {
            return Err("Invalid vault ID".to_string());
        }

        let item = &self.vaults[index];
        let vault = item.storage.fetch(password).map_err(|e| e.to_string())?;

        self.current_vault = Some(vault);
        self.selected_vault = Some(index);
        Ok(())
    }

    async fn cache_vaults(&mut self, app_handle: tauri::AppHandle) {
        let local_vaults = find_local_vaults(&app_handle).ok();
        let cloud_vaults = find_cloud_vaults(&app_handle).await.ok();

        self.vaults.clear();

        if let Some(local_vaults) = local_vaults {
            self.vaults.extend(local_vaults.into_iter().map(|v| VaultItem {
                storage: v,
                vault_type: VaultType::Local,
            }));
        }

        if let Some(cloud_vaults) = cloud_vaults {
            self.vaults.extend(cloud_vaults.into_iter().map(|v| VaultItem {
                storage: v,
                vault_type: VaultType::Cloud,
            }));
        }
    }

    pub async fn create_vault(
        &mut self,
        app_handle: tauri::AppHandle,
        name: String,
        vault_type: VaultType,
        password: String,
        config: Option<Value>,
    ) -> std::result::Result<(), String> {
        let storage: Box<dyn VaultStorage + Send> = match vault_type {
            VaultType::Local => {
                let path_str = config
                    .as_ref()
                    .and_then(|c| c.get("path"))
                    .and_then(|v| v.as_str())
                    .ok_or("Path is required for local vault creation".to_string())?;

                let path = std::path::PathBuf::from(path_str).join(format!("{}.hev", name));
                

                Box::new(
                    super::storage::local::create_vault(&app_handle, password.clone(), path)
                        .map_err(|e| e.to_string())?,
                )
            }
            VaultType::Cloud => Box::new(
                super::storage::cloud::create_vault(&app_handle, name, password.clone())
                    .await
                    .map_err(|e| e.to_string())?,
            ),
        };

        self.vaults.push(VaultItem {
            storage,
            vault_type,
        });

        let new_index = self.vaults.len() - 1;
        self.unlock_vault(new_index, &password)?;

        Ok(())
    }

    pub async fn get_vaults(&mut self, app_handle: tauri::AppHandle) -> &Vec<VaultItem> {
        self.cache_vaults(app_handle).await;
        &self.vaults
    }
}
