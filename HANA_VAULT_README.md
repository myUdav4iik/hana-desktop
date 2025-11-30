# Hana Vault Format 2.0

A secure, production-ready Rust library for storing SSH credentials, hosts, and sensitive data using **encrypted SQLite** with SQLCipher.

[![License: MIT](https://img.shields.io/badge/License-MIT-yellow.svg)](https://opensource.org/licenses/MIT)
[![Rust](https://img.shields.io/badge/rust-1.70%2B-orange.svg)](https://www.rust-lang.org)

## ✨ Features

- 🔐 **Encrypted SQLite Storage** - All data stored in encrypted in-memory SQLite database using SQLCipher
- 📦 **Binary Encryption** - Export/import vaults as encrypted bytes (perfect for network transmission)
- 🔄 **Autonomous Migrations** - Schema versioning with automatic migration system
- 🔑 **Multiple Auth Types** - Support for username/password, RSA, OpenSSH, Ed25519, ECDSA, and certificate-based authentication
- 🖥️ **Host Management** - Store hosts with startup commands, environment variables, and custom encodings
- 🛡️ **Industry-Standard Crypto** - AES-256-GCM with PBKDF2 key derivation (600,000 iterations)
- 🚫 **Zero Plaintext** - Raw SQLite database **never** exposed - only encrypted formats allowed
- 🧹 **Memory Safety** - Sensitive data automatically zeroized on drop
- ✅ **Tauri-Ready** - Designed specifically for easy integration with Tauri desktop apps

## 🔒 Security Features

### Multi-Layer Security

1. **In-Memory SQLite Database**
   - Database exists only in RAM, never on disk
   - Isolated from filesystem exposure
   - Automatic cleanup on process termination

2. **Binary Format Encryption**
   - AES-256-GCM for authenticated encryption
   - PBKDF2-HMAC-SHA256 with 600,000 iterations (OWASP recommendation)
   - SHA-256 checksums for integrity verification
   - Random salt and nonce for each encryption operation

3. **Security Best Practices**
   - No plaintext SQLite ever written to disk
   - In-memory database only
   - Zeroization of sensitive data
   - Foreign key constraints for data integrity
   - Prepared statements to prevent SQL injection

## 📦 Installation

Add to your `Cargo.toml`:

```toml
[dependencies]
hana-vault = "2.0"
```

## 🚀 Quick Start

```rust
use hana_vault::{Vault, Host, Credential};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    // Create a new vault
    let vault = Vault::new("My SSH Vault", "secure_password")?;

    // Add a host with environment variables
    let mut host = Host::new("Production Server".to_string(), "prod.example.com".to_string(), 22);
    host.add_env_var("NODE_ENV".to_string(), "production".to_string());
    host = host.with_startup_command("source ~/.profile".to_string());
    host = host.with_username("deploy".to_string());

    vault.add_host(&host)?;

    // Add SSH key credentials
    let cred = Credential::new_ssh_key(
        "Deploy Key".to_string(),
        hana_vault::CredentialType::OpenSsh,
        "-----BEGIN OPENSSH PRIVATE KEY-----\n...".to_string(),
        Some("ssh-ed25519 AAAAC3...".to_string()),
        None, // Optional passphrase
    );

    vault.add_credential(&cred)?;

    // Link credential to host
    vault.link_credential_to_host(host.id, cred.id, true)?;

    // Save to encrypted file
    vault.save_to_file(std::path::Path::new("vault.hev"))?;

    // Or export as encrypted bytes (e.g., to send to server)
    let encrypted_bytes = vault.export_to_bytes()?;

    Ok(())
}
```

## 📖 Usage Examples

### Loading Vaults

```rust
use hana_vault::Vault;
use std::path::Path;

// Load from encrypted file
let vault = Vault::load_from_file(Path::new("vault.hev"), "password")?;

// Load from encrypted bytes (e.g., received from server)
let vault = Vault::load_from_bytes(&encrypted_bytes, "password")?;
```

### Managing Hosts

```rust
use hana_vault::Host;

// Create a host
let mut host = Host::new("Web Server".to_string(), "web.example.com".to_string(), 22);

// Add startup command
host = host.with_startup_command("cd /var/www && source env.sh".to_string());

// Set custom encoding
host = host.with_encoding("UTF-8".to_string());

// Add environment variables
host.add_env_var("PATH".to_string(), "/usr/local/bin:/usr/bin".to_string());
host.add_env_var("PORT".to_string(), "3000".to_string());

vault.add_host(&host)?;

// List all hosts
let hosts = vault.list_hosts()?;

// Get specific host
let host = vault.get_host(host_id)?;

// Update host
host.port = 2222;
vault.update_host(&host)?;

// Delete host
vault.delete_host(host_id)?;
```

### Managing Credentials

```rust
use hana_vault::{Credential, CredentialType};

// Username/Password credentials
let cred = Credential::new_username_password(
    "Admin Login".to_string(),
    "admin".to_string(),
    "super_secret_password".to_string(),
);
vault.add_credential(&cred)?;

// RSA key credentials
let rsa_cred = Credential::new_ssh_key(
    "RSA Key".to_string(),
    CredentialType::Rsa,
    "-----BEGIN RSA PRIVATE KEY-----\n...".to_string(),
    Some("ssh-rsa AAAAB3...".to_string()),
    Some("key_passphrase".to_string()),
);
vault.add_credential(&rsa_cred)?;

// Ed25519 key credentials
let ed25519_cred = Credential::new_ssh_key(
    "Ed25519 Key".to_string(),
    CredentialType::Ed25519,
    "-----BEGIN OPENSSH PRIVATE KEY-----\n...".to_string(),
    Some("ssh-ed25519 AAAAC3...".to_string()),
    None,
);
vault.add_credential(&ed25519_cred)?;

// List all credentials
let credentials = vault.list_credentials()?;

// Update credential
cred.name = "Updated Name".to_string();
vault.update_credential(&cred)?;

// Delete credential
vault.delete_credential(cred_id)?;
```

### Linking Credentials to Hosts

```rust
// Link a credential to a host (set as default)
vault.link_credential_to_host(host_id, credential_id, true)?;

// Link another credential to the same host (not default)
vault.link_credential_to_host(host_id, another_credential_id, false)?;

// Get all credentials for a host
let host_creds = vault.get_host_credentials(host_id)?;
for (credential, is_default) in host_creds {
    println!("{}: {} (default: {})", credential.id, credential.name, is_default);
}

// Unlink credential from host
vault.unlink_credential_from_host(host_id, credential_id)?;
```

## 🖥️ Tauri Integration

Perfect for Tauri desktop applications! See the [examples/tauri_integration.rs](examples/tauri_integration.rs) for a complete example.

```rust
use hana_vault::{Vault, VaultError};
use std::sync::Mutex;
use tauri::State;

// Application state
struct AppState {
    vault: Mutex<Option<Vault>>,
}

#[tauri::command]
fn create_vault(name: String, password: String, state: State<AppState>) -> Result<(), String> {
    let vault = Vault::new(&name, &password).map_err(|e| e.to_string())?;
    *state.vault.lock().unwrap() = Some(vault);
    Ok(())
}

#[tauri::command]
fn save_vault(path: String, state: State<AppState>) -> Result<(), String> {
    let vault = state.vault.lock().unwrap();
    let vault = vault.as_ref().ok_or("No vault loaded")?;
    vault.save_to_file(std::path::Path::new(&path)).map_err(|e| e.to_string())
}

// Register commands in main.rs
fn main() {
    tauri::Builder::default()
        .manage(AppState { vault: Mutex::new(None) })
        .invoke_handler(tauri::generate_handler![create_vault, save_vault])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
```

## 🗄️ Database Schema

The library uses an SQLite database with the following schema:

- **`vault_metadata`** - Vault name, description, and timestamps
- **`hosts`** - Host configurations (hostname, port, startup commands, encoding, etc.)
- **`host_env_vars`** - Environment variables for hosts
- **`credentials`** - Authentication credentials (all types)
- **`host_credentials`** - Many-to-many relationship between hosts and credentials
- **`schema_version`** - Automatic migration tracking

## 🔄 Versioning & Migrations

The library includes an **autonomous migration system** that:

- Automatically detects schema version on vault load
- Runs pending migrations seamlessly
- Ensures backward compatibility
- Tracks applied migrations

Migrations run automatically when you load a vault, ensuring it's always at the latest schema version.

## 🧪 Testing

Run the comprehensive test suite:

```bash
cargo test
```

Run tests with output:

```bash
cargo test -- --nocapture
```

## 📝 API Reference

### Core Types

- **`Vault`** - Main vault structure for managing encrypted data
  - `new(name, password)` - Create new vault
  - `load_from_file(path, password)` - Load from encrypted file
  - `load_from_bytes(bytes, password)` - Load from encrypted bytes
  - `save_to_file(path)` - Save to encrypted file
  - `export_to_bytes()` - Export as encrypted bytes

- **`Host`** - Host configuration
  - `new(name, hostname, port)` - Create new host
  - `with_startup_command(cmd)` - Set startup command
  - `with_encoding(encoding)` - Set custom encoding
  - `add_env_var(key, value)` - Add environment variable

- **`Credential`** - Authentication credential
  - `new_username_password(name, username, password)` - Create password credential
  - `new_ssh_key(name, type, private_key, public_key, passphrase)` - Create SSH key credential

- **`CredentialType`** - Enum of supported authentication types
  - `UsernamePassword`
  - `Rsa`
  - `OpenSsh`
  - `Ed25519`
  - `Ecdsa`
  - `Certificate`
  - `Custom`

### Error Handling

All operations return `Result<T, VaultError>`:

```rust
use hana_vault::{Vault, VaultError};

match Vault::load_from_file(path, password) {
    Ok(vault) => println!("Vault loaded successfully"),
    Err(VaultError::InvalidPassword) => eprintln!("Wrong password"),
    Err(VaultError::CorruptedData(msg)) => eprintln!("Data corruption: {}", msg),
    Err(e) => eprintln!("Error: {}", e),
}
```

## 🔐 File Format

Encrypted vault files (`.hev`) have the following structure:

```
┌─────────────────────────────────────────┐
│ Header (52 bytes, unencrypted)          │
│  ├─ Magic bytes (8 bytes): "HANAVLT2"   │
│  ├─ Version (4 bytes): u32              │
│  ├─ Checksum (32 bytes): SHA-256        │
│  └─ Data size (8 bytes): u64            │
├─────────────────────────────────────────┤
│ Encrypted Data                          │
│  ├─ Salt (32 bytes)                     │
│  ├─ Nonce (12 bytes)                    │
│  └─ Ciphertext (variable)               │
│      └─ Encrypted SQLite database       │
└─────────────────────────────────────────┘
```

## 🛣️ Roadmap

- [ ] Vault syncing capabilities
- [ ] Export to various formats (JSON, CSV)
- [ ] Vault search and filtering
- [ ] Audit logging
- [ ] Hardware security module (HSM) support
- [ ] Biometric authentication integration

## 🤝 Contributing

Contributions are welcome! Please ensure:

- All tests pass (`cargo test`)
- Code follows Rust conventions (`cargo fmt`, `cargo clippy`)
- Security implications are considered
- Documentation is updated

## 📄 License

This project is licensed under the MIT License - see the [LICENSE](LICENSE) file for details.

## 🔗 Related Projects

- [SQLCipher](https://www.zetetic.net/sqlcipher/) - SQLite extension providing transparent encryption

## ⚠️ Security Notice

This library implements industry-standard cryptographic practices, but:

- Always use strong, unique passwords for vaults
- Keep vault files in secure locations
- Regularly backup encrypted vaults
- Never commit vault files or passwords to version control
- Consider using hardware security keys for additional protection

For security issues, please report privately to the maintainers.

---

Built with ❤️ for the Rust and security communities.