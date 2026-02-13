use rusqlite::Connection;
use std::sync::Mutex;
use uuid::Uuid;
use chrono::Utc;

use crate::keystore::{KeyStoreManager, VaultEncryptionKey, VAULT_KEY_SIZE};
use super::schema::CREATE_TABLES;
use super::encryption::{encrypt_column, decrypt_column, encrypt_column_opt, decrypt_column_opt};

/// Represents a vault row in the database.
#[derive(Debug, Clone, serde::Serialize)]
pub struct VaultRow {
    pub id: String,
    pub name: String,
    pub source_type: String,
    pub created_at: String,
    pub modified_at: String,
}

/// Represents a host row in the database.
#[derive(Debug, Clone, serde::Serialize)]
pub struct HostRow {
    pub id: String,
    pub vault_id: String,
    pub name: String,
    pub hostname: String,
    pub port: u16,
    pub username: Option<String>,
    pub startup_command: Option<String>,
}

/// Represents a credential row in the database.
#[derive(Debug, Clone, serde::Serialize)]
pub struct CredentialRow {
    pub id: String,
    pub vault_id: String,
    pub name: String,
    pub credential_type: String,
    pub username: Option<String>,
    pub password: Option<String>,
    pub private_key: Option<String>,
    pub public_key: Option<String>,
    pub passphrase: Option<String>,
}

pub struct DatabaseManager {
    conn: Mutex<Connection>,
    keystore: Mutex<KeyStoreManager>,
}

impl DatabaseManager {
    /// Initialize the database and KeyStore. Creates the file and tables if they don't exist.
    pub fn init(app_handle: &tauri::AppHandle) -> Result<Self, String> {
        let app_data_dir = app_handle
            .path()
            .app_data_dir()
            .map_err(|e| format!("Failed to get app data dir: {}", e))?;

        std::fs::create_dir_all(&app_data_dir)
            .map_err(|e| format!("Failed to create app data dir: {}", e))?;

        let db_path = app_data_dir.join("hana.db");
        let conn = Connection::open(&db_path)
            .map_err(|e| format!("Failed to open database: {}", e))?;

        // Enable WAL mode for better concurrent performance
        conn.execute_batch("PRAGMA journal_mode=WAL; PRAGMA foreign_keys=ON;")
            .map_err(|e| format!("Failed to set pragmas: {}", e))?;

        conn.execute_batch(CREATE_TABLES)
            .map_err(|e| format!("Failed to create tables: {}", e))?;

        // Initialize the centralized KeyStore for per-vault encryption keys
        let keystore = KeyStoreManager::init(app_handle)
            .map_err(|e| format!("Failed to initialize KeyStore: {}", e))?;

        Ok(Self {
            conn: Mutex::new(conn),
            keystore: Mutex::new(keystore),
        })
    }

    /// Get the encryption key for a specific vault from the KeyStore.
    fn get_vault_key(&self, vault_id: &str) -> Result<[u8; VAULT_KEY_SIZE], String> {
        let keystore = self.keystore.lock().map_err(|e| e.to_string())?;
        keystore.get_vault_key(vault_id)
            .ok_or_else(|| format!("No encryption key found for vault '{}'", vault_id))
    }

    // ==================== VAULT OPERATIONS ====================

    /// Create a new vault and return its row.
    /// Generates a unique encryption key for the vault and stores it in the KeyStore.
    pub fn create_vault(&self, name: &str, source_type: &str) -> Result<VaultRow, String> {
        let id = Uuid::new_v4().to_string();
        let now = Utc::now().to_rfc3339();

        // Generate and store a unique encryption key for this vault
        let vault_key = VaultEncryptionKey::generate();
        {
            let mut keystore = self.keystore.lock().map_err(|e| e.to_string())?;
            keystore.upsert_vault_key(&id, vault_key, name)
                .map_err(|e| format!("Failed to store vault encryption key: {}", e))?;
        }

        let conn = self.conn.lock().map_err(|e| e.to_string())?;
        conn.execute(
            "INSERT INTO vaults (id, name, source_type, created_at, modified_at) VALUES (?1, ?2, ?3, ?4, ?5)",
            rusqlite::params![id, name, source_type, now, now],
        ).map_err(|e| format!("Failed to create vault: {}", e))?;

        Ok(VaultRow {
            id,
            name: name.to_string(),
            source_type: source_type.to_string(),
            created_at: now.clone(),
            modified_at: now,
        })
    }

