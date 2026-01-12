use portable_pty::{native_pty_system, CommandBuilder, PtySize};
use std::collections::HashMap;
use std::io::{Read, Write};
use std::sync::Arc;
use tauri::{AppHandle, Emitter, State};
use tokio::sync::Mutex;
use uuid::Uuid;

/// State to track active PTY sessions
pub struct PtyManager {
    sessions: HashMap<String, PtySession>,
}

struct PtySession {
    master: Box<dyn portable_pty::MasterPty + Send>,
    _child: Box<dyn portable_pty::Child + Send + Sync>,
    writer: Box<dyn Write + Send>,
}

impl PtyManager {
    pub fn new() -> Self {
        Self {
            sessions: HashMap::new(),
        }
    }

    /// Write data to a PTY session (for agent use)
    pub fn write_to_session(&mut self, pty_id: &str, data: &[u8]) -> Result<(), String> {
        let session = self
            .sessions
            .get_mut(pty_id)
            .ok_or_else(|| format!("PTY session {} not found", pty_id))?;

        write_to_session_internal(session, data)
    }
}

pub type PtyManagerState = Arc<Mutex<PtyManager>>;

/// Create a new local PTY session
#[tauri::command]
pub async fn create_local_pty(
    cols: u16,
    rows: u16,
    app: AppHandle,
    pty_manager: State<'_, PtyManagerState>,
) -> Result<String, String> {
    let pty_system = native_pty_system();
    let pty_id = Uuid::new_v4().to_string();

    let pair = pty_system
        .openpty(PtySize {
            rows,
            cols,
            pixel_width: 0,
            pixel_height: 0,
        })
        .map_err(|e| format!("Failed to create PTY: {}", e))?;

    // Determine the shell to use
    // On Windows, use PowerShell which has built-in Linux command aliases
    #[cfg(target_os = "windows")]
    let shell = {
        // Prefer PowerShell Core (pwsh) if available, otherwise Windows PowerShell
        if std::process::Command::new("pwsh").arg("-Version").output().is_ok() {
            "pwsh".to_string()
        } else {
            "powershell".to_string()
        }
    };

    #[cfg(not(target_os = "windows"))]
    let shell = std::env::var("SHELL").unwrap_or_else(|_| "/bin/bash".to_string());

    let mut cmd = CommandBuilder::new(&shell);
    
    // Set environment for better shell experience
    #[cfg(not(target_os = "windows"))]
    {
        cmd.env("TERM", "xterm-256color");
    }

    // On Windows PowerShell, add additional Linux command aliases
    #[cfg(target_os = "windows")]
    {
        // PowerShell already has these aliases built-in:
        // ls -> Get-ChildItem, cat -> Get-Content, cd -> Set-Location
        // pwd -> Get-Location, cp -> Copy-Item, mv -> Move-Item
        // rm -> Remove-Item, clear -> Clear-Host, echo -> Write-Output
        // ps -> Get-Process, kill -> Stop-Process
        
        // Set up additional aliases via -NoExit -Command
        cmd.args(&[
            "-NoLogo",
            "-NoExit", 
            "-Command",
            // Add extra aliases that PowerShell doesn't have by default
            "Set-Alias -Name touch -Value New-Item -ErrorAction SilentlyContinue; \
             Set-Alias -Name grep -Value Select-String -ErrorAction SilentlyContinue; \
             Set-Alias -Name which -Value Get-Command -ErrorAction SilentlyContinue; \
             Set-Alias -Name head -Value { param($Path, $n=10) Get-Content $Path -Head $n } -ErrorAction SilentlyContinue; \
             Set-Alias -Name tail -Value { param($Path, $n=10) Get-Content $Path -Tail $n } -ErrorAction SilentlyContinue; \
             function ll { Get-ChildItem -Force @args }; \
             function la { Get-ChildItem -Force @args }; \
             Clear-Host"
        ]);
    }

    let child = pair
        .slave
        .spawn_command(cmd)
        .map_err(|e| format!("Failed to spawn shell: {}", e))?;

    let writer = pair
        .master
        .take_writer()
        .map_err(|e| format!("Failed to get PTY writer: {}", e))?;

    let mut reader = pair
        .master
        .try_clone_reader()
        .map_err(|e| format!("Failed to get PTY reader: {}", e))?;

    // Spawn task to read from PTY and emit events
    let pty_id_clone = pty_id.clone();
    let app_clone = app.clone();
    std::thread::spawn(move || {
        let mut buf = [0u8; 4096];
        loop {
            match reader.read(&mut buf) {
                Ok(0) => break, // EOF
                Ok(n) => {
                    let data = buf[..n].to_vec();
                    let _ = app_clone.emit(
                        "pty-output",
                        serde_json::json!({
                            "ptyId": pty_id_clone,
                            "data": data,
                        }),
                    );
                }
                Err(e) => {
                    eprintln!("PTY read error: {}", e);
                    break;
                }
            }
        }
    });

    let session = PtySession {
        master: pair.master,
        _child: child,
        writer,
    };

    let mut manager = pty_manager.lock().await;
    manager.sessions.insert(pty_id.clone(), session);

    Ok(pty_id)
}

/// Write data to a PTY session
#[tauri::command]
pub async fn write_to_pty(
    pty_id: String,
    data: String,
    pty_manager: State<'_, PtyManagerState>,
) -> Result<(), String> {
    let mut manager = pty_manager.lock().await;
    let session = manager
        .sessions
        .get_mut(&pty_id)
        .ok_or_else(|| format!("PTY session {} not found", pty_id))?;

    session
        .writer
        .write_all(data.as_bytes())
        .map_err(|e| format!("Failed to write to PTY: {}", e))?;
    
    session
        .writer
        .flush()
        .map_err(|e| format!("Failed to flush PTY: {}", e))?;

    Ok(())
}

/// Write data to a PTY session (internal, for agent use)
pub fn write_to_session_internal(session: &mut PtySession, data: &[u8]) -> Result<(), String> {
    session
        .writer
        .write_all(data)
        .map_err(|e| format!("Failed to write to PTY: {}", e))?;
    
    session
        .writer
        .flush()
        .map_err(|e| format!("Failed to flush PTY: {}", e))?;

    Ok(())
}

/// Resize a PTY session
#[tauri::command]
pub async fn resize_pty(
    pty_id: String,
    cols: u16,
    rows: u16,
    pty_manager: State<'_, PtyManagerState>,
) -> Result<(), String> {
    let manager = pty_manager.lock().await;
    let session = manager
        .sessions
        .get(&pty_id)
        .ok_or_else(|| format!("PTY session {} not found", pty_id))?;

    session
        .master
        .resize(PtySize {
            rows,
            cols,
            pixel_width: 0,
            pixel_height: 0,
        })
        .map_err(|e| format!("Failed to resize PTY: {}", e))?;

    Ok(())
}

/// Close a PTY session
#[tauri::command]
pub async fn close_pty(
    pty_id: String,
    pty_manager: State<'_, PtyManagerState>,
) -> Result<(), String> {
    let mut manager = pty_manager.lock().await;
    manager.sessions.remove(&pty_id);
    Ok(())
}
