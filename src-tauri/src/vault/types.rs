use serde::{Deserialize, Serialize};
use std::collections::HashMap;

/// Vault metadata from the server or local storage
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct VaultMetadata {
    pub id: String,
    pub name: String,
    pub hash: String,
    pub size_bytes: u64,
    pub metadata: VaultCustomMetadata,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub created_at: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub updated_at: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub last_synced_at: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct VaultCustomMetadata {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub secrets_count: Option<u32>,
    #[serde(flatten)]
    pub extra: HashMap<String, serde_json::Value>,
}

/// Vault storage type
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "lowercase")]
pub enum VaultStorageType {
    Local,
    Cloud,
    #[serde(rename = "self-hosted")]
    SelfHosted,
}

/// Local vault representation
#[derive(Debug, Clone)]
pub struct LocalVault {
    pub id: String,
    pub name: String,
    pub storage_type: VaultStorageType,
    pub encrypted_data: Vec<u8>,
    pub last_sync_hash: String,
    pub metadata: VaultCustomMetadata,
    pub is_dirty: bool,
    /// Local file path (for local file vaults)
    pub file_path: Option<String>,
}

/// Vault sync status
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "lowercase")]
pub enum SyncStatus {
    Idle,
    Syncing,
    Conflict,
    Error,
}

/// Vault state for UI
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct VaultState {
    pub id: String,
    pub name: String,
    pub storage_type: VaultStorageType,
    pub sync_status: SyncStatus,
    pub last_synced_at: Option<String>,
    pub secrets_count: Option<u32>,
    pub is_dirty: bool,
}

/// Conflict resolution strategy
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ConflictStrategy {
    #[serde(rename = "keep-local")]
    KeepLocal,
    #[serde(rename = "keep-remote")]
    KeepRemote,
    #[serde(rename = "auto-merge")]
    AutoMerge,
}

/// Server vault response (list endpoint)
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ServerVaultListResponse {
    pub vaults: Vec<VaultMetadata>,
}

/// Server vault create/update request
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ServerVaultRequest {
    pub id: String,
    pub name: String,
    pub data: String, // Base64 encoded
    pub hash: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub current_hash: Option<String>, // For optimistic locking
    pub metadata: VaultCustomMetadata,
}

/// Server vault response (single vault)
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ServerVaultResponse {
    pub id: String,
    pub name: String,
    pub hash: String,
    pub size_bytes: u64,
    pub metadata: VaultCustomMetadata,
    pub created_at: String,
    pub updated_at: String,
    pub last_synced_at: String,
}
