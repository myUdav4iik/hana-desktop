use base64::{Engine as _, engine::general_purpose::STANDARD as BASE64};
use aes_gcm::{
    aead::{Aead, AeadCore, KeyInit, OsRng},
    Aes256Gcm, Key, Nonce,
};

use crate::keystore::VAULT_KEY_SIZE;

/// Encrypt raw bytes using a 32-byte AES-256-GCM key.
/// Returns nonce (12 bytes) prepended to ciphertext.
fn encrypt_bytes(key: &[u8; VAULT_KEY_SIZE], plaintext: &[u8]) -> Result<Vec<u8>, String> {
    let aes_key = Key::<Aes256Gcm>::from_slice(key);
    let cipher = Aes256Gcm::new(aes_key);
    let nonce = Aes256Gcm::generate_nonce(&mut OsRng);

    let ciphertext = cipher
        .encrypt(&nonce, plaintext)
        .map_err(|e| format!("Encryption failed: {}", e))?;

    let mut result = nonce.to_vec();
    result.extend(ciphertext);
    Ok(result)
}

/// Decrypt bytes (nonce-prepended ciphertext) using a 32-byte AES-256-GCM key.
fn decrypt_bytes(key: &[u8; VAULT_KEY_SIZE], data: &[u8]) -> Result<Vec<u8>, String> {
    if data.len() < 12 {
        return Err("Ciphertext too short".to_string());
    }

    let aes_key = Key::<Aes256Gcm>::from_slice(key);
    let cipher = Aes256Gcm::new(aes_key);

    let (nonce_bytes, ciphertext) = data.split_at(12);
    let nonce = Nonce::from_slice(nonce_bytes);

    cipher
        .decrypt(nonce, ciphertext)
        .map_err(|e| format!("Decryption failed: {}", e))
}

/// Encrypt a string value for storage in a database column using a vault-specific key.
/// Returns a base64-encoded ciphertext string.
pub fn encrypt_column(key: &[u8; VAULT_KEY_SIZE], plaintext: &str) -> Result<String, String> {
    let ciphertext = encrypt_bytes(key, plaintext.as_bytes())?;
    Ok(BASE64.encode(&ciphertext))
}

/// Decrypt a base64-encoded ciphertext string from a database column using a vault-specific key.
/// Returns the original plaintext string.
pub fn decrypt_column(key: &[u8; VAULT_KEY_SIZE], encoded: &str) -> Result<String, String> {
    let ciphertext = BASE64.decode(encoded)
        .map_err(|e| format!("Failed to decode base64: {}", e))?;
    let plaintext = decrypt_bytes(key, &ciphertext)?;
    String::from_utf8(plaintext)
        .map_err(|e| format!("Failed to convert decrypted bytes to string: {}", e))
}

/// Encrypt an optional string value. Returns None if input is None.
pub fn encrypt_column_opt(key: &[u8; VAULT_KEY_SIZE], plaintext: Option<&str>) -> Result<Option<String>, String> {
    match plaintext {
        Some(value) => Ok(Some(encrypt_column(key, value)?)),
        None => Ok(None),
    }
}

/// Decrypt an optional base64-encoded ciphertext string. Returns None if input is None.
pub fn decrypt_column_opt(key: &[u8; VAULT_KEY_SIZE], encoded: Option<&str>) -> Result<Option<String>, String> {
    match encoded {
        Some(value) => Ok(Some(decrypt_column(key, value)?)),
        None => Ok(None),
    }
}
