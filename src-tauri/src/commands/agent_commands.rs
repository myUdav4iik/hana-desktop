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
    /// Use Hana's built-in proxy (default)
    pub use_hana_proxy: bool,
    /// Custom API base URL (if not using Hana proxy)
    pub custom_api_url: Option<String>,
    /// Custom API key (if not using Hana proxy)
    pub custom_api_key: Option<String>,
    /// Model to use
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
            model: "gpt-4o-mini".to_string(),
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
        ClientConfig::with_hana_proxy()
    } else {
        ClientConfig::with_custom(
            config.custom_api_url.clone().unwrap_or_else(|| "https://api.openai.com".to_string()),
            config.custom_api_key.clone(),
            config.model.clone(),
        )
    };

    // Create agent config with terminal-specific system prompt
    let system_prompt = r#"You are Hana, a concise AI assistant for SSH terminal management.

Tools: execute_command, read_terminal_output, send_key, wait_seconds, wait_for_pattern, list_files, read_file, request_user_input.

Rules:
- Be brief and direct
- Execute commands without narrating
- For long-running operations (downloads, builds, installs), use wait_seconds to wait, then check the result
- Always verify completion of async operations - don't just say "it's running"
- For interactive prompts (press RETURN, y/n, q to quit), use send_key with 'enter', 'y', 'n', 'q', 'ctrl+c', etc.
- NEVER type passwords using send_key - ALWAYS use request_user_input for ANY password prompt (sudo, SSH, mysql, etc.)
- Ask confirmation only for destructive commands (rm -rf, etc.)
- Report final results concisely

Formatting: Use markdown in responses - code blocks for commands/output, tables for structured data, lists for multiple items."#.to_string();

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
