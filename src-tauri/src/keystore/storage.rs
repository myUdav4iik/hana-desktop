use super::types::KeyStore;
use aes_gcm::{
    aead::{Aead, KeyInit, OsRng},
    Aes256Gcm, Nonce,
};
use keyring::Entry;
use rand::RngCore;
use std::fs;
use std::path::PathBuf;
use tauri::Manager;

const SERVICE_NAME: &str = "com.hanassh.desktop";
const KEYSTORE_KEY_NAME: &str = "keystore_encryption_key";
const KEYSTORE_FILENAME: &str = "keystore.heks";
const NONCE_SIZE: usize = 12;
const KEY_SIZE: usize = 32;

#[derive(Debug)]
pub enum KeyStoreError {
    IoError(std::io::Error),
    SerializationError(String),
    EncryptionError(String),
    KeyringError(String),
    DecryptionError(String),
}

impl std::fmt::Display for KeyStoreError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            KeyStoreError::IoError(e) => write!(f, "IO error: {}", e),
            KeyStoreError::SerializationError(e) => write!(f, "Serialization error: {}", e),
            KeyStoreError::EncryptionError(e) => write!(f, "Encryption error: {}", e),
            KeyStoreError::KeyringError(e) => write!(f, "Keyring error: {}", e),
            KeyStoreError::DecryptionError(e) => write!(f, "Decryption error: {}", e),
        }
    }
}

impl std::error::Error for KeyStoreError {}

pub type Result<T> = std::result::Result<T, KeyStoreError>;

/// Manages the KeyStore - handles encryption, storage, and retrieval
pub struct KeyStoreManager {
    keystore: KeyStore,
    encryption_key: [u8; KEY_SIZE],
    file_path: PathBuf,
}

impl KeyStoreManager {
    /// Initialize the KeyStore manager. Creates a new keystore if one doesn't exist.
    pub fn init(app_handle: &tauri::AppHandle) -> Result<Self> {
        let app_data_dir = app_handle
            .path()
            .app_data_dir()
            .map_err(|e| KeyStoreError::IoError(std::io::Error::new(std::io::ErrorKind::NotFound, e.to_string())))?;

        // Ensure directory exists
        fs::create_dir_all(&app_data_dir).map_err(KeyStoreError::IoError)?;

        let file_path = app_data_dir.join(KEYSTORE_FILENAME);
        
        // Get or create encryption key from keyring
        let encryption_key = Self::get_or_create_encryption_key()?;

        // Load existing keystore or create new one
        let keystore = if file_path.exists() {
            Self::load_keystore(&file_path, &encryption_key)?
        } else {
            KeyStore::new()
        };

        let mut manager = Self {
            keystore,
            encryption_key,
            file_path,
        };

        // Save if we just created a new keystore
        if !manager.file_path.exists() {
            manager.save()?;
        }

        Ok(manager)
    }

    /// Get or create the encryption key from the system keyring
    fn get_or_create_encryption_key() -> Result<[u8; KEY_SIZE]> {
        let entry = Entry::new(SERVICE_NAME, KEYSTORE_KEY_NAME)
            .map_err(|e| KeyStoreError::KeyringError(format!("Failed to create keyring entry: {}", e)))?;

        // Try to get existing key
        match entry.get_password() {
            Ok(key_hex) => {
                // Decode the hex-encoded key
                let key_bytes = hex::decode(&key_hex)
                    .map_err(|e| KeyStoreError::KeyringError(format!("Failed to decode key: {}", e)))?;
                
                if key_bytes.len() != KEY_SIZE {
                    return Err(KeyStoreError::KeyringError("Invalid key size".to_string()));
                }
                
                let mut key = [0u8; KEY_SIZE];
                key.copy_from_slice(&key_bytes);
                Ok(key)
            }
            Err(_) => {
                // Generate new random key
                let mut key = [0u8; KEY_SIZE];
                OsRng.fill_bytes(&mut key);
                
                // Store as hex in keyring
                let key_hex = hex::encode(&key);
                entry
                    .set_password(&key_hex)
                    .map_err(|e| KeyStoreError::KeyringError(format!("Failed to store key: {}", e)))?;
                
                Ok(key)
            }
        }
    }