    /// List all vaults.
    pub fn list_vaults(&self) -> Result<Vec<VaultRow>, String> {
        let conn = self.conn.lock().map_err(|e| e.to_string())?;
        let mut stmt = conn.prepare("SELECT id, name, source_type, created_at, modified_at FROM vaults")
            .map_err(|e| format!("Failed to prepare query: {}", e))?;

        let rows = stmt.query_map([], |row| {
            Ok(VaultRow {
                id: row.get(0)?,
                name: row.get(1)?,
                source_type: row.get(2)?,
                created_at: row.get(3)?,
                modified_at: row.get(4)?,
            })
        }).map_err(|e| format!("Failed to query vaults: {}", e))?;

        let mut vaults = Vec::new();
        for row in rows {
            vaults.push(row.map_err(|e| format!("Failed to read vault row: {}", e))?);
        }
        Ok(vaults)
    }

    /// Get a single vault by ID.
    pub fn get_vault(&self, vault_id: &str) -> Result<Option<VaultRow>, String> {
        let conn = self.conn.lock().map_err(|e| e.to_string())?;
        let mut stmt = conn.prepare("SELECT id, name, source_type, created_at, modified_at FROM vaults WHERE id = ?1")
            .map_err(|e| format!("Failed to prepare query: {}", e))?;

        let mut rows = stmt.query_map(rusqlite::params![vault_id], |row| {
            Ok(VaultRow {
                id: row.get(0)?,
                name: row.get(1)?,
                source_type: row.get(2)?,
                created_at: row.get(3)?,
                modified_at: row.get(4)?,
            })
        }).map_err(|e| format!("Failed to query vault: {}", e))?;

        match rows.next() {
            Some(row) => Ok(Some(row.map_err(|e| format!("Failed to read vault row: {}", e))?)),
            None => Ok(None),
        }
    }

    /// Delete a vault and all its hosts/credentials (cascading).
    /// Also removes the vault's encryption key from the KeyStore.
    pub fn delete_vault(&self, vault_id: &str) -> Result<(), String> {
        let conn = self.conn.lock().map_err(|e| e.to_string())?;
        conn.execute("DELETE FROM vaults WHERE id = ?1", rusqlite::params![vault_id])
            .map_err(|e| format!("Failed to delete vault: {}", e))?;
        drop(conn);

        // Remove the vault's encryption key from the KeyStore
        let mut keystore = self.keystore.lock().map_err(|e| e.to_string())?;
        if let Err(e) = keystore.remove_vault_key(vault_id) {
            eprintln!("Warning: failed to remove vault key from KeyStore: {}", e);
        }

        Ok(())
    }

    // ==================== HOST OPERATIONS ====================

    /// Add a host to a vault. Hostname and username are encrypted with the vault's key.
    pub fn add_host(
        &self,
        vault_id: &str,
        name: &str,
        hostname: &str,
        port: u16,
        username: Option<&str>,
        startup_command: Option<&str>,
    ) -> Result<HostRow, String> {
        let vault_key = self.get_vault_key(vault_id)?;

        let conn = self.conn.lock().map_err(|e| e.to_string())?;
        let id = Uuid::new_v4().to_string();
        let now = Utc::now().to_rfc3339();

        let encrypted_hostname = encrypt_column(&vault_key, hostname)?;
        let encrypted_username = encrypt_column_opt(&vault_key, username)?;

        conn.execute(
            "INSERT INTO hosts (id, vault_id, name, hostname, port, username, startup_command, created_at, modified_at) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
            rusqlite::params![id, vault_id, name, encrypted_hostname, port, encrypted_username, startup_command, now, now],
        ).map_err(|e| format!("Failed to add host: {}", e))?;

        Ok(HostRow {
            id,
            vault_id: vault_id.to_string(),
            name: name.to_string(),
            hostname: hostname.to_string(),
            port,
            username: username.map(|s| s.to_string()),
            startup_command: startup_command.map(|s| s.to_string()),
        })
    }

