use hana_vault::{Result, Vault};

pub trait VaultStorage {
    fn fetch(&self, password: &str) -> Result<Vault>;
    fn save(&self, vault: &Vault) -> Result<()>;
    fn delete(&self) -> Result<()>;
    fn get_name(&self) -> String;
    fn set_name(&self, name: &str);
    fn get_uid(&self) -> Result<String>;
}
