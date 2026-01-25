use base64::prelude::*;
use keyring::Entry;

const SERVICE_NAME: &str = "com.hanassh.desktop";

pub fn store_binary(key_name: &str, key: Option<&[u8]>) -> Result<(), String> {
    let entry = Entry::new(SERVICE_NAME, key_name)
        .map_err(|e| format!("Failed to create keyring entry: {}", e))?;
    if let Some(key) = key {
        let key_b64 = BASE64_STANDARD.encode(key);
        entry
            .set_password(&key_b64)
            .map_err(|e| format!("Failed to store key: {}", e))?;
    }
    Ok(())
}

pub fn retrieve_binary(key_name: &str) -> Result<Vec<u8>, String> {
    let entry = Entry::new(SERVICE_NAME, key_name)
        .map_err(|e| format!("Failed to create keyring entry: {}", e))?;
    let key_b64 = entry
        .get_password()
        .map_err(|e| format!("Failed to retrieve key: {}", e))?;
    let key_bytes = BASE64_STANDARD.decode(&key_b64).map_err(|e| format!("Failed to decode key: {}", e))?;
    Ok(key_bytes)
}

pub fn store(key_name: &str, key: Option<&str>) -> Result<(), String> {
    let entry = Entry::new(SERVICE_NAME, key_name)
        .map_err(|e| format!("Failed to create keyring entry: {}", e))?;
    if let Some(key) = key {
        entry
            .set_password(key)
            .map_err(|e| format!("Failed to store key: {}", e))?;
    }
    Ok(())
}

pub fn retrieve(key_name: &str) -> Result<String, String> {
    let entry = Entry::new(SERVICE_NAME, key_name)
        .map_err(|e| format!("Failed to create keyring entry: {}", e))?;
    entry
        .get_password()
        .map_err(|e| format!("Failed to retrieve key: {}", e))
}

pub fn delete(key_name: &str) -> Result<(), String> {
    let entry = Entry::new(SERVICE_NAME, key_name)
        .map_err(|e| format!("Failed to create keyring entry: {}", e))?;
    entry
        .delete_credential()
        .map_err(|e| format!("Failed to delete key: {}", e))
}