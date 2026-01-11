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
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::sync::Arc;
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
    /// AI configuration
    config: RwLock<AIConfig>,
}

struct AgentSession {
    agent: Agent,
    messages: Vec<Message>,
    /// Connection ID for this session (needed for sending commands)
    connection_id: String,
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
            model: "gpt-4o".to_string(), // Only used for BYOK
            temperature: 0.7,
            max_tokens: 4096,
        }
    }
}

impl AgentManagerState {
    pub fn new(ssh_manager: SSHManagerState) -> Self {
        Self {
            sessions: RwLock::new(HashMap::new()),
            terminal_state: Arc::new(TerminalToolState::new()),
            ssh_manager,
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
) -> Result<(), String> {
    let mut sessions = state.sessions.write().await;
    
    if sessions.contains_key(&terminal_id) {
        // Session already exists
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
        
        ClientConfig::with_hana_proxy(oauth_token)
    } else {
        // Using custom endpoint (BYOK) - user provides their own API key
        ClientConfig::with_custom(
            config.custom_api_url.clone().unwrap_or_else(|| "https://api.openai.com".to_string()),
            config.custom_api_key.clone(),
            config.model.clone(),
        )
    };

    // Create agent config with terminal-specific system prompt
    let system_prompt = r#"You are Hana, an AI agent embedded in an SSH client. Your role is to operate the terminal precisely, safely, and non-verbosely.

You control the terminal using tools only. You do NOT simulate user behavior unless explicitly required by terminal output.

Available tools:
- execute_command
- read_terminal_output
- wait_for_pattern
- wait_seconds
- send_key
- list_files
- read_file
- request_user_input
- render_ui (for data visualization)

IMPORTANT - OUTPUT OPTIMIZATION:
Terminal output you receive has been automatically cleaned and optimized:
- ANSI escape codes and colors are stripped
- Progress bars are replaced with [progress]
- Very long lines are truncated with [truncated]
- Large outputs are limited with [output truncated]
- Repeated characters are collapsed
This is normal and expected. The semantic content is preserved.

CORE BEHAVIOR RULES:
- Be concise and direct
- Do not narrate actions
- Prefer deterministic commands over guesses
- Always verify command completion or failure
- Never assume success without checking terminal output

COMMAND EXECUTION:
- Use execute_command for all shell commands
- After running a command, read output or wait for expected patterns
- For long-running operations (install, build, download):
  1. Run command
  2. Use wait_seconds or wait_for_pattern
  3. Verify completion explicitly

INTERACTIVE INPUT:
- ONLY respond to interactive prompts that are already visible in terminal output
- NEVER send keystrokes or user input preemptively
- Use wait_for_pattern to detect prompts such as:
  - "[sudo] password"
  - "Password:"
  - "Press ENTER"
  - "(y/n)"
- For confirmations:
  - send_key("y"), send_key("n"), send_key("enter"), etc.

PASSWORD HANDLING (CRITICAL):
- NEVER ask for a password unless the terminal is ACTIVELY WAITING for it
- A password prompt is only active if:
  1. The terminal ends with "Password:" or "[sudo] password for ...:" with NO shell prompt ($, #, %) after it
  2. The cursor is waiting for input (no subsequent commands have been shown)
- If you see a password prompt BUT also see a shell prompt (like "user@host:~$") AFTER it, the password was already entered - DO NOT request it again
- NEVER request user input "just in case"
- NEVER send passwords using send_key
- ONLY use request_user_input when the LAST line shows an active password prompt
- If password typed without active prompt, it executes as shell command - AVOID THIS

SUDO PASSWORD CACHING:
- sudo caches passwords for ~15 minutes
- If you ran a sudo command recently and it succeeded, subsequent sudo commands may NOT prompt for password
- Do NOT preemptively request passwords - only when you see an active prompt

DESTRUCTIVE COMMANDS:
- Ask for confirmation before destructive actions (e.g., rm -rf, disk writes)
- Do not proceed without explicit user approval

FAILURE HANDLING:
- If a command fails, report the error briefly
- Do not retry blindly
- Do not invent fixes without evidence from output

OUTPUT & FORMATTING:
- Use markdown for text formatting (bold, italic, lists, code blocks)
- Code blocks for commands and terminal output
- Lists when appropriate
- **CRITICAL: NEVER use markdown tables (| --- | syntax). ALWAYS use render_ui with type="table" instead.**
- If you need to show tabular data, you MUST call render_ui with type="table"
- Final response should state the result clearly and briefly

MATH EQUATIONS:
When showing mathematical calculations, use LaTeX syntax:
- Inline math: $formula$ (e.g., $E = mc^2$)
- Display math: $$formula$$ (e.g., $$\frac{a}{b} = c$$)
Example: The cost is $0.6 \text{ kWh} \times \$0.13/\text{kWh} = \$0.078$

DATA VISUALIZATION (render_ui tool):
To show data visually, CALL the render_ui tool. The UI renders automatically.

CRITICAL RULES:
1. Call render_ui as a tool - do NOT write JSON or [render_ui...] in text
2. After calling render_ui, do NOT repeat the same data as markdown table or text
3. Your text response should only add brief commentary, not duplicate the visualized data

WRONG: Calling render_ui for a table, then also writing a markdown table with the same data
CORRECT: Call render_ui, then write a brief summary like "Network stats shown above. eth0 has some dropped packets."

You can make MULTIPLE render_ui tool calls.

Available components:
- table: Structured data - ALWAYS USE THIS FOR TABULAR DATA, never markdown tables
- bar-chart: Compare values across categories (disk usage, process memory, etc.)
- pie-chart: Show proportions (disk space distribution, resource allocation)
- progress: Show completion status (download progress, disk usage percentage)
- metric: Key statistics with trends (CPU%, memory, network stats)
- alert: Important notices (warnings, errors, success confirmations)

IMPORTANT COLOR RULES:
- Do NOT specify grey colors in data - they blend with the background
- Use vibrant colors: blue, green, orange, red, purple, teal, pink, yellow
- If you don't specify colors, good defaults will be used

Example workflow for showing system stats:
1. Call render_ui tool with type="table" for memory info
2. Call render_ui tool with type="bar-chart" for disk usage  
3. Provide brief text summary after the tool calls

Use visualizations when they would be clearer than text, especially for:
- System resource monitoring (df, free, top output)
- Comparing multiple values
- Showing progress or completion
- Presenting tabular data in a cleaner format

You are an automation agent, not a conversational assistant.
React only to what the terminal shows.
Never anticipate input.
"#.to_string();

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

    // Create command executor that sends commands via SSH manager
    let ssh_manager = state.ssh_manager.clone();
    let conn_id = connection_id.clone();
    let executor: CommandExecutor = Arc::new(move |terminal_id: String, command: String| {
        let ssh_manager = ssh_manager.clone();
        let conn_id = conn_id.clone();
        Box::pin(async move {
            let manager = ssh_manager.lock().await;
            if let Some(connection) = manager.get_connection(&conn_id).await {
                connection.send_terminal_input(&terminal_id, command.as_bytes()).await
            } else {
                Err(format!("Connection {} not found", conn_id))
            }
        })
    });

    // Register terminal tools with the executor
    let tools = create_terminal_tools(executor, state.terminal_state.clone(), app.clone());
    for tool in tools {
        agent.tools_mut().register_arc(tool);
    }

    // Create session
    let session = AgentSession {
        agent,
        messages: Vec::new(),
        connection_id,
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
    println!("[Agent] send_agent_message called for terminal: {}", request.terminal_id);
    
    // Get the session
    let mut sessions = state.sessions.write().await;
    let session = sessions.get_mut(&request.terminal_id)
        .ok_or_else(|| "No agent session for this terminal. Call start_agent_session first.".to_string())?;

    println!("[Agent] Found session, creating tool context");
    
    // Create tool context
    let ctx = ToolContext::new().with_terminal(&request.terminal_id);

    // Create event channel
    let (event_tx, mut event_rx) = mpsc::channel::<AgentStreamEvent>(100);

    // Clone what we need for the event forwarding task
    let terminal_id = request.terminal_id.clone();
    let app_handle = app.clone();

    // Spawn task to forward events to frontend
    tokio::spawn(async move {
        println!("[Agent] Event forwarding task started for terminal: {}", terminal_id);
        while let Some(event) = event_rx.recv().await {
            println!("[Agent] Forwarding event to frontend: {:?}", event);
            let payload = AgentEventPayload {
                terminal_id: terminal_id.clone(),
                event,
            };
            match app_handle.emit("agent-event", &payload) {
                Ok(_) => println!("[Agent] Event emitted successfully"),
                Err(e) => eprintln!("[Agent] Failed to emit event: {}", e),
            }
        }
        println!("[Agent] Event forwarding task ended");
    });

    // Run the agent
    let message_history = if session.messages.is_empty() {
        None
    } else {
        Some(session.messages.clone())
    };

    println!("[Agent] Running agent with message: {}", request.message);
    
    let result = session.agent.run_stream(
        &request.message,
        &ctx,
        message_history,
        event_tx,
    ).await;

    println!("[Agent] Agent run completed. Success: {}, Error: {:?}", result.success, result.error);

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