    /// List all hosts in a vault. Decrypts sensitive columns using the vault's key.
    pub fn list_hosts(&self, vault_id: &str) -> Result<Vec<HostRow>, String> {
        let vault_key = self.get_vault_key(vault_id)?;

        let conn = self.conn.lock().map_err(|e| e.to_string())?;
        let mut stmt = conn.prepare(
            "SELECT id, vault_id, name, hostname, port, username, startup_command FROM hosts WHERE vault_id = ?1"
        ).map_err(|e| format!("Failed to prepare query: {}", e))?;

        let rows = stmt.query_map(rusqlite::params![vault_id], |row| {
            Ok((
                row.get::<_, String>(0)?,
                row.get::<_, String>(1)?,
                row.get::<_, String>(2)?,
                row.get::<_, String>(3)?,
                row.get::<_, u16>(4)?,
                row.get::<_, Option<String>>(5)?,
                row.get::<_, Option<String>>(6)?,
            ))
        }).map_err(|e| format!("Failed to query hosts: {}", e))?;

        let mut hosts = Vec::new();
        for row in rows {
            let (id, vault_id, name, enc_hostname, port, enc_username, startup_command) =
                row.map_err(|e| format!("Failed to read host row: {}", e))?;

            let hostname = decrypt_column(&vault_key, &enc_hostname)?;
            let username = decrypt_column_opt(&vault_key, enc_username.as_deref())?;

            hosts.push(HostRow {
                id,
                vault_id,
                name,
                hostname,
                port,
                username,
                startup_command,
            });
        }
        Ok(hosts)
    }

    /// Get a single host by ID. Decrypts sensitive columns using the vault's key.
    pub fn get_host(&self, host_id: &str) -> Result<Option<HostRow>, String> {
        // Fetch raw (encrypted) data while holding the DB lock
        let raw_data: Option<(String, String, String, String, u16, Option<String>, Option<String>)> = {
            let conn = self.conn.lock().map_err(|e| e.to_string())?;
            let mut stmt = conn.prepare(
                "SELECT id, vault_id, name, hostname, port, username, startup_command FROM hosts WHERE id = ?1"
            ).map_err(|e| format!("Failed to prepare query: {}", e))?;

            let mut rows = stmt.query_map(rusqlite::params![host_id], |row| {
                Ok((
                    row.get::<_, String>(0)?,
                    row.get::<_, String>(1)?,
                    row.get::<_, String>(2)?,
                    row.get::<_, String>(3)?,
                    row.get::<_, u16>(4)?,
                    row.get::<_, Option<String>>(5)?,
                    row.get::<_, Option<String>>(6)?,
                ))
            }).map_err(|e| format!("Failed to query host: {}", e))?;

            match rows.next() {
                Some(row) => Some(row.map_err(|e| format!("Failed to read host row: {}", e))?),
                None => None,
            }
        };

        // Now decrypt outside the DB lock
        match raw_data {
            Some((id, vault_id, name, enc_hostname, port, enc_username, startup_command)) => {
                let vault_key = self.get_vault_key(&vault_id)?;
                let hostname = decrypt_column(&vault_key, &enc_hostname)?;
                let username = decrypt_column_opt(&vault_key, enc_username.as_deref())?;

                Ok(Some(HostRow {
                    id,
                    vault_id,
                    name,
                    hostname,
                    port,
                    username,
                    startup_command,
                }))
            }
            None => Ok(None),
        }
    }

    /// Update a host. Re-encrypts sensitive columns with the vault's key.
    pub fn update_host(
        &self,
        host_id: &str,
        name: &str,
        hostname: &str,
        port: u16,
        username: Option<&str>,
        startup_command: Option<&str>,
    ) -> Result<HostRow, String> {
        // First get vault_id to find the correct key
        let vault_id: String = {
            let conn = self.conn.lock().map_err(|e| e.to_string())?;
            conn.query_row(
                "SELECT vault_id FROM hosts WHERE id = ?1",
                rusqlite::params![host_id],
                |row| row.get(0),
            ).map_err(|e| format!("Host not found: {}", e))?
        };

        let vault_key = self.get_vault_key(&vault_id)?;

        let conn = self.conn.lock().map_err(|e| e.to_string())?;
        let now = Utc::now().to_rfc3339();

        let encrypted_hostname = encrypt_column(&vault_key, hostname)?;
        let encrypted_username = encrypt_column_opt(&vault_key, username)?;

        let affected = conn.execute(
            "UPDATE hosts SET name = ?1, hostname = ?2, port = ?3, username = ?4, startup_command = ?5, modified_at = ?6 WHERE id = ?7",
            rusqlite::params![name, encrypted_hostname, port, encrypted_username, startup_command, now, host_id],
        ).map_err(|e| format!("Failed to update host: {}", e))?;

        if affected == 0 {
            return Err("Host not found".to_string());
        }

        Ok(HostRow {
            id: host_id.to_string(),
            vault_id,
            name: name.to_string(),
            hostname: hostname.to_string(),
            port,
            username: username.map(|s| s.to_string()),
            startup_command: startup_command.map(|s| s.to_string()),
        })
    }

