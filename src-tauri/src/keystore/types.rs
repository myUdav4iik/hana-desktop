use serde::{Deserialize, Serialize};
use chrono::{DateTime, Utc};
use base64::{Engine as _, engine::general_purpose::STANDARD as BASE64};

/// Size of the AES-256-GCM key in bytes (256 bits)
pub const VAULT_KEY_SIZE: usize = 32;

/// A 32-byte AES-256-GCM key used to encrypt/decrypt vaults
#[derive(Debug, Clone)]
pub struct VaultEncryptionKey([u8; VAULT_KEY_SIZE]);

impl VaultEncryptionKey {
    /// Create a new key from raw bytes
    pub fn from_bytes(bytes: [u8; VAULT_KEY_SIZE]) -> Self {
        Self(bytes)
    }

    /// Create a key from a base64-encoded string
    pub fn from_base64(encoded: &str) -> Result<Self, base64::DecodeError> {
        let bytes = BASE64.decode(encoded)?;
        if bytes.len() != VAULT_KEY_SIZE {
            return Err(base64::DecodeError::InvalidLength(bytes.len()));
        }
        let mut key = [0u8; VAULT_KEY_SIZE];
        key.copy_from_slice(&bytes);
        Ok(Self(key))
    }

    /// Export the key as a base64-encoded string
    pub fn to_base64(&self) -> String {
        BASE64.encode(&self.0)
    }

    /// Get the raw bytes of the key
    pub fn as_bytes(&self) -> &[u8; VAULT_KEY_SIZE] {
        &self.0
    }

    /// Generate a new random key
    pub fn generate() -> Self {
        use rand::RngCore;
        let mut key = [0u8; VAULT_KEY_SIZE];
        rand::rngs::OsRng.fill_bytes(&mut key);
        Self(key)
    }
}

impl Serialize for VaultEncryptionKey {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: serde::Serializer,
    {
        serializer.serialize_str(&self.to_base64())
    }
}

impl<'de> Deserialize<'de> for VaultEncryptionKey {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: serde::Deserializer<'de>,
    {
        let s = String::deserialize(deserializer)?;
        VaultEncryptionKey::from_base64(&s).map_err(serde::de::Error::custom)
    }
}

/// A single vault key entry in the KeyStore
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VaultKeyEntry {
    /// The unique identifier of the vault (UUID)
    pub vault_uid: String,
    /// The 32-byte AES-256-GCM key for this vault (base64 encoded in JSON)
    pub key: VaultEncryptionKey,
    /// Human-readable name for display
    pub vault_name: String,
    /// When this key was added to the keystore
    pub added_at: DateTime<Utc>,
    /// When this key was last used
    pub last_used: Option<DateTime<Utc>>,
}

impl VaultKeyEntry {
    /// Create a new vault key entry with an existing key
    pub fn new(vault_uid: String, key: VaultEncryptionKey, vault_name: String) -> Self {
        Self {
            vault_uid,
            key,
            vault_name,
            added_at: Utc::now(),
            last_used: None,
        }
    }

    /// Create a new vault key entry with a newly generated key
    pub fn generate(vault_uid: String, vault_name: String) -> Self {
        Self::new(vault_uid, VaultEncryptionKey::generate(), vault_name)
    }
}

/// The KeyStore structure that holds all vault encryption keys
/// 
/// This is stored as an encrypted JSON file on disk. The encryption key
/// for the KeyStore itself is stored in the OS credential manager.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct KeyStore {
    /// Version for migration purposes
    pub version: String,
    /// List of vault encryption keys
    pub vault_keys: Vec<VaultKeyEntry>,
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
    pub fn upsert_vault_key(&mut self, vault_uid: &str, key: VaultEncryptionKey, vault_name: &str) {
        if let Some(existing) = self.vault_keys.iter_mut().find(|k| k.vault_uid == vault_uid) {
            existing.key = key;
            existing.vault_name = vault_name.to_string();
        } else {
            self.vault_keys.push(VaultKeyEntry::new(
                vault_uid.to_string(),
                key,
                vault_name.to_string(),
            ));
        }
        self.modified_at = Utc::now();
    }

    /// Get a vault key entry by UID
    pub fn get_vault_key(&self, vault_uid: &str) -> Option<&VaultKeyEntry> {
        self.vault_keys.iter().find(|k| k.vault_uid == vault_uid)
    }

    /// Get the raw encryption key bytes for a vault
    pub fn get_vault_key_bytes(&self, vault_uid: &str) -> Option<[u8; VAULT_KEY_SIZE]> {
        self.get_vault_key(vault_uid).map(|entry| *entry.key.as_bytes())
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
