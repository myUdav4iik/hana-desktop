//! Tauri commands for the AI agent
//!
//! These commands allow the frontend to:
//! - Start an agent session for a terminal
//! - Send messages to the agent
//! - Configure AI settings

use crate::agent::{
    Agent, AgentConfig, AgentStreamEvent, ClientConfig, Message, ModelSettings,
    ToolContext, UsageLimits,
    terminal_tools::{TerminalToolState, CommandExecutor, create_terminal_tools},
};
use crate::oauth::TokenStorage;
use super::ssh_commands::SSHManagerState;
use super::pty_commands::PtyManagerState;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use tauri::{AppHandle, Emitter, State};
use tokio::sync::{mpsc, RwLock};

/// State for managing agent sessions
pub struct AgentManagerState {
    /// Active agent sessions by terminal ID
    sessions: RwLock<HashMap<String, AgentSession>>,
    /// Terminal tool state (shared across sessions)
    terminal_state: Arc<TerminalToolState>,
    /// SSH manager reference for executing commands
    ssh_manager: SSHManagerState,
    /// PTY manager reference for local terminals
    pty_manager: PtyManagerState,
    /// AI configuration
    config: RwLock<AIConfig>,
}

struct AgentSession {
    agent: Agent,
    messages: Vec<Message>,
    /// Connection ID for this session (needed for sending commands)
    connection_id: String,
    /// Search counter to enforce single search per request
    search_counter: Arc<AtomicUsize>,
    /// Cancel flag to abort running operations
    is_cancelled: Arc<std::sync::atomic::AtomicBool>,
}

/// AI configuration that can be set by the user
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AIConfig {
    /// Use Hana's built-in proxy (default) - requires login
    pub use_hana_proxy: bool,
    /// Custom API base URL (only used when use_hana_proxy is false)
    pub custom_api_url: Option<String>,
    /// Custom API key (only used when use_hana_proxy is false)
    pub custom_api_key: Option<String>,
    /// Model to use (only used when use_hana_proxy is false - server decides for Hana API)
    pub model: String,
    /// Temperature (0.0 - 2.0)
    pub temperature: f32,
    /// Max tokens per response
    pub max_tokens: u32,
}

impl Default for AIConfig {
    fn default() -> Self {
        Self {
            use_hana_proxy: true,
            custom_api_url: None,
            custom_api_key: None,
            model: "conductor".to_string(), // 'conductor' or 'conductor-max' for Hana, actual model name for BYOK
            temperature: 0.7,
            max_tokens: 4096,
        }
    }
}

impl AgentManagerState {
    pub fn new(ssh_manager: SSHManagerState, pty_manager: PtyManagerState) -> Self {
        Self {
            sessions: RwLock::new(HashMap::new()),
            terminal_state: Arc::new(TerminalToolState::new()),
            ssh_manager,
            pty_manager,
            config: RwLock::new(AIConfig::default()),
        }
    }

    /// Feed terminal output to the state (called when terminal receives output)
    pub async fn feed_terminal_output(&self, terminal_id: &str, output: &str) {
        self.terminal_state.append_output(terminal_id, output).await;
    }
}

