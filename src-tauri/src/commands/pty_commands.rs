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

    // Resolve the user's full login environment.
    // When launched from a desktop entry (Finder, GNOME, etc.), the process
    // environment has a minimal PATH (e.g. /usr/bin:/bin). We run a login
    // shell to capture the user's real PATH from their profile files.
    #[cfg(not(target_os = "windows"))]
    let login_env = resolve_login_environment(&shell);

    #[cfg(not(target_os = "windows"))]
    {
        // Start with the resolved login environment if available,
        // otherwise fall back to the process environment
        if let Some(ref env_map) = login_env {
            for (k, v) in env_map {
                cmd.env(k, v);
            }
        } else {
            for (k, v) in std::env::vars() {
                cmd.env(k, v);
            }
        }

        cmd.env("TERM", "xterm-256color");
        // Prevent the shell from sending queries before the terminal emulator
        // is fully attached. The frontend will send a resize after connecting.
        cmd.env("LC_ALL", std::env::var("LC_ALL").unwrap_or_else(|_|
            std::env::var("LANG").unwrap_or_else(|_| "en_US.UTF-8".to_string())
        ));

        // Launch as a login shell so that profile files (PATH, aliases, etc.)
        // are sourced even if the resolved env missed something
        cmd.args(&["-l"]);
    }

    #[cfg(target_os = "windows")]
    {
        // Inherit the process environment on Windows
        for (k, v) in std::env::vars() {
            cmd.env(k, v);
        }
    }

    // On Windows PowerShell, suppress startup noise
    #[cfg(target_os = "windows")]
    {
        cmd.args(&[
            "-NoLogo",
            "-NoProfile",
            "-NoExit"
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

/// Resolve the user's login shell environment by spawning a login shell
/// and capturing its environment variables. This ensures we get the full
/// PATH and other vars set by .profile, .bashrc, .zshrc, config.fish, etc.
#[cfg(not(target_os = "windows"))]
fn resolve_login_environment(shell: &str) -> Option<HashMap<String, String>> {
    use std::process::Command;

    // Determine the right command to print env from a login shell
    let shell_basename = std::path::Path::new(shell)
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("bash");

    let output = match shell_basename {
        "fish" => {
            // Fish uses a different syntax
            Command::new(shell)
                .args(&["--login", "-c", "env"])
                .output()
        }
        _ => {
            // POSIX-compatible shells (bash, zsh, sh, etc.)
            Command::new(shell)
                .args(&["-l", "-c", "env"])
                .output()
        }
    };

    match output {
        Ok(out) if out.status.success() => {
            let env_str = String::from_utf8_lossy(&out.stdout);
            let mut env_map = HashMap::new();
            for line in env_str.lines() {
                if let Some((key, value)) = line.split_once('=') {
                    // Skip variables that shouldn't be inherited
                    if key == "_" || key == "SHLVL" || key == "PWD" {
                        continue;
                    }
                    env_map.insert(key.to_string(), value.to_string());
                }
            }
            if env_map.contains_key("PATH") {
                Some(env_map)
            } else {
                None // Something went wrong, fall back
            }
        }
        _ => None, // Failed to resolve, fall back to process env
    }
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
