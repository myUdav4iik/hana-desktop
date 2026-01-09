use hana_vault::{Result, Vault, VaultError};
use super::VaultStorage;
use serde::Deserialize;
use serde_json::json;
use std::fs;
use std::path::PathBuf;
use tauri_plugin_store::StoreExt;

pub struct FileStorage {
    path: PathBuf,
}

impl FileStorage {
    pub fn new(path: impl Into<PathBuf>) -> Self {
        Self { path: path.into() }
    }
}

impl VaultStorage for FileStorage {
    fn fetch(&self, password: &str) -> Result<Vault> {
        let bytes = fs::read(&self.path).map_err(|e| hana_vault::VaultError::IoError(e))?;
        Vault::load_from_bytes(&bytes, password)
    }

    fn save(&self, vault: &Vault) -> Result<()> {
        let bytes = vault.export_to_bytes()?;
        fs::write(&self.path, &bytes).map_err(|e| hana_vault::VaultError::IoError(e))
    }

    fn delete(&self) -> Result<()> {
        if self.path.exists() {
            fs::remove_file(&self.path).map_err(|e| hana_vault::VaultError::IoError(e))?;
        }

        Ok(())
    }

    fn get_name(&self) -> String {
        self.path
            .file_stem()
            .and_then(|name| name.to_str())
            .unwrap_or("Unnamed Vault")
            .to_string()
    }

    fn set_name(&self, name: &str) -> () {
        let mut new_path = self.path.clone();
        new_path.set_file_name(format!("{}.hev", name));
        fs::rename(&self.path, &new_path).map_err(|e| hana_vault::VaultError::IoError(e)).ok();
    }

    fn get_uid(&self) -> Result<String> {
        let bytes = fs::read(&self.path).map_err(|e| hana_vault::VaultError::IoError(e))?;
        Vault::get_id_from_bytes(&bytes).map(|uid| uid.to_string())
    }
}

pub fn find_vaults(app_handle: &tauri::AppHandle) -> Result<Vec<Box<dyn VaultStorage + Send>>> {
    let store = app_handle.store("local_vaults_index.json").map_err(|e| hana_vault::VaultError::NotFound(e.to_string()))?;
    // store contains a "vaults" prop (array of objects with two props: path and is_shared)
    // is_shared is a boolean indicating whether the vault is on a shared drive, not used for now
    let vault_objects: Vec<VaultObject> = store
        .get("vaults")
        .and_then(|v| serde_json::from_value(v).ok())
        .unwrap_or_default();

    let vault_paths: Vec<String> = vault_objects.iter()
        .filter_map(|vault| {
            vault.path.clone()
        })
        .collect();

    let mut vaults: Vec<Box<dyn VaultStorage + Send>> = vec![];
    // TODO: Return FileStorage (VaultStorage) instances instead of paths
    vault_paths.iter().for_each(|vault_path| {
        let vault = FileStorage::new(vault_path);
        vaults.push(Box::new(vault));
    });

    Ok(vaults)
}

#[derive(Deserialize)]
struct VaultObject {
    path: Option<String>,
    is_shared: Option<bool>,
}

pub fn create_vault(
    app_handle: &tauri::AppHandle,
    name: String,
    password: String,
    path: PathBuf,
) -> Result<FileStorage> {
    let vault = Vault::new(&name, &password).map_err(|e| VaultError::NotFound(e.to_string()))?;

    let storage = FileStorage::new(path.clone());
    storage.save(&vault)?;

    let store = app_handle
        .store("local_vaults_index.json")
        .map_err(|e| hana_vault::VaultError::NotFound(e.to_string()))?;

    let mut vaults_val = store.get("vaults").unwrap_or(json!([]));

    if let Some(vaults_arr) = vaults_val.as_array_mut() {
        vaults_arr.push(json!({
            "path": path.to_string_lossy(),
            "is_shared": false
        }));
    }

    store
        .set("vaults".to_string(), vaults_val);
    store
        .save()
        .map_err(|e| hana_vault::VaultError::NotFound(e.to_string()))?;

    Ok(storage)
}
