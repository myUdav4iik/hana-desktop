use crate::database::DatabaseManager;
use std::sync::Arc;

#[derive(serde::Deserialize, Debug, Clone)]
pub enum VaultType {
    Local,
    Cloud,
}

pub struct VaultManager {
    selected_vault_id: Option<String>,
}

impl VaultManager {
    pub fn new() -> Self {
        Self {
            selected_vault_id: None,
        }
    }

    pub fn get_selected_vault_id(&self) -> Option<&str> {
        self.selected_vault_id.as_deref()
    }

    pub fn set_selected_vault(&mut self, vault_id: String) {
        self.selected_vault_id = Some(vault_id);
    }

    pub fn lock_vault(&mut self) {
        self.selected_vault_id = None;
    }

    pub fn is_unlocked(&self) -> bool {
        self.selected_vault_id.is_some()
    }
}
