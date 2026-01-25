use hana_vault::{Result, SecretKey, Vault};

pub trait VaultStorage {
    /// Fetch and decrypt a vault using the provided AES-256-GCM key
    fn fetch(&self, key: &SecretKey) -> Result<Vault>;
    fn save(&self, vault: &Vault) -> Result<()>;
    fn delete(&self) -> Result<()>;
    fn get_name(&self) -> String;
    fn set_name(&self, name: &str);
    fn get_uid(&self) -> Result<String>;
}