    /// Load and decrypt the keystore from disk
    fn load_keystore(path: &PathBuf, key: &[u8; KEY_SIZE]) -> Result<KeyStore> {
        let encrypted_data = fs::read(path).map_err(KeyStoreError::IoError)?;
        
        if encrypted_data.len() < NONCE_SIZE {
            return Err(KeyStoreError::DecryptionError("Invalid keystore file".to_string()));
        }

        // Extract nonce and ciphertext
        let (nonce_bytes, ciphertext) = encrypted_data.split_at(NONCE_SIZE);
        let nonce = Nonce::from_slice(nonce_bytes);

        // Decrypt
        let cipher = Aes256Gcm::new_from_slice(key)
            .map_err(|e| KeyStoreError::EncryptionError(e.to_string()))?;
        
        let plaintext = cipher
            .decrypt(nonce, ciphertext)
            .map_err(|e| KeyStoreError::DecryptionError(format!("Failed to decrypt keystore: {}", e)))?;

        // Deserialize
        serde_json::from_slice(&plaintext)
            .map_err(|e| KeyStoreError::SerializationError(e.to_string()))
    }

    /// Save the keystore to disk (encrypted)
    pub fn save(&self) -> Result<()> {
        // Serialize
        let plaintext = serde_json::to_vec(&self.keystore)
            .map_err(|e| KeyStoreError::SerializationError(e.to_string()))?;

        // Generate random nonce
        let mut nonce_bytes = [0u8; NONCE_SIZE];
        OsRng.fill_bytes(&mut nonce_bytes);
        let nonce = Nonce::from_slice(&nonce_bytes);

        // Encrypt
        let cipher = Aes256Gcm::new_from_slice(&self.encryption_key)
            .map_err(|e| KeyStoreError::EncryptionError(e.to_string()))?;
        
        let ciphertext = cipher
            .encrypt(nonce, plaintext.as_ref())
            .map_err(|e| KeyStoreError::EncryptionError(e.to_string()))?;

        // Combine nonce + ciphertext
        let mut output = Vec::with_capacity(NONCE_SIZE + ciphertext.len());
        output.extend_from_slice(&nonce_bytes);
        output.extend_from_slice(&ciphertext);

        // Write to file
        fs::write(&self.file_path, &output).map_err(KeyStoreError::IoError)?;

        Ok(())
    }

    /// Add or update a vault key
    pub fn upsert_vault_key(&mut self, vault_uid: &str, password: &str, vault_name: &str) -> Result<()> {
        self.keystore.upsert_vault_key(vault_uid, password, vault_name);
        self.save()
    }

    /// Get a vault's password from the keystore
    pub fn get_vault_password(&self, vault_uid: &str) -> Option<String> {
        self.keystore.get_vault_key(vault_uid).map(|k| k.password.clone())
    }

    /// Check if a vault key exists in the keystore
    pub fn has_vault_key(&self, vault_uid: &str) -> bool {
        self.keystore.has_vault_key(vault_uid)
    }

    /// Remove a vault key from the keystore
    pub fn remove_vault_key(&mut self, vault_uid: &str) -> Result<bool> {
        let removed = self.keystore.remove_vault_key(vault_uid);
        if removed {
            self.save()?;
        }
        Ok(removed)
    }

    /// Mark a vault key as recently used
    pub fn mark_vault_used(&mut self, vault_uid: &str) -> Result<()> {
        self.keystore.mark_used(vault_uid);
        self.save()
    }

    /// Get a reference to the underlying keystore
    pub fn keystore(&self) -> &KeyStore {
        &self.keystore
    }

    /// Check if the keystore file exists
    pub fn keystore_exists(app_handle: &tauri::AppHandle) -> bool {
        if let Ok(app_data_dir) = app_handle.path().app_data_dir() {
            app_data_dir.join(KEYSTORE_FILENAME).exists()
        } else {
            false
        }
    }
}