    /// Delete a host.
    pub fn delete_host(&self, host_id: &str) -> Result<(), String> {
        let conn = self.conn.lock().map_err(|e| e.to_string())?;
        conn.execute("DELETE FROM hosts WHERE id = ?1", rusqlite::params![host_id])
            .map_err(|e| format!("Failed to delete host: {}", e))?;
        Ok(())
    }

    // ==================== CREDENTIAL OPERATIONS ====================

    /// Add a credential to a vault. Sensitive fields are encrypted with the vault's key.
    pub fn add_credential(
        &self,
        vault_id: &str,
        name: &str,
        credential_type: &str,
        username: Option<&str>,
        password: Option<&str>,
        private_key: Option<&str>,
        public_key: Option<&str>,
        passphrase: Option<&str>,
    ) -> Result<CredentialRow, String> {
        let vault_key = self.get_vault_key(vault_id)?;

        let conn = self.conn.lock().map_err(|e| e.to_string())?;
        let id = Uuid::new_v4().to_string();
        let now = Utc::now().to_rfc3339();

        let enc_username = encrypt_column_opt(&vault_key, username)?;
        let enc_password = encrypt_column_opt(&vault_key, password)?;
        let enc_private_key = encrypt_column_opt(&vault_key, private_key)?;
        let enc_public_key = encrypt_column_opt(&vault_key, public_key)?;
        let enc_passphrase = encrypt_column_opt(&vault_key, passphrase)?;

        conn.execute(
            "INSERT INTO credentials (id, vault_id, name, credential_type, username, password, private_key, public_key, passphrase, created_at, modified_at) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11)",
            rusqlite::params![id, vault_id, name, credential_type, enc_username, enc_password, enc_private_key, enc_public_key, enc_passphrase, now, now],
        ).map_err(|e| format!("Failed to add credential: {}", e))?;

        Ok(CredentialRow {
            id,
            vault_id: vault_id.to_string(),
            name: name.to_string(),
            credential_type: credential_type.to_string(),
            username: username.map(|s| s.to_string()),
            password: password.map(|s| s.to_string()),
            private_key: private_key.map(|s| s.to_string()),
            public_key: public_key.map(|s| s.to_string()),
            passphrase: passphrase.map(|s| s.to_string()),
        })
    }

    /// List all credentials in a vault. Decrypts sensitive columns using the vault's key.
    /// Note: password and private_key are NOT returned in list view for security.
    pub fn list_credentials(&self, vault_id: &str) -> Result<Vec<CredentialRow>, String> {
        let vault_key = self.get_vault_key(vault_id)?;

        let conn = self.conn.lock().map_err(|e| e.to_string())?;
        let mut stmt = conn.prepare(
            "SELECT id, vault_id, name, credential_type, username, passphrase FROM credentials WHERE vault_id = ?1"
        ).map_err(|e| format!("Failed to prepare query: {}", e))?;

        let rows = stmt.query_map(rusqlite::params![vault_id], |row| {
            Ok((
                row.get::<_, String>(0)?,
                row.get::<_, String>(1)?,
                row.get::<_, String>(2)?,
                row.get::<_, String>(3)?,
                row.get::<_, Option<String>>(4)?,
                row.get::<_, Option<String>>(5)?,
            ))
        }).map_err(|e| format!("Failed to query credentials: {}", e))?;

        let mut credentials = Vec::new();
        for row in rows {
            let (id, vault_id, name, credential_type, enc_username, enc_passphrase) =
                row.map_err(|e| format!("Failed to read credential row: {}", e))?;

            let username = decrypt_column_opt(&vault_key, enc_username.as_deref())?;

            credentials.push(CredentialRow {
                id,
                vault_id,
                name,
                credential_type,
                username,
                password: None,
                private_key: None,
                public_key: None,
                passphrase: enc_passphrase, // Just indicate presence, don't decrypt
            });
        }
        Ok(credentials)
    }

