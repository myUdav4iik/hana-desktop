use base64::{Engine as _, engine::general_purpose::STANDARD as BASE64};
use crate::security::UniversalEncryption;

/// Encrypt a string value for storage in a database column.
/// Returns a base64-encoded ciphertext string.
pub fn encrypt_column(encryption: &UniversalEncryption, plaintext: &str) -> Result<String, String> {
    let ciphertext = encryption.encrypt(plaintext.as_bytes())?;
    Ok(BASE64.encode(&ciphertext))
}

/// Decrypt a base64-encoded ciphertext string from a database column.
/// Returns the original plaintext string.
pub fn decrypt_column(encryption: &UniversalEncryption, encoded: &str) -> Result<String, String> {
    let ciphertext = BASE64.decode(encoded)
        .map_err(|e| format!("Failed to decode base64: {}", e))?;
    let plaintext = encryption.decrypt(&ciphertext)?;
    String::from_utf8(plaintext)
        .map_err(|e| format!("Failed to convert decrypted bytes to string: {}", e))
}

/// Encrypt an optional string value. Returns None if input is None.
pub fn encrypt_column_opt(encryption: &UniversalEncryption, plaintext: Option<&str>) -> Result<Option<String>, String> {
    match plaintext {
        Some(value) => Ok(Some(encrypt_column(encryption, value)?)),
        None => Ok(None),
    }
}

/// Decrypt an optional base64-encoded ciphertext string. Returns None if input is None.
pub fn decrypt_column_opt(encryption: &UniversalEncryption, encoded: Option<&str>) -> Result<Option<String>, String> {
    match encoded {
        Some(value) => Ok(Some(decrypt_column(encryption, value)?)),
        None => Ok(None),
    }
}
