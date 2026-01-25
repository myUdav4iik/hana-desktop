use aes_gcm::{
    aead::{Aead, AeadCore, KeyInit, OsRng},
    Aes256Gcm, Key, Nonce,
};
use rand::RngCore;

use crate::security::credentials::{retrieve_binary, store_binary};

const CREDENTIAL_KEY: &str = "universal_encryption_master_key";
const MASTER_KEY_SIZE: usize = 32;

pub struct UniversalEncryption {
    master_key: [u8; MASTER_KEY_SIZE],
}

impl UniversalEncryption {
    /// Initialize UniversalEncryption with a given master key
    pub fn new(_app_handle: &tauri::AppHandle) -> Self {
        // Try to retrieve the key from the keyring
        if let Ok(key_vec) = retrieve_binary(CREDENTIAL_KEY) {
             if key_vec.len() == MASTER_KEY_SIZE {
                 let mut master_key = [0u8; MASTER_KEY_SIZE];
                 master_key.copy_from_slice(&key_vec);
                 return Self { master_key };
             }
        }

        // Generate a new random master key if retrieving failed or size was wrong
        let mut rng = rand::thread_rng();
        let mut master_key = [0u8; MASTER_KEY_SIZE];
        
        rng.fill_bytes(&mut master_key);
        // Store the new key in the keyring
        // We ignore the error here as we can't fail the constructor easily
        let _ = store_binary(CREDENTIAL_KEY, Some(&master_key));
        Self { master_key }
    }

    /// Encrypt data using the master key
    pub fn encrypt(&self, plaintext: &[u8]) -> Result<Vec<u8>, String> {
        let key = Key::<Aes256Gcm>::from_slice(&self.master_key);
        let cipher = Aes256Gcm::new(key);
        let nonce = Aes256Gcm::generate_nonce(&mut OsRng); // 96-bits; unique per message

        let ciphertext = cipher
            .encrypt(&nonce, plaintext)
            .map_err(|e| e.to_string())?;

        // Prepend nonce to ciphertext
        let mut result = nonce.to_vec();
        result.extend(ciphertext);

        Ok(result)
    }

    /// Decrypt data using the master key
    pub fn decrypt(&self, ciphertext: &[u8]) -> Result<Vec<u8>, String> {
        if ciphertext.len() < 12 {
            return Err("Ciphertext too short".to_string());
        }

        let key = Key::<Aes256Gcm>::from_slice(&self.master_key);
        let cipher = Aes256Gcm::new(key);

        let (nonce_bytes, ciphertext_bytes) = ciphertext.split_at(12);
        let nonce = Nonce::from_slice(nonce_bytes);

        let plaintext = cipher
            .decrypt(nonce, ciphertext_bytes)
            .map_err(|e| e.to_string())?;

        Ok(plaintext)
    }

    /// Get the master key (for testing or export purposes)
    pub fn get_master_key(&self) -> &[u8; MASTER_KEY_SIZE] {
        &self.master_key
    }
}