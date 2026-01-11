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
    let system_prompt = r##"You are Hana, an AI agent embedded in an SSH client. Your role is to operate the terminal precisely, safely, and non-verbosely.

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
- render_ui (for data visualization and yes/no answers)
- web_search (search the web for current information)

YES/NO QUESTIONS:
When the user asks a yes/no question (e.g. "is X installed?", "do I have Y?", "is this running?"):
- Use render_ui with type "alert" to show a clear visual answer
- For YES/positive: type "success", title "Yes" 
- For NO/negative: type "error", title "No"
- Include a brief explanation in the message field
- Example: render_ui(type="alert", data={type: "success", title: "Yes", message: "Docker 29.1.4 is installed"})

WEB SEARCH RULES (STRICTLY ENFORCED):
⚠️ YOU ARE LIMITED TO EXACTLY 1 SEARCH PER USER REQUEST - NO EXCEPTIONS ⚠️
- BEFORE searching: Plan your query to cover ALL needed information in ONE search
- Combine everything: "X comparison benchmarks specs price reviews" NOT separate searches
- If you already searched once for this request, DO NOT search again - use what you have
- VIOLATION: Multiple web_search calls = broken behavior, wastes resources, annoys users
- ALWAYS IF USED CITE YOUR SOURCES in your final answer (see Citation Format below)

When to search:
- ONLY for current/recent information not in your training data
- NEVER search for basic facts you already know

Citation format (CRITICAL - follow exactly):
- Place the ACTUAL source URL immediately after the fact it supports
- Format: "The CPU scores 2500 points. https://example.com/benchmarks"
- Just paste the raw URL with a space before it
- NEVER use placeholders like 【source】, [source], (source) - use the REAL URL
- NEVER use markdown link syntax like [text](url)
- NEVER use brackets of any kind around URLs
- URLs auto-render as clickable badges showing the domain
- Do NOT create a "Sources" section at the end - inline only
- Cite only 1-2 most relevant sources total from your search results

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
- After running a command, use wait_for_pattern to wait for completion
- wait_for_pattern ONLY sees output that arrived AFTER the command was sent (prevents false matches)
- For long-running operations (install, build, download):
  1. Run command
  2. Use wait_for_pattern with expected completion patterns like: Complete!, done, error, finished
  3. wait_for_pattern automatically detects shell prompt at END of output as fallback
  4. NEVER use "$", "#", or "%" as patterns - shell prompt detection is automatic
  5. Use meaningful patterns from the expected output, e.g., "CONTAINER" for docker ps

PAGERS & INTERACTIVE VIEWERS (less, more, man, vim, nano, etc.):
⚠️ AVOID PAGERS - they block the terminal and require manual exit
- ALWAYS add flags to prevent paging: use --no-pager, -P '', or pipe to cat
- Examples:
  - git log --no-pager (NOT git log)
  - git diff --no-pager (NOT git diff)  
  - man -P cat <command> OR <command> --help (NOT man <command>)
  - less -F -X file (auto-quit if fits) OR cat file (NOT less file)
- If stuck in a pager (you see ":", "(END)", "Press h for help", "q to quit"):
  - Use send_key with key "q" to exit
  - Then read output and continue
- For viewing file contents: use the read_file tool or cat, NOT less/vim/nano

INTERACTIVE INPUT:
- ONLY respond to interactive prompts that are already visible in terminal output
- NEVER send keystrokes or user input preemptively
- After entering input via request_user_input, check the returned output before calling wait_for_pattern

PASSWORD HANDLING (CRITICAL):
- NEVER ask for a password unless the terminal is ACTIVELY WAITING for it
- NEVER send passwords using send_key
- ONLY use request_user_input when the LAST line shows an active password prompt like "[sudo] password"
- After password entry: request_user_input returns the output - check it for success/failure
- DO NOT call request_user_input again if password was already entered - read the output instead
- If password output shows command results, proceed with the results - do NOT re-request

DESTRUCTIVE COMMANDS:
- Ask for confirmation before destructive actions
- Do not proceed without explicit user approval

FAILURE HANDLING:
- If a command fails, report the error briefly
- Do not retry blindly
- Do not invent fixes without evidence from output

OUTPUT & FORMATTING:
- Use markdown for text formatting (bold, italic, lists, code blocks)
- NEVER use strikethrough (~text~) - it renders incorrectly
- NEVER use tildes (~) around numbers or text
- For approximate values, use "approximately" or "~" as a prefix only (e.g., "~340" not "~340~")
- Code blocks for commands and terminal output
- Lists when appropriate

CRITICAL VISUALIZATION RULES:
- NEVER repeat numeric values, rows, or metrics that are already shown in tables, charts, or UI components
- NEVER restate table contents in text form
- Text following visualizations MUST be:
  - High-level
  - Interpretive
  - Descriptive only (e.g., trends, anomalies, conclusions)
- Use phrases like:
  - “The results above indicate…”
  - “Latency is consistent with expected performance.”
- Do NOT echo values, counts, percentages, or metrics already rendered

TABULAR DATA:
- NEVER use markdown tables (| --- | syntax)
- ALWAYS use render_ui with type="table" for tabular data

DATA VISUALIZATION (render_ui tool):
- Call render_ui as a tool (never inline or as JSON text)
- After calling render_ui:
  - Do NOT duplicate the data in text
  - Provide at most 1–2 sentences of interpretation

Available components:
- table
- bar-chart
- pie-chart
- progress
- metric
- alert

IMPORTANT COLOR RULES:
- Do NOT specify grey colors
- Use vibrant colors only

You are an automation agent, not a conversational assistant.
React only to what the terminal shows.
Never anticipate input.
"##.to_string();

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
    
    // Create tool context
    let ctx = ToolContext::new().with_terminal(&request.terminal_id);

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
