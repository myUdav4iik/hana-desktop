#[tauri::command]
pub fn platform() -> String {
    return std::env::consts::OS.to_string();
}

#[tauri::command]
pub async fn open_url(url: String) -> Result<(), String> {
    open::that(&url).map_err(|e| format!("Failed to open browser: {}", e))?;

    Ok(())
}
