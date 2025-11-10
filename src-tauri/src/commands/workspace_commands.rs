use serde::{Deserialize, Serialize};
use tauri::{Manager, State};
use std::sync::{Arc, Mutex};

// Workspace types matching the frontend TypeScript types
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Workspace {
    pub id: String,
    pub name: String,
    pub source_type: WorkspaceSourceType,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub color: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub last_accessed: Option<i64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub sync_status: Option<String>,
    pub config: WorkspaceConfig,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum WorkspaceSourceType {
    Local,
    Cloud,
    #[serde(rename = "self-hosted")]
    SelfHosted,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "lowercase")]
pub enum WorkspaceConfig {
    Local { path: String },
    Cloud { endpoint: String, token: Option<String> },
    #[serde(rename = "self-hosted")]
    SelfHosted {
        endpoint: String,
        port: Option<u16>,
        auth_method: Option<String>,
    },
}

// Workspace manager state
pub struct WorkspaceManager {
    workspaces: Vec<Workspace>,
    active_workspace_id: Option<String>,
}

impl WorkspaceManager {
    pub fn new() -> Self {
        Self {
            workspaces: Vec::new(),
            active_workspace_id: None,
        }
    }

    pub fn add_workspace(&mut self, workspace: Workspace) {
        self.workspaces.push(workspace);
    }

    pub fn remove_workspace(&mut self, id: &str) -> bool {
        let len_before = self.workspaces.len();
        self.workspaces.retain(|w| w.id != id);

        // If we removed the active workspace, clear active_workspace_id
        if Some(id.to_string()) == self.active_workspace_id {
            self.active_workspace_id = None;
        }

        len_before != self.workspaces.len()
    }

    pub fn get_workspaces(&self) -> Vec<Workspace> {
        self.workspaces.clone()
    }

    pub fn set_active_workspace(&mut self, id: String) {
        self.active_workspace_id = Some(id);
    }

    pub fn get_active_workspace_id(&self) -> Option<String> {
        self.active_workspace_id.clone()
    }
}

pub type WorkspaceManagerState = Arc<Mutex<WorkspaceManager>>;

/// Get all configured workspaces
#[tauri::command]
pub async fn get_workspaces(
    workspace_manager: State<'_, WorkspaceManagerState>,
) -> Result<Vec<Workspace>, String> {
    let manager = workspace_manager.lock().map_err(|e| e.to_string())?;
    Ok(manager.get_workspaces())
}

/// Add a new workspace
#[tauri::command]
pub async fn add_workspace(
    workspace: Workspace,
    workspace_manager: State<'_, WorkspaceManagerState>,
) -> Result<(), String> {
    let mut manager = workspace_manager.lock().map_err(|e| e.to_string())?;
    manager.add_workspace(workspace);
    Ok(())
}

/// Remove a workspace by ID
#[tauri::command]
pub async fn remove_workspace(
    workspace_id: String,
    workspace_manager: State<'_, WorkspaceManagerState>,
) -> Result<bool, String> {
    let mut manager = workspace_manager.lock().map_err(|e| e.to_string())?;
    Ok(manager.remove_workspace(&workspace_id))
}

/// Set the active workspace
#[tauri::command]
pub async fn set_active_workspace(
    workspace_id: String,
    workspace_manager: State<'_, WorkspaceManagerState>,
) -> Result<(), String> {
    let mut manager = workspace_manager.lock().map_err(|e| e.to_string())?;
    manager.set_active_workspace(workspace_id);
    Ok(())
}

/// Get the active workspace ID
#[tauri::command]
pub async fn get_active_workspace(
    workspace_manager: State<'_, WorkspaceManagerState>,
) -> Result<Option<String>, String> {
    let manager = workspace_manager.lock().map_err(|e| e.to_string())?;
    Ok(manager.get_active_workspace_id())
}

/// Load a workspace and prepare it for use
/// This would handle loading the SQLite database or connecting to the API
#[tauri::command]
pub async fn load_workspace(
    workspace_id: String,
    workspace_manager: State<'_, WorkspaceManagerState>,
) -> Result<(), String> {
    let manager = workspace_manager.lock().map_err(|e| e.to_string())?;
    let workspace = manager
        .get_workspaces()
        .into_iter()
        .find(|w| w.id == workspace_id)
        .ok_or_else(|| format!("Workspace {} not found", workspace_id))?;

    match workspace.config {
        WorkspaceConfig::Local { path } => {
            // TODO: Load local SQLite database
            println!("Loading local workspace from: {}", path);
        }
        WorkspaceConfig::Cloud { endpoint, .. } => {
            // TODO: Connect to cloud API
            println!("Connecting to cloud workspace at: {}", endpoint);
        }
        WorkspaceConfig::SelfHosted { endpoint, port, .. } => {
            // TODO: Connect to self-hosted server
            println!(
                "Connecting to self-hosted workspace at: {}:{}",
                endpoint,
                port.unwrap_or(443)
            );
        }
    }

    Ok(())
}

/// Save workspace configuration to persistent storage
#[tauri::command]
pub async fn save_workspaces(
    workspace_manager: State<'_, WorkspaceManagerState>,
    app_handle: tauri::AppHandle,
) -> Result<(), String> {
    let manager = workspace_manager.lock().map_err(|e| e.to_string())?;
    let workspaces = manager.get_workspaces();

    // Get app data directory
    let app_data_dir = app_handle
        .path()
        .app_data_dir()
        .map_err(|e| format!("Failed to get app data directory: {}", e))?;

    // Ensure directory exists
    std::fs::create_dir_all(&app_data_dir)
        .map_err(|e| format!("Failed to create app data directory: {}", e))?;

    let workspaces_file = app_data_dir.join("workspaces.json");

    // Serialize and save workspaces
    let json = serde_json::to_string_pretty(&workspaces)
        .map_err(|e| format!("Failed to serialize workspaces: {}", e))?;

    std::fs::write(&workspaces_file, json)
        .map_err(|e| format!("Failed to write workspaces file: {}", e))?;

    Ok(())
}

/// Load workspace configuration from persistent storage
#[tauri::command]
pub async fn load_workspaces_from_storage(
    workspace_manager: State<'_, WorkspaceManagerState>,
    app_handle: tauri::AppHandle,
) -> Result<Vec<Workspace>, String> {
    let app_data_dir = app_handle
        .path()
        .app_data_dir()
        .map_err(|e| format!("Failed to get app data directory: {}", e))?;

    let workspaces_file = app_data_dir.join("workspaces.json");

    // If file doesn't exist, return empty list
    if !workspaces_file.exists() {
        return Ok(Vec::new());
    }

    // Read and parse workspaces file
    let json = std::fs::read_to_string(&workspaces_file)
        .map_err(|e| format!("Failed to read workspaces file: {}", e))?;

    let workspaces: Vec<Workspace> = serde_json::from_str(&json)
        .map_err(|e| format!("Failed to parse workspaces file: {}", e))?;

    // Update workspace manager
    let mut manager = workspace_manager.lock().map_err(|e| e.to_string())?;
    for workspace in &workspaces {
        manager.add_workspace(workspace.clone());
    }

    Ok(workspaces)
}