    /// Delete a credential.
    pub fn delete_credential(&self, credential_id: &str) -> Result<(), String> {
        let conn = self.conn.lock().map_err(|e| e.to_string())?;
        conn.execute("DELETE FROM credentials WHERE id = ?1", rusqlite::params![credential_id])
            .map_err(|e| format!("Failed to delete credential: {}", e))?;
        Ok(())
    }

    // ==================== HOST-CREDENTIAL LINKING ====================

    /// Link a credential to a host.
    pub fn link_credential_to_host(
        &self,
        host_id: &str,
        credential_id: &str,
        is_default: bool,
    ) -> Result<(), String> {
        let conn = self.conn.lock().map_err(|e| e.to_string())?;
        conn.execute(
            "INSERT OR REPLACE INTO host_credentials (host_id, credential_id, is_default) VALUES (?1, ?2, ?3)",
            rusqlite::params![host_id, credential_id, is_default as i32],
        ).map_err(|e| format!("Failed to link credential to host: {}", e))?;
        Ok(())
    }

    /// Unlink a credential from a host.
    pub fn unlink_credential_from_host(
        &self,
        host_id: &str,
        credential_id: &str,
    ) -> Result<(), String> {
        let conn = self.conn.lock().map_err(|e| e.to_string())?;
        conn.execute(
            "DELETE FROM host_credentials WHERE host_id = ?1 AND credential_id = ?2",
            rusqlite::params![host_id, credential_id],
        ).map_err(|e| format!("Failed to unlink credential from host: {}", e))?;
        Ok(())
    }

    /// Get all credentials linked to a host (with is_default flag). Decrypts sensitive columns.
    pub fn get_host_credentials(&self, host_id: &str) -> Result<Vec<(CredentialRow, bool)>, String> {
        // First get the vault_id for this host to find the correct key
        let vault_id: String = {
            let conn = self.conn.lock().map_err(|e| e.to_string())?;
            conn.query_row(
                "SELECT vault_id FROM hosts WHERE id = ?1",
                rusqlite::params![host_id],
                |row| row.get(0),
            ).map_err(|e| format!("Host not found: {}", e))?
        };

        let vault_key = self.get_vault_key(&vault_id)?;

        let conn = self.conn.lock().map_err(|e| e.to_string())?;
        let mut stmt = conn.prepare(
            "SELECT c.id, c.vault_id, c.name, c.credential_type, c.username, c.passphrase, hc.is_default \
             FROM credentials c \
             JOIN host_credentials hc ON c.id = hc.credential_id \
             WHERE hc.host_id = ?1"
        ).map_err(|e| format!("Failed to prepare query: {}", e))?;

        let rows = stmt.query_map(rusqlite::params![host_id], |row| {
            Ok((
                row.get::<_, String>(0)?,
                row.get::<_, String>(1)?,
                row.get::<_, String>(2)?,
                row.get::<_, String>(3)?,
                row.get::<_, Option<String>>(4)?,
                row.get::<_, Option<String>>(5)?,
                row.get::<_, bool>(6)?,
            ))
        }).map_err(|e| format!("Failed to query host credentials: {}", e))?;

        let mut results = Vec::new();
        for row in rows {
            let (id, vault_id, name, credential_type, enc_username, enc_passphrase, is_default) =
                row.map_err(|e| format!("Failed to read credential row: {}", e))?;

            let username = decrypt_column_opt(&vault_key, enc_username.as_deref())?;

            results.push((
                CredentialRow {
                    id,
                    vault_id,
                    name,
                    credential_type,
                    username,
                    password: None,
                    private_key: None,
                    public_key: None,
                    passphrase: enc_passphrase,
                },
                is_default,
            ));
        }
        Ok(results)
    }
}

use tauri::Manager;