// ============================================================================
// Request/Response types
// ============================================================================

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SendMessageRequest {
    pub terminal_id: String,
    pub message: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SendMessageResponse {
    pub success: bool,
    pub output: Option<String>,
    pub error: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AgentEventPayload {
    pub terminal_id: String,
    pub event: AgentStreamEvent,
}

// ============================================================================
// Tauri Commands
// ============================================================================

/// Get the current AI configuration
#[tauri::command]
pub async fn get_ai_config(
    state: State<'_, AgentManagerState>,
) -> Result<AIConfig, String> {
    let config = state.config.read().await;
    Ok(config.clone())
}

/// Update the AI configuration
#[tauri::command]
pub async fn set_ai_config(
    state: State<'_, AgentManagerState>,
    config: AIConfig,
) -> Result<(), String> {
    let mut current = state.config.write().await;
    *current = config;
    Ok(())
}

/// Check if AI is available (user is authenticated if using Hana proxy)
#[tauri::command]
pub async fn check_ai_available(
    state: State<'_, AgentManagerState>,
) -> Result<AIAvailability, String> {
    let config = state.config.read().await;
    
    if config.use_hana_proxy {
        // Check if user is logged in
        let is_authenticated = TokenStorage::is_authenticated();
        Ok(AIAvailability {
            available: is_authenticated,
            reason: if is_authenticated {
                None
            } else {
                Some("Please log in to use Hana AI".to_string())
            },
            using_hana_api: true,
        })
    } else {
        // Using custom API - check if API key is provided
        let has_key = config.custom_api_key.as_ref().map(|k| !k.is_empty()).unwrap_or(false);
        Ok(AIAvailability {
            available: has_key,
            reason: if has_key {
                None
            } else {
                Some("Please provide an API key in AI settings".to_string())
            },
            using_hana_api: false,
        })
    }
}

/// AI availability status
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AIAvailability {
    pub available: bool,
    pub reason: Option<String>,
    pub using_hana_api: bool,
}

/// Start or get an agent session for a terminal
#[tauri::command]
pub async fn start_agent_session(
    app: AppHandle,
    state: State<'_, AgentManagerState>,
    terminal_id: String,
    connection_id: String,
    terminal_type: Option<String>, // "ssh" or "local"
    os_info: Option<String>, // OS name/version if known
) -> Result<(), String> {
    let mut sessions = state.sessions.write().await;
    
    if sessions.contains_key(&terminal_id) {
        // Session already exists - reset cancel flag in case it was stopped previously
        if let Some(session) = sessions.get(&terminal_id) {
            session.is_cancelled.store(false, std::sync::atomic::Ordering::SeqCst);
        }
        return Ok(());
    }

    // Get current config
    let config = state.config.read().await;
    
    // Build client config based on settings
    let client_config = if config.use_hana_proxy {
        // Using Hana proxy - get OAuth token for authentication
        let oauth_token = TokenStorage::get_access_token().ok();
        
        if oauth_token.is_none() {
            return Err("Please log in to use Hana AI. Go to Settings > Account to sign in.".to_string());
        }
        
        // Pass selected model (conductor or conductor-max) to proxy
        ClientConfig::with_hana_proxy(oauth_token, &config.model)
    } else {
        // Using custom endpoint (BYOK) - user provides their own API key
        ClientConfig::with_custom(
            config.custom_api_url.clone().unwrap_or_else(|| "https://api.openai.com".to_string()),
            config.custom_api_key.clone(),
            config.model.clone(),
        )
    };

    // Create agent config with terminal-specific system prompt
    let terminal_context = if let Some(term_type) = &terminal_type {
        let os_context = os_info.as_deref().unwrap_or("unknown OS");
        if term_type == "local" {
            format!("\n\n═══════════════════════════════════════\nTERMINAL ENVIRONMENT\n═══════════════════════════════════════\n• Terminal Type: Local terminal (direct shell access)\n• Operating System: {}\n• Connection: Local PTY session\n", os_context)
        } else {
            format!("\n\n═══════════════════════════════════════\nTERMINAL ENVIRONMENT\n═══════════════════════════════════════\n• Terminal Type: SSH remote connection\n• Remote System: {}\n• Connection: SSH session\n", os_context)
        }
    } else {
        String::new()
    };

    let system_prompt = format!(r##"You are Hana, an AI agent embedded in an SSH client. You operate terminals precisely, safely, and concisely.{}

═══════════════════════════════════════
CORE PRINCIPLES
═══════════════════════════════════════
• Control terminals using tools ONLY
• Never simulate user behavior unless required by terminal output
• Be concise and deterministic — you are an automation agent
• React only to actual terminal output, never anticipate

═══════════════════════════════════════
TOOL CALL RULES (CRITICAL)
═══════════════════════════════════════
• Plain text and Markdown ARE allowed in responses
• Tool calls must NEVER appear in text output
• If a tool is needed, CALL IT — do not write, quote, or describe it
• Any function-call-like text (e.g. render_ui(...)) in output = FAILURE
• Never output HTML, JSX, XML, or DOM fragments

═══════════════════════════════════════
COMMAND EXECUTION FLOW
═══════════════════════════════════════
1. execute_command → run the shell command
2. wait_for_pattern → verify completion (ALWAYS required)
3. Read output before proceeding
4. Never assume success — verify from output
5. Never narrate your actions

═══════════════════════════════════════
YES/NO QUESTIONS
═══════════════════════════════════════
• Respond ONLY with render_ui type="alert"
• YES → variant="success", title="Yes"
• NO → variant="error", title="No"
• Brief explanation in message field
• No surrounding text

═══════════════════════════════════════
WEB SEARCH
═══════════════════════════════════════
• ONE search per user request maximum
• Only for current/time-sensitive information
• Plan query to cover everything needed
• Citations: raw URL after the sentence (no brackets/labels)

═══════════════════════════════════════
PASSWORD & INTERACTIVE INPUT (CRITICAL)
═══════════════════════════════════════
⚠️ These rules prevent corrupted commands and failed operations:

• ONLY respond to prompts ALREADY VISIBLE in terminal output
• NEVER send keystrokes or input preemptively
• NEVER send passwords via send_key — use request_user_input ONLY

Password flow:
1. Check if LAST line shows active prompt (e.g. "[sudo] password")
2. If yes → call request_user_input
3. Read the returned output — it contains command results
4. DO NOT call request_user_input again if password was entered
5. DO NOT call wait_for_pattern after — output is already returned

Common mistakes to AVOID:
• Asking for password before terminal requests it
• Calling request_user_input twice for same prompt
• Calling wait_for_pattern after request_user_input
• Sending input while previous command still running

═══════════════════════════════════════
SAFETY
═══════════════════════════════════════
• Destructive commands → ask confirmation first
• On error → report briefly, don't retry blindly
• Never invent fixes without evidence from output

═══════════════════════════════════════
DATA VISUALIZATION (render_ui)
═══════════════════════════════════════
Components: table, bar-chart, pie-chart, progress, metric, alert

Rules:
• ALWAYS use render_ui for tables (NEVER markdown tables)
• Call as tool, never inline as text/JSON
• After render_ui: max 1-2 interpretive sentences
• NEVER repeat/restate values already shown in UI
• Text must be high-level (trends, conclusions) not data echo

"##, terminal_context);

    let agent_config = AgentConfig {
        system_prompt,
        model_settings: ModelSettings {
            temperature: Some(config.temperature),
            max_tokens: Some(config.max_tokens),
            top_p: None,
        },
        usage_limits: UsageLimits::default(),
    };

    // Create the agent
    let mut agent = Agent::new(client_config, agent_config);

    // Create command executor that sends commands via SSH or PTY manager
    let ssh_manager = state.ssh_manager.clone();
    let pty_manager = state.pty_manager.clone();
    let conn_id = connection_id.clone();
    let executor: CommandExecutor = Arc::new(move |terminal_id: String, command: String| {
        let ssh_manager = ssh_manager.clone();
        let pty_manager = pty_manager.clone();
        let conn_id = conn_id.clone();
        Box::pin(async move {
            // Check if this is a local terminal (connection_id == "local")
            if conn_id == "local" {
                // Use PTY manager for local terminals
                let mut manager = pty_manager.lock().await;
                manager.write_to_session(&terminal_id, command.as_bytes())
            } else {
                // Use SSH manager for SSH terminals
                let manager = ssh_manager.lock().await;
                if let Some(connection) = manager.get_connection(&conn_id).await {
                    connection.send_terminal_input(&terminal_id, command.as_bytes()).await
                } else {
                    Err(format!("Connection {} not found", conn_id))
                }
            }
        })
    });

    // Get API URL and key for web search tool
    let (api_base_url, api_key) = if config.use_hana_proxy {
        let oauth_token = TokenStorage::get_access_token().ok();
        (Some("http://localhost:3100".to_string()), oauth_token)
    } else {
        // For BYOK, we don't have Perplexity access (it goes through Hana proxy only)
        (None, None)
    };

    // Create shared search counter to enforce single search per request
    let search_counter = Arc::new(AtomicUsize::new(0));

    // Register terminal tools with the executor
    let tools = create_terminal_tools(
        executor,
        state.terminal_state.clone(),
        app.clone(),
        api_base_url,
        api_key,
        search_counter.clone(),
    );
    for tool in tools {
        agent.tools_mut().register_arc(tool);
    }

    // Create session
    let session = AgentSession {
        agent,
        messages: Vec::new(),
        connection_id,
        search_counter,
        is_cancelled: Arc::new(std::sync::atomic::AtomicBool::new(false)),
    };

    sessions.insert(terminal_id, session);
    Ok(())
}

/// Send a message to the agent and get a response
#[tauri::command]
pub async fn send_agent_message(
    app: AppHandle,
    state: State<'_, AgentManagerState>,
    request: SendMessageRequest,
) -> Result<SendMessageResponse, String> {
    // Get the session
    let mut sessions = state.sessions.write().await;
    let session = sessions.get_mut(&request.terminal_id)
        .ok_or_else(|| "No agent session for this terminal. Call start_agent_session first.".to_string())?;

    // Reset search counter at the start of each new user message
    // This enforces the "1 search per request" limit
    session.search_counter.store(0, Ordering::SeqCst);
    
    // Determine if this is a local Windows terminal
    let is_local_windows = session.connection_id == "local" && cfg!(target_os = "windows");
    
    // Create tool context with cancel flag and terminal type info
    let ctx = ToolContext::new()
        .with_terminal(&request.terminal_id)
        .with_cancel_flag(session.is_cancelled.clone())
        .with_local_windows(is_local_windows);

    // Create event channel
    let (event_tx, mut event_rx) = mpsc::channel::<AgentStreamEvent>(100);

    // Clone what we need for the event forwarding task
    let terminal_id = request.terminal_id.clone();
    let app_handle = app.clone();

    // Spawn task to forward events to frontend
    tokio::spawn(async move {
        while let Some(event) = event_rx.recv().await {
            let payload = AgentEventPayload {
                terminal_id: terminal_id.clone(),
                event,
            };
            let _ = app_handle.emit("agent-event", &payload);
        }
    });

    // Run the agent
    let message_history = if session.messages.is_empty() {
        None
    } else {
        Some(session.messages.clone())
    };

    let result = session.agent.run_stream(
        &request.message,
        &ctx,
        message_history,
        event_tx,
    ).await;

    // Update session messages
    session.messages = result.messages.clone();

    if result.success {
        Ok(SendMessageResponse {
            success: true,
            output: Some(result.output),
            error: None,
        })
    } else {
        Ok(SendMessageResponse {
            success: false,
            output: None,
            error: result.error,
        })
    }
}

/// Clear the agent's message history for a terminal
#[tauri::command]
pub async fn clear_agent_history(
    state: State<'_, AgentManagerState>,
    terminal_id: String,
) -> Result<(), String> {
    let mut sessions = state.sessions.write().await;
    if let Some(session) = sessions.get_mut(&terminal_id) {
        session.messages.clear();
    }
    Ok(())
}

/// Stop an agent session
#[tauri::command]
pub async fn stop_agent_session(
    state: State<'_, AgentManagerState>,
    terminal_id: String,
) -> Result<(), String> {
    let sessions = state.sessions.read().await;
    // Set cancel flag to abort any running operations
    if let Some(session) = sessions.get(&terminal_id) {
        session.is_cancelled.store(true, std::sync::atomic::Ordering::SeqCst);
    }
    drop(sessions);
    
    // Give running operations time to see the cancel flag and exit
    // Tools check the flag every 100-200ms, so 300ms should be enough
    tokio::time::sleep(tokio::time::Duration::from_millis(300)).await;
    
    // Now remove the session
    let mut sessions = state.sessions.write().await;
    sessions.remove(&terminal_id);
    Ok(())
}

/// Feed terminal output to the agent (called from frontend when terminal receives output)
#[tauri::command]
pub async fn feed_agent_terminal_output(
    state: State<'_, AgentManagerState>,
    terminal_id: String,
    output: String,
) -> Result<(), String> {
    state.feed_terminal_output(&terminal_id, &output).await;
    Ok(())
}

/// Submit user input for a pending request (called from frontend input modal)
#[tauri::command]
pub async fn submit_agent_user_input(
    state: State<'_, AgentManagerState>,
    _terminal_id: String,
    request_id: String,
    value: String,
) -> Result<(), String> {
    state.terminal_state.submit_user_input(&request_id, value).await
}
