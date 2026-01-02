use hana_vault::{Result, Vault, VaultStorage};
use tauri_plugin_store::StoreExt;

use crate::vault::storage::cloud;

use super::storage::cloud::find_vaults as find_cloud_vaults;
use super::storage::local::find_vaults as find_local_vaults;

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
    selected_vault: usize,
}

impl VaultManager {
    pub fn new() -> Self {
        Self {
            vaults: Vec::new(),
            selected_vault: 0,
        }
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

    pub async fn get_vaults(&mut self, app_handle: tauri::AppHandle) -> &Vec<VaultItem> {
        self.cache_vaults(app_handle).await;
        &self.vaults
    }
}
