use serde::{Deserialize, Serialize};
use chrono::{DateTime, Utc};

/// A single vault key entry in the KeyStore
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VaultKey {
    /// The unique identifier of the vault (UUID)
    pub vault_uid: String,
    /// The vault's encryption password/key
    pub password: String,
    /// Human-readable name for display
    pub vault_name: String,
    /// When this key was added to the keystore
    pub added_at: DateTime<Utc>,
    /// When this key was last used
    pub last_used: Option<DateTime<Utc>>,
}

impl VaultKey {
    pub fn new(vault_uid: String, password: String, vault_name: String) -> Self {
        Self {
            vault_uid,
            password,
            vault_name,
            added_at: Utc::now(),
            last_used: None,
        }
    }
}

/// The KeyStore structure that holds all vault keys
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct KeyStore {
    /// Version for migration purposes
    pub version: String,
    /// List of vault keys
    pub vault_keys: Vec<VaultKey>,
    /// When the keystore was created
    pub created_at: DateTime<Utc>,
    /// When the keystore was last modified
    pub modified_at: DateTime<Utc>,
}

impl Default for KeyStore {
    fn default() -> Self {
        Self {
            version: "1.0".to_string(),
            vault_keys: Vec::new(),
            created_at: Utc::now(),
            modified_at: Utc::now(),
        }
    }
}

impl KeyStore {
    pub fn new() -> Self {
        Self::default()
    }

    /// Add or update a vault key
    pub fn upsert_vault_key(&mut self, vault_uid: &str, password: &str, vault_name: &str) {
        if let Some(existing) = self.vault_keys.iter_mut().find(|k| k.vault_uid == vault_uid) {
            existing.password = password.to_string();
            existing.vault_name = vault_name.to_string();
        } else {
            self.vault_keys.push(VaultKey::new(
                vault_uid.to_string(),
                password.to_string(),
                vault_name.to_string(),
            ));
        }
        self.modified_at = Utc::now();
    }

    /// Get a vault key by UID
    pub fn get_vault_key(&self, vault_uid: &str) -> Option<&VaultKey> {
        self.vault_keys.iter().find(|k| k.vault_uid == vault_uid)
    }

    /// Remove a vault key
    pub fn remove_vault_key(&mut self, vault_uid: &str) -> bool {
        let initial_len = self.vault_keys.len();
        self.vault_keys.retain(|k| k.vault_uid != vault_uid);
        let removed = self.vault_keys.len() < initial_len;
        if removed {
            self.modified_at = Utc::now();
        }
        removed
    }

    /// Mark a vault key as recently used
    pub fn mark_used(&mut self, vault_uid: &str) {
        if let Some(key) = self.vault_keys.iter_mut().find(|k| k.vault_uid == vault_uid) {
            key.last_used = Some(Utc::now());
            self.modified_at = Utc::now();
        }
    }

    /// Check if a vault key exists
    pub fn has_vault_key(&self, vault_uid: &str) -> bool {
        self.vault_keys.iter().any(|k| k.vault_uid == vault_uid)
    }
}
