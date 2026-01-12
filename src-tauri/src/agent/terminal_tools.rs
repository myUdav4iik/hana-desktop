//! Terminal-specific tools for the AI agent
//! 
//! These tools allow the agent to:
//! - Execute commands in the terminal
//! - Read terminal output
//! - Get information about the terminal state

use super::tools::{Tool, ToolContext, ToolError, ToolResult};
use super::types::{ToolDefinition, ToolParameters, ParameterSchema};
use super::output_optimizer;
use async_trait::async_trait;
use serde_json::Value;
use std::sync::Arc;
use tokio::sync::RwLock;
use std::collections::HashMap;
use std::time::Duration;
use tokio::sync::oneshot;
use tauri::{AppHandle, Emitter};

/// Pending user input request
pub struct PendingInputRequest {
    pub response_tx: oneshot::Sender<String>,
}

/// Shared state for terminal tools to access terminal output
pub struct TerminalToolState {
    /// Buffer of recent output per terminal
    output_buffers: RwLock<HashMap<String, Vec<String>>>,
    /// Maximum lines to keep in buffer per terminal
    max_buffer_lines: usize,
    /// Pending user input requests by request ID
    pending_input_requests: RwLock<HashMap<String, PendingInputRequest>>,
    /// Tracks the buffer position when a command was started (for each terminal)
    /// This allows wait_for_pattern to only look at NEW output
    command_start_positions: RwLock<HashMap<String, usize>>,
}

impl Default for TerminalToolState {
    fn default() -> Self {
        Self {
            output_buffers: RwLock::new(HashMap::new()),
            max_buffer_lines: 1000,
            pending_input_requests: RwLock::new(HashMap::new()),
            command_start_positions: RwLock::new(HashMap::new()),
        }
    }
}

impl TerminalToolState {
    pub fn new() -> Self {
        Self::default()
    }

    /// Append output to a terminal's buffer
    pub async fn append_output(&self, terminal_id: &str, output: &str) {
        let mut buffers = self.output_buffers.write().await;
        let buffer = buffers.entry(terminal_id.to_string()).or_insert_with(Vec::new);
        
        for line in output.lines() {
            buffer.push(line.to_string());
        }
        
        // Trim buffer if too large
        if buffer.len() > self.max_buffer_lines {
            let excess = buffer.len() - self.max_buffer_lines;
            buffer.drain(0..excess);
        }
    }

    /// Get recent output from a terminal
    pub async fn get_recent_output(&self, terminal_id: &str, lines: usize) -> Vec<String> {
        let buffers = self.output_buffers.read().await;
        if let Some(buffer) = buffers.get(terminal_id) {
            let start = buffer.len().saturating_sub(lines);
            buffer[start..].to_vec()
        } else {
            Vec::new()
        }
    }

    /// Get recent output from a terminal, optimized for AI consumption
    /// This strips ANSI codes, removes progress bars, and truncates long output
    pub async fn get_optimized_output(&self, terminal_id: &str, lines: usize) -> String {
        let raw_lines = self.get_recent_output(terminal_id, lines).await;
        if raw_lines.is_empty() {
            return String::new();
        }
        output_optimizer::optimize_output(&raw_lines.join("\n"))
    }

    /// Clear a terminal's buffer
    pub async fn clear_buffer(&self, terminal_id: &str) {
        let mut buffers = self.output_buffers.write().await;
        if let Some(buffer) = buffers.get_mut(terminal_id) {
            buffer.clear();
        }
    }

    /// Register a pending user input request
    pub async fn register_input_request(&self, request_id: String) -> oneshot::Receiver<String> {
        let (tx, rx) = oneshot::channel();
        let mut requests = self.pending_input_requests.write().await;
        requests.insert(request_id, PendingInputRequest { response_tx: tx });
        rx
    }

    /// Submit user input for a pending request
    pub async fn submit_user_input(&self, request_id: &str, value: String) -> Result<(), String> {
        let mut requests = self.pending_input_requests.write().await;
        if let Some(request) = requests.remove(request_id) {
            request.response_tx.send(value)
                .map_err(|_| "Failed to send user input - request may have timed out".to_string())
        } else {
            Err(format!("No pending input request with ID: {}", request_id))
        }
    }

    /// Cancel a pending input request
    pub async fn cancel_input_request(&self, request_id: &str) {
        let mut requests = self.pending_input_requests.write().await;
        requests.remove(request_id);
    }
    
    /// Mark the current buffer position as the start of a new command
    /// Call this BEFORE sending a command to the terminal
    pub async fn mark_command_start(&self, terminal_id: &str) {
        let buffers = self.output_buffers.read().await;
        let position = buffers.get(terminal_id).map(|b| b.len()).unwrap_or(0);
        drop(buffers);
        
        let mut positions = self.command_start_positions.write().await;
        positions.insert(terminal_id.to_string(), position);
    }
    
    /// Get output that arrived AFTER the last command was started
    /// This prevents matching patterns from old/previous output
    pub async fn get_output_since_command_start(&self, terminal_id: &str) -> Vec<String> {
        let positions = self.command_start_positions.read().await;
        let start_pos = positions.get(terminal_id).copied().unwrap_or(0);
        drop(positions);
        
        let buffers = self.output_buffers.read().await;
        if let Some(buffer) = buffers.get(terminal_id) {
            if start_pos < buffer.len() {
                buffer[start_pos..].to_vec()
            } else {
                Vec::new()
            }
        } else {
            Vec::new()
        }
    }
    
    /// Get output since command start, optimized for AI
    pub async fn get_optimized_output_since_command_start(&self, terminal_id: &str) -> String {
        let raw_lines = self.get_output_since_command_start(terminal_id).await;
        if raw_lines.is_empty() {
            return String::new();
        }
        output_optimizer::optimize_output(&raw_lines.join("\n"))
    }
}

// ============================================================================
// Execute Command Tool
// ============================================================================

/// Callback type for executing commands
pub type CommandExecutor = Arc<dyn Fn(String, String) -> std::pin::Pin<Box<dyn std::future::Future<Output = Result<(), String>> + Send>> + Send + Sync>;

/// Tool for executing commands in the terminal
pub struct ExecuteCommandTool {
    /// Executor callback that sends commands to the terminal
    executor: CommandExecutor,
    /// State for reading output
    state: Arc<TerminalToolState>,
}

/// Internal command type for communication (kept for compatibility but not used)
#[allow(dead_code)]
pub enum TerminalCommand {
    Execute { terminal_id: String, command: String },
}

impl ExecuteCommandTool {
    pub fn new(executor: CommandExecutor, state: Arc<TerminalToolState>) -> Self {
        Self { executor, state }
    }
}

#[async_trait]
impl Tool for ExecuteCommandTool {
    fn definition(&self) -> ToolDefinition {
        ToolDefinition {
            name: "execute_command".to_string(),
            description: "Execute a shell command in the terminal. The command is sent and initial output is returned after a short wait. For commands that take time (installs, searches, builds), ALWAYS use wait_for_pattern afterward to ensure completion before executing the next command.".to_string(),
            parameters: ToolParameters::new()
                .with_property(
                    "command",
                    ParameterSchema::string_with_desc("The shell command to execute"),
                    true,
                ),
        }
    }

    async fn execute(&self, args: Value, ctx: &ToolContext) -> ToolResult {
        // Check for cancellation before executing
        if let Some(cancel_flag) = &ctx.cancel_flag {
            if cancel_flag.load(std::sync::atomic::Ordering::SeqCst) {
                return Err(ToolError::ExecutionFailed("Cancelled by user".to_string()));
            }
        }
        
        let terminal_id = ctx.terminal_id.as_ref()
            .ok_or_else(|| ToolError::ExecutionFailed("No terminal ID in context".to_string()))?;
        
        let command = args.get("command")
            .and_then(|v| v.as_str())
            .ok_or_else(|| ToolError::InvalidArguments("Missing 'command' argument".to_string()))?;

        // Mark the current buffer position BEFORE sending the command
        // This allows wait_for_pattern to only look at NEW output
        self.state.mark_command_start(terminal_id).await;

        // Execute the command via the callback
        let executor = self.executor.clone();
        let terminal_id_owned = terminal_id.clone();
        // Add appropriate line ending based on terminal type (\r for Windows, \n for Unix/SSH)
        let command_with_newline = format!("{}{}", command, ctx.line_ending());
        
        executor(terminal_id_owned, command_with_newline).await
            .map_err(|e| ToolError::ExecutionFailed(format!("Failed to execute command: {}", e)))?;

        // Check for cancellation after command was sent, before waiting
        if let Some(cancel_flag) = &ctx.cancel_flag {
            if cancel_flag.load(std::sync::atomic::Ordering::SeqCst) {
                return Err(ToolError::ExecutionFailed("Cancelled by user".to_string()));
            }
        }

        // Wait for initial output (2 seconds to allow slow devices to respond)
        // Use smaller intervals to allow cancellation check
        for _ in 0..20 {
            tokio::time::sleep(Duration::from_millis(100)).await;
            // Check for cancellation during wait
            if let Some(cancel_flag) = &ctx.cancel_flag {
                if cancel_flag.load(std::sync::atomic::Ordering::SeqCst) {
                    return Err(ToolError::ExecutionFailed("Cancelled by user".to_string()));
                }
            }
        }

        // Read optimized output that's arrived SINCE we started the command
        let output = self.state.get_optimized_output_since_command_start(terminal_id).await;
        
        if output.is_empty() {
            Ok(format!("Command '{}' sent. No output yet - use wait_for_pattern to wait for completion.", command))
        } else {
            // Check if we see a shell prompt at the end, indicating completion
            // Unix shells: $, #, %
            // PowerShell/cmd: >
            let lines: Vec<&str> = output.lines().collect();
            let has_prompt = lines.last().map(|l| {
                let t = l.trim();
                t.ends_with('$') || t.ends_with('#') || t.ends_with('%') || t.ends_with('>')
            }).unwrap_or(false);
            
            if has_prompt {
                Ok(format!("Command '{}' completed. Output:\n{}", command, output))
            } else {
                Ok(format!("Command '{}' executing. Partial output:\n{}\n\nUse wait_for_pattern if you need to wait for completion.", command, output))
            }
        }
    }
}

// ============================================================================
// Send Key Tool
// ============================================================================

/// Tool for sending special keys or text to the terminal
pub struct SendKeyTool {
    executor: CommandExecutor,
    state: Arc<TerminalToolState>,
}

impl SendKeyTool {
    pub fn new(executor: CommandExecutor, state: Arc<TerminalToolState>) -> Self {
        Self { executor, state }
    }
}

#[async_trait]
impl Tool for SendKeyTool {
    fn definition(&self) -> ToolDefinition {
        ToolDefinition {
            name: "send_key".to_string(),
            description: "Send a key or key combination to the terminal. Use this for interactive prompts that need Enter, Ctrl+C, 'q' to quit, 'y'/'n' for confirmations, etc.".to_string(),
            parameters: ToolParameters::new()
                .with_property(
                    "key",
                    ParameterSchema::string_with_desc("The key to send. Options: 'enter', 'ctrl+c', 'ctrl+d', 'ctrl+z', 'escape', 'tab', 'space', 'q', 'y', 'n', or any single character/short text."),
                    true,
                ),
        }
    }

    async fn execute(&self, args: Value, ctx: &ToolContext) -> ToolResult {
        // Check for cancellation before executing
        if let Some(cancel_flag) = &ctx.cancel_flag {
            if cancel_flag.load(std::sync::atomic::Ordering::SeqCst) {
                return Err(ToolError::ExecutionFailed("Cancelled by user".to_string()));
            }
        }
        
        let terminal_id = ctx.terminal_id.as_ref()
            .ok_or_else(|| ToolError::ExecutionFailed("No terminal ID in context".to_string()))?;
        
        let key = args.get("key")
            .and_then(|v| v.as_str())
            .ok_or_else(|| ToolError::InvalidArguments("Missing 'key' argument".to_string()))?;

        // Map key names to actual bytes
        let bytes = match key.to_lowercase().as_str() {
            "enter" | "return" => ctx.line_ending().to_string(),  // Use appropriate line ending for platform
            "ctrl+c" => "\x03".to_string(),
            "ctrl+d" => "\x04".to_string(),
            "ctrl+z" => "\x1a".to_string(),
            "ctrl+l" => "\x0c".to_string(),
            "escape" | "esc" => "\x1b".to_string(),
            "tab" => "\t".to_string(),
            "space" => " ".to_string(),
            "up" => "\x1b[A".to_string(),
            "down" => "\x1b[B".to_string(),
            "left" => "\x1b[D".to_string(),
            "right" => "\x1b[C".to_string(),
            // For single chars like 'q', 'y', 'n', or short text, send as-is
            other => other.to_string(),
        };

        let executor = self.executor.clone();
        executor(terminal_id.clone(), bytes).await
            .map_err(|e| ToolError::ExecutionFailed(format!("Failed to send key: {}", e)))?;

        // Wait briefly for response, checking for cancellation
        for _ in 0..3 {
            tokio::time::sleep(Duration::from_millis(100)).await;
            if let Some(cancel_flag) = &ctx.cancel_flag {
                if cancel_flag.load(std::sync::atomic::Ordering::SeqCst) {
                    return Err(ToolError::ExecutionFailed("Cancelled by user".to_string()));
                }
            }
        }

        // Read any optimized output
        let output = self.state.get_optimized_output(terminal_id, 20).await;
        
        if output.is_empty() {
            Ok(format!("Sent '{}' to terminal", key))
        } else {
            Ok(format!("Sent '{}'. Output:\n{}", key, output))
        }
    }
}

// ============================================================================
// Request User Input Tool
// ============================================================================

/// Tool for requesting input from the user (passwords, confirmations, etc.)
pub struct RequestUserInputTool {
    state: Arc<TerminalToolState>,
    app_handle: AppHandle,
    executor: CommandExecutor,
}

impl RequestUserInputTool {
    pub fn new(state: Arc<TerminalToolState>, app_handle: AppHandle, executor: CommandExecutor) -> Self {
        Self { state, app_handle, executor }
    }
}

#[derive(Debug, Clone, serde::Serialize)]
#[serde(rename_all = "camelCase")]
struct InputRequestEvent {
    terminal_id: String,
    event: InputRequestPayload,
}

#[derive(Debug, Clone, serde::Serialize)]
#[serde(rename_all = "snake_case")]
struct InputRequestPayload {
    event: &'static str,
    request_id: String,
    prompt: String,
    is_password: bool,
}

#[async_trait]
impl Tool for RequestUserInputTool {
    fn definition(&self) -> ToolDefinition {
        ToolDefinition {
            name: "request_user_input".to_string(),
            description: "Request input from the user via a dialog. Use this when you need a password, sensitive information, or confirmation that shouldn't be typed in the terminal. The user will see a dialog and can enter their input securely.".to_string(),
            parameters: ToolParameters::new()
                .with_property(
                    "prompt",
                    ParameterSchema::string_with_desc("The prompt to show the user explaining what input is needed"),
                    true,
                )
                .with_property(
                    "is_password",
                    ParameterSchema::boolean().with_description("Whether this is a password (will be masked in the UI)"),
                    false,
                ),
        }
    }

    async fn execute(&self, args: Value, ctx: &ToolContext) -> ToolResult {
        let terminal_id = ctx.terminal_id.as_ref()
            .ok_or_else(|| ToolError::ExecutionFailed("No terminal ID in context".to_string()))?;
        
        let prompt = args.get("prompt")
            .and_then(|v| v.as_str())
            .ok_or_else(|| ToolError::InvalidArguments("Missing 'prompt' argument".to_string()))?;

        let is_password = args.get("is_password")
            .and_then(|v| v.as_bool())
            .unwrap_or(false);

        // Generate unique request ID
        let request_id = format!("input_{}", uuid::Uuid::new_v4());

        // Register the request and get a receiver for the response
        let response_rx = self.state.register_input_request(request_id.clone()).await;

        // Emit event to frontend to show input dialog
        let event = InputRequestEvent {
            terminal_id: terminal_id.clone(),
            event: InputRequestPayload {
                event: "input_request",
                request_id: request_id.clone(),
                prompt: prompt.to_string(),
                is_password,
            },
        };

        self.app_handle.emit("agent-event", &event)
            .map_err(|e| ToolError::ExecutionFailed(format!("Failed to request user input: {}", e)))?;

        // Wait for user response with timeout (60 seconds)
        let result = tokio::time::timeout(Duration::from_secs(60), response_rx).await;

        match result {
            Ok(Ok(value)) => {
                // Mark the command start position BEFORE sending input
                // This allows subsequent wait_for_pattern to see output after this input
                self.state.mark_command_start(terminal_id).await;
                
                // Send the input directly to the terminal with appropriate line ending
                let input_with_newline = format!("{}{}", value, ctx.line_ending());
                let executor = self.executor.clone();
                executor(terminal_id.clone(), input_with_newline).await
                    .map_err(|e| ToolError::ExecutionFailed(format!("Failed to send input: {}", e)))?;

                // Wait longer for password prompts as they often have processing time
                let wait_time = if is_password { 2000 } else { 500 };
                tokio::time::sleep(Duration::from_millis(wait_time)).await;
                
                // Get output since we sent the input
                let output = self.state.get_optimized_output_since_command_start(terminal_id).await;
                
                if is_password {
                    // For passwords, check if we got past the prompt
                    if output.is_empty() {
                        Ok("Password entered. Use wait_for_pattern or read_terminal_output to check result.".to_string())
                    } else if output.contains("incorrect") || output.contains("Authentication failure") || output.contains("Sorry") {
                        Ok(format!("Password may have failed. Output:\n{}", output))
                    } else {
                        Ok(format!("Password accepted. Output:\n{}", output))
                    }
                } else {
                    if output.is_empty() {
                        Ok("Input sent successfully.".to_string())
                    } else {
                        Ok(format!("Input sent. Output:\n{}", output))
                    }
                }
            }
            Ok(Err(_)) => {
                Err(ToolError::ExecutionFailed("User input request was cancelled".to_string()))
            }
            Err(_) => {
                // Timeout - clean up the pending request
                self.state.cancel_input_request(&request_id).await;
                Err(ToolError::ExecutionFailed("User input request timed out after 60 seconds".to_string()))
            }
        }
    }
}

// ============================================================================
// Read Output Tool
// ============================================================================

/// Tool for reading recent output from the terminal
pub struct ReadOutputTool {
    state: Arc<TerminalToolState>,
}

impl ReadOutputTool {
    pub fn new(state: Arc<TerminalToolState>) -> Self {
        Self { state }
    }
}

#[async_trait]
impl Tool for ReadOutputTool {
    fn definition(&self) -> ToolDefinition {
        ToolDefinition {
            name: "read_terminal_output".to_string(),
            description: "Read the recent output from the terminal. Output is automatically cleaned (ANSI codes stripped, progress bars simplified) to reduce noise. Use this to see the results of commands you've executed or to understand the current state of the terminal.".to_string(),
            parameters: ToolParameters::new()
                .with_property(
                    "lines",
                    ParameterSchema::integer().with_description("Number of recent lines to read. Default 50, max 500."),
                    false,
                ),
        }
    }

    async fn execute(&self, args: Value, ctx: &ToolContext) -> ToolResult {
        let terminal_id = ctx.terminal_id.as_ref()
            .ok_or_else(|| ToolError::ExecutionFailed("No terminal ID in context".to_string()))?;
        
        let lines = args.get("lines")
            .and_then(|v| v.as_u64())
            .map(|v| v.min(500) as usize)
            .unwrap_or(50);

        let output = self.state.get_optimized_output(terminal_id, lines).await;
        
        if output.is_empty() {
            Ok("No recent output available".to_string())
        } else {
            Ok(output)
        }
    }
}

// ============================================================================
// Wait Seconds Tool
// ============================================================================

/// Tool for waiting a specified number of seconds then checking output
pub struct WaitSecondsTool {
    state: Arc<TerminalToolState>,
}

impl WaitSecondsTool {
    pub fn new(state: Arc<TerminalToolState>) -> Self {
        Self { state }
    }
}

#[async_trait]
impl Tool for WaitSecondsTool {
    fn definition(&self) -> ToolDefinition {
        ToolDefinition {
            name: "wait_seconds".to_string(),
            description: "Wait for a specified number of seconds, then return the latest terminal output. Use this to wait for long-running operations like downloads, installations, or builds to complete.".to_string(),
            parameters: ToolParameters::new()
                .with_property(
                    "seconds",
                    ParameterSchema::integer().with_description("Number of seconds to wait (1-60, default 5)"),
                    false,
                )
                .with_property(
                    "reason",
                    ParameterSchema::string_with_desc("Brief reason for waiting (for logging)"),
                    false,
                ),
        }
    }

    async fn execute(&self, args: Value, ctx: &ToolContext) -> ToolResult {
        let terminal_id = ctx.terminal_id.as_ref()
            .ok_or_else(|| ToolError::ExecutionFailed("No terminal ID in context".to_string()))?;
        
        let seconds = args.get("seconds")
            .and_then(|v| v.as_u64())
            .map(|v| v.clamp(1, 60))
            .unwrap_or(5);

        let reason = args.get("reason")
            .and_then(|v| v.as_str())
            .unwrap_or("waiting");
        
        let _ = reason; // Used for context in tool call
        
        tokio::time::sleep(Duration::from_secs(seconds)).await;

        // Get optimized recent output after waiting
        let output = self.state.get_optimized_output(terminal_id, 100).await;
        
        if output.is_empty() {
            Ok(format!("Waited {} seconds. No new output.", seconds))
        } else {
            Ok(format!("Waited {} seconds. Recent output:\n{}", seconds, output))
        }
    }
}

// ============================================================================
// Wait For Pattern Tool
// ============================================================================

/// Tool for waiting until a pattern appears in the terminal output
pub struct WaitForPatternTool {
    state: Arc<TerminalToolState>,
}

impl WaitForPatternTool {
    pub fn new(state: Arc<TerminalToolState>) -> Self {
        Self { state }
    }
    
    /// Check if the LAST non-empty line of output looks like a shell prompt
    /// This is more strict than checking anywhere in output
    fn ends_with_shell_prompt(output: &str) -> bool {
        // Get the last few non-empty lines (some terminals add blank lines)
        let last_lines: Vec<&str> = output
            .lines()
            .rev()
            .filter(|l| !l.trim().is_empty())
            .take(3)
            .collect();
        
        if last_lines.is_empty() {
            return false;
        }
        
        let last_line = last_lines[0].trim();
        
        // Skip if it's too short to be a real prompt
        if last_line.len() < 2 {
            return false;
        }
        
        // Common shell prompt patterns - must be at the END of the line
        // user@host:~$ or root@host:~# or [user@host ~]$ etc.
        
        // Check for $ # % at end with optional space
        let trimmed = last_line.trim_end();
        let ends_with_prompt_char = trimmed.ends_with('$') || trimmed.ends_with('#') || trimmed.ends_with('%');
        
        if ends_with_prompt_char {
            // Make sure it looks like a real prompt:
            // - Contains @ (user@host)
            // - Contains : (host:path)
            // - Ends with ]$ or ]# (bracketed prompts like [user@host ~]$)
            // - Or is a simple prompt with username pattern
            if trimmed.contains('@') || trimmed.contains(':') || 
               trimmed.ends_with("]$") || trimmed.ends_with("]#") || trimmed.ends_with("]%") ||
               trimmed.contains("~") {
                return true;
            }
            // Also accept if the line is short and looks like a simple prompt (e.g., "bash-5.1$")
            if trimmed.len() < 30 && !trimmed.contains(' ') {
                return true;
            }
        }
        
        // PowerShell/Windows style prompts ending with >
        if trimmed.ends_with('>') && (trimmed.contains(':') || trimmed.contains("PS ")) {
            return true;
        }
        
        false
    }
}

#[async_trait]
impl Tool for WaitForPatternTool {
    fn definition(&self) -> ToolDefinition {
        ToolDefinition {
            name: "wait_for_pattern".to_string(),
            description: "Wait until one of the specified patterns appears in the terminal output, or until a shell prompt indicates command completion. Useful for waiting for command completion or specific prompts. Also automatically checks for shell prompt ($, #, %, > for PowerShell) every few seconds as a fallback.".to_string(),
            parameters: ToolParameters::new()
                .with_property(
                    "patterns",
                    ParameterSchema::array(ParameterSchema::string())
                        .with_description("Array of text patterns to wait for. Returns when ANY pattern is found."),
                    true,
                )
                .with_property(
                    "timeout_seconds",
                    ParameterSchema::integer().with_description("Maximum time to wait in seconds. Default 30, max 120."),
                    false,
                )
                .with_property(
                    "check_shell_prompt",
                    ParameterSchema::boolean().with_description("Also check for shell prompt ($, #, %, > for PowerShell) as indication of command completion. Default true."),
                    false,
                ),
        }
    }

    async fn execute(&self, args: Value, ctx: &ToolContext) -> ToolResult {
        let terminal_id = ctx.terminal_id.as_ref()
            .ok_or_else(|| ToolError::ExecutionFailed("No terminal ID in context".to_string()))?;
        
        // Support both single "pattern" (legacy) and "patterns" array
        let patterns: Vec<String> = if let Some(patterns_val) = args.get("patterns") {
            if let Some(arr) = patterns_val.as_array() {
                arr.iter()
                    .filter_map(|v| v.as_str().map(|s| s.to_string()))
                    .collect()
            } else if let Some(s) = patterns_val.as_str() {
                vec![s.to_string()]
            } else {
                return Err(ToolError::InvalidArguments("'patterns' must be an array of strings".to_string()));
            }
        } else if let Some(pattern) = args.get("pattern").and_then(|v| v.as_str()) {
            // Legacy single pattern support
            vec![pattern.to_string()]
        } else {
            return Err(ToolError::InvalidArguments("Missing 'patterns' argument".to_string()));
        };
        
        if patterns.is_empty() {
            return Err(ToolError::InvalidArguments("At least one pattern is required".to_string()));
        }

        let timeout_secs = args.get("timeout_seconds")
            .and_then(|v| v.as_u64())
            .map(|v| v.min(120))
            .unwrap_or(30);
            
        let check_shell_prompt = args.get("check_shell_prompt")
            .and_then(|v| v.as_bool())
            .unwrap_or(true);

        let deadline = tokio::time::Instant::now() + Duration::from_secs(timeout_secs);
        
        // Track if we've seen any output yet (to avoid false early shell prompt detection)
        let mut seen_output = false;
        
        loop {
            // Check for cancellation at the start of each loop iteration
            if let Some(cancel_flag) = &ctx.cancel_flag {
                if cancel_flag.load(std::sync::atomic::Ordering::SeqCst) {
                    return Err(ToolError::ExecutionFailed("Cancelled by user".to_string()));
                }
            }
            
            if tokio::time::Instant::now() >= deadline {
                // On timeout, return what output we have so far for debugging
                let recent = self.state.get_optimized_output_since_command_start(terminal_id).await;
                return Err(ToolError::ExecutionFailed(format!(
                    "Timeout waiting for patterns {:?} after {} seconds. Output so far:\n{}",
                    patterns, timeout_secs, recent
                )));
            }

            // Get output SINCE the last command was started - this prevents matching old prompts
            let output = self.state.get_output_since_command_start(terminal_id).await;
            let combined = output.join("\n");
            
            // Track if we've received any meaningful output
            if !seen_output && !combined.trim().is_empty() {
                seen_output = true;
            }
            
            // Check for any of the patterns in NEW output only
            for pattern in &patterns {
                if combined.contains(pattern.as_str()) {
                    let recent = self.state.get_optimized_output_since_command_start(terminal_id).await;
                    return Ok(format!("Pattern '{}' found. Output:\n{}", pattern, recent));
                }
            }
            
            // Check for shell prompt on EVERY iteration for fast command completion detection
            // Only check after we've seen some output to avoid false positives
            if check_shell_prompt && seen_output {
                // Check if shell prompt is at the END of NEW output
                if Self::ends_with_shell_prompt(&combined) {
                    let recent = self.state.get_optimized_output_since_command_start(terminal_id).await;
                    return Ok(format!("Command completed (shell prompt detected). Output:\n{}", recent));
                }
            }

            // Wait a bit before checking again (200ms for responsive detection)
            tokio::time::sleep(Duration::from_millis(200)).await;
        }
    }
}

// ============================================================================
// Get Working Directory Tool
// ============================================================================

/// Tool for getting information about the current working directory
pub struct GetWorkingDirectoryTool {
    executor: CommandExecutor,
    state: Arc<TerminalToolState>,
}

impl GetWorkingDirectoryTool {
    pub fn new(executor: CommandExecutor, state: Arc<TerminalToolState>) -> Self {
        Self { executor, state }
    }
}

#[async_trait]
impl Tool for GetWorkingDirectoryTool {
    fn definition(&self) -> ToolDefinition {
        ToolDefinition {
            name: "get_working_directory".to_string(),
            description: "Get the current working directory in the terminal by running pwd.".to_string(),
            parameters: ToolParameters::new(),
        }
    }

    async fn execute(&self, _args: Value, ctx: &ToolContext) -> ToolResult {
        let terminal_id = ctx.terminal_id.as_ref()
            .ok_or_else(|| ToolError::ExecutionFailed("No terminal ID in context".to_string()))?;

        // Clear buffer and send pwd command
        self.state.clear_buffer(terminal_id).await;
        
        let executor = self.executor.clone();
        executor(terminal_id.clone(), "pwd\n".to_string()).await
            .map_err(|e| ToolError::ExecutionFailed(format!("Failed to send pwd: {}", e)))?;

        // Wait a moment for output
        tokio::time::sleep(Duration::from_millis(500)).await;

        let output = self.state.get_recent_output(terminal_id, 5).await;
        
        // Find the directory in output (skip the pwd command itself)
        for line in output.iter().rev() {
            let trimmed = line.trim();
            if !trimmed.is_empty() && !trimmed.contains("pwd") && trimmed.starts_with('/') {
                return Ok(trimmed.to_string());
            }
        }

        Ok("Could not determine working directory".to_string())
    }
}

// ============================================================================
// List Files Tool
// ============================================================================

/// Tool for listing files in a directory
pub struct ListFilesTool {
    executor: CommandExecutor,
    state: Arc<TerminalToolState>,
}

impl ListFilesTool {
    pub fn new(executor: CommandExecutor, state: Arc<TerminalToolState>) -> Self {
        Self { executor, state }
    }
}

#[async_trait]
impl Tool for ListFilesTool {
    fn definition(&self) -> ToolDefinition {
        ToolDefinition {
            name: "list_files".to_string(),
            description: "List files and directories. Runs 'ls -la' with optional path argument.".to_string(),
            parameters: ToolParameters::new()
                .with_property(
                    "path",
                    ParameterSchema::string_with_desc("Optional path to list. Defaults to current directory."),
                    false,
                ),
        }
    }

    async fn execute(&self, args: Value, ctx: &ToolContext) -> ToolResult {
        let terminal_id = ctx.terminal_id.as_ref()
            .ok_or_else(|| ToolError::ExecutionFailed("No terminal ID in context".to_string()))?;

        let path = args.get("path").and_then(|v| v.as_str()).unwrap_or(".");
        let command = format!("ls -la {}\n", path);

        // Clear buffer and send command
        self.state.clear_buffer(terminal_id).await;
        
        let executor = self.executor.clone();
        executor(terminal_id.clone(), command).await
            .map_err(|e| ToolError::ExecutionFailed(format!("Failed to send ls: {}", e)))?;

        // Wait for output
        tokio::time::sleep(Duration::from_millis(1000)).await;

        let output = self.state.get_optimized_output(terminal_id, 100).await;
        Ok(output)
    }
}

// ============================================================================
// Read File Tool
// ============================================================================

/// Tool for reading file contents
pub struct ReadFileTool {
    executor: CommandExecutor,
    state: Arc<TerminalToolState>,
}

impl ReadFileTool {
    pub fn new(executor: CommandExecutor, state: Arc<TerminalToolState>) -> Self {
        Self { executor, state }
    }
}

#[async_trait]
impl Tool for ReadFileTool {
    fn definition(&self) -> ToolDefinition {
        ToolDefinition {
            name: "read_file".to_string(),
            description: "Read the contents of a file using cat. For large files, consider using head/tail.".to_string(),
            parameters: ToolParameters::new()
                .with_property(
                    "path",
                    ParameterSchema::string_with_desc("Path to the file to read"),
                    true,
                )
                .with_property(
                    "lines",
                    ParameterSchema::integer().with_description("If specified, only read this many lines from the start (uses head)"),
                    false,
                ),
        }
    }

    async fn execute(&self, args: Value, ctx: &ToolContext) -> ToolResult {
        let terminal_id = ctx.terminal_id.as_ref()
            .ok_or_else(|| ToolError::ExecutionFailed("No terminal ID in context".to_string()))?;

        let path = args.get("path")
            .and_then(|v| v.as_str())
            .ok_or_else(|| ToolError::InvalidArguments("Missing 'path' argument".to_string()))?;

        let command = if let Some(lines) = args.get("lines").and_then(|v| v.as_u64()) {
            format!("head -n {} {}\n", lines, path)
        } else {
            format!("cat {}\n", path)
        };

        // Clear buffer and send command
        self.state.clear_buffer(terminal_id).await;
        
        let executor = self.executor.clone();
        executor(terminal_id.clone(), command).await
            .map_err(|e| ToolError::ExecutionFailed(format!("Failed to read file: {}", e)))?;

        // Wait for output
        tokio::time::sleep(Duration::from_millis(1000)).await;

        let output = self.state.get_optimized_output(terminal_id, 500).await;
        Ok(output)
    }
}

// ============================================================================
// Web Search Tool
// ============================================================================

use std::sync::atomic::{AtomicUsize, Ordering};

/// Tool for searching the web using Perplexity API via Hana proxy
/// Limited to 1 search per agent run to prevent excessive API usage
pub struct WebSearchTool {
    api_base_url: String,
    api_key: Option<String>,
    search_count: Arc<AtomicUsize>,
}

impl WebSearchTool {
    pub fn new(api_base_url: String, api_key: Option<String>, search_count: Arc<AtomicUsize>) -> Self {
        Self { 
            api_base_url, 
            api_key,
            search_count,
        }
    }
}

#[derive(Debug, serde::Deserialize)]
struct WebSearchResponse {
    answer: String,
    citations: Vec<String>,
    search_results: Vec<WebSearchResult>,
}

#[derive(Debug, serde::Deserialize)]
struct WebSearchResult {
    title: String,
    url: String,
    snippet: Option<String>,
}

#[async_trait]
impl Tool for WebSearchTool {
    fn definition(&self) -> ToolDefinition {
        ToolDefinition {
            name: "web_search".to_string(),
            description: "Search the web for current information. Use this when you need up-to-date information about events, news, documentation, or any topic where your training data might be outdated. Returns a summary answer with citations and source URLs.".to_string(),
            parameters: ToolParameters::new()
                .with_property(
                    "query",
                    ParameterSchema::string_with_desc("The search query. Be specific and detailed for best results."),
                    true,
                ),
        }
    }

    async fn execute(&self, args: Value, _ctx: &ToolContext) -> ToolResult {
        // Enforce single search limit per request
        let previous_count = self.search_count.fetch_add(1, Ordering::SeqCst);
        if previous_count >= 1 {
            return Err(ToolError::ExecutionFailed(
                "Search limit reached: Only ONE web search is allowed per user request. \
                 You already searched once - use that information to answer. \
                 If you need more info, ask the user to make a new request.".to_string()
            ));
        }
        
        let query = args.get("query")
            .and_then(|v| v.as_str())
            .ok_or_else(|| ToolError::InvalidArguments("Missing 'query' argument".to_string()))?;

        let client = reqwest::Client::new();
        let url = format!("{}/v1/search", self.api_base_url);
        
        let mut request = client.post(&url)
            .header("Content-Type", "application/json")
            .json(&serde_json::json!({
                "query": query
            }));

        // Add authorization if we have an API key (OAuth token)
        if let Some(ref key) = self.api_key {
            request = request.header("Authorization", format!("Bearer {}", key));
        }

        let response = request.send().await
            .map_err(|e| ToolError::ExecutionFailed(format!("Search request failed: {}", e)))?;

        if !response.status().is_success() {
            let status = response.status();
            let error_text = response.text().await.unwrap_or_else(|_| "Unknown error".to_string());
            return Err(ToolError::ExecutionFailed(format!("Search failed with status {}: {}", status, error_text)));
        }

        let search_response: WebSearchResponse = response.json().await
            .map_err(|e| ToolError::ExecutionFailed(format!("Failed to parse search response: {}", e)))?;

        // Format the response for the AI
        let mut result = String::new();
        result.push_str(&search_response.answer);
        result.push_str("\n\n");
        
        // Add sources as simple URL list for the AI to cite inline
        if !search_response.citations.is_empty() {
            result.push_str("Sources:\n");
            for citation in &search_response.citations {
                result.push_str(&format!("- {}\n", citation));
            }
        } else if !search_response.search_results.is_empty() {
            result.push_str("Sources:\n");
            for source in &search_response.search_results {
                result.push_str(&format!("- {}\n", source.url));
            }
        }

        Ok(result)
    }
}

// ============================================================================
// Render UI Component Tool
// ============================================================================

/// Tool for rendering interactive UI components in the chat
pub struct RenderUITool;

impl RenderUITool {
    pub fn new() -> Self {
        Self
    }
}

#[async_trait]
impl Tool for RenderUITool {
    fn definition(&self) -> ToolDefinition {
        ToolDefinition {
            name: "render_ui".to_string(),
            description: r#"Render an interactive UI component in the chat. REQUIRED for any tabular data - never use markdown tables. You can call this multiple times in a response to show multiple visualizations with text between them.

Available component types:
- table: Data table - ALWAYS USE THIS FOR TABULAR DATA, never markdown tables
- bar-chart: Horizontal bar chart for comparing values
- pie-chart: Pie/donut chart for showing proportions  
- progress: Progress bars for showing completion
- metric: Key-value metrics with optional trends
- alert: Info/warning/error/success alerts

IMPORTANT: Do NOT use grey colors - they blend with the dark background. Use vibrant colors like blue, green, orange, red, purple, teal, pink, yellow. If you don't specify colors, good defaults will be used."#.to_string(),
            parameters: ToolParameters::new()
                .with_property(
                    "type",
                    ParameterSchema::string_with_desc("Component type: 'table', 'bar-chart', 'pie-chart', 'progress', 'metric', or 'alert'"),
                    true,
                )
                .with_property(
                    "data",
                    ParameterSchema::object().with_description(r#"Component data. Structure depends on type:
- table: {headers: string[], rows: string[][]} - USE THIS FOR ANY TABULAR DATA
- bar-chart/pie-chart: Array of {label, value, color?} - avoid grey colors!
- progress: Array of {label, value, max, color?}
- metric: Array of {label, value, unit?, trend?: 'up'|'down'|'neutral', change?}
- alert: {type: 'info'|'warning'|'error'|'success', title?, message}"#),
                    true,
                )
                .with_property(
                    "title",
                    ParameterSchema::string_with_desc("Optional title for the component"),
                    false,
                ),
        }
    }

    async fn execute(&self, args: Value, _ctx: &ToolContext) -> ToolResult {
        let component_type = args.get("type")
            .and_then(|v| v.as_str())
            .ok_or_else(|| ToolError::InvalidArguments("Missing 'type' argument".to_string()))?;

        let data = args.get("data")
            .ok_or_else(|| ToolError::InvalidArguments("Missing 'data' argument".to_string()))?;

        let title = args.get("title").and_then(|v| v.as_str());

        // Validate component type
        let valid_types = ["bar-chart", "pie-chart", "progress", "table", "metric", "alert", "code"];
        if !valid_types.contains(&component_type) {
            return Err(ToolError::InvalidArguments(format!(
                "Invalid component type '{}'. Valid types: {:?}",
                component_type, valid_types
            )));
        }

        // Build the component JSON
        let mut component = serde_json::json!({
            "type": component_type,
            "data": data
        });

        if let Some(t) = title {
            component["title"] = serde_json::Value::String(t.to_string());
        }

        // Return as a special hana-ui code block that the frontend will parse
        let json_str = serde_json::to_string_pretty(&component)
            .map_err(|e| ToolError::ExecutionFailed(format!("Failed to serialize component: {}", e)))?;

        Ok(format!("```hana-ui\n{}\n```", json_str))
    }
}

// ============================================================================
// Factory function for creating terminal tools
// ============================================================================

/// Create all terminal tools with shared state
pub fn create_terminal_tools(
    executor: CommandExecutor,
    state: Arc<TerminalToolState>,
    app_handle: AppHandle,
    api_base_url: Option<String>,
    api_key: Option<String>,
    search_counter: Arc<AtomicUsize>,
) -> Vec<Arc<dyn Tool>> {
    let mut tools: Vec<Arc<dyn Tool>> = vec![
        Arc::new(ExecuteCommandTool::new(executor.clone(), state.clone())) as Arc<dyn Tool>,
        Arc::new(ReadOutputTool::new(state.clone())),
        Arc::new(SendKeyTool::new(executor.clone(), state.clone())),
        Arc::new(WaitSecondsTool::new(state.clone())),
        Arc::new(WaitForPatternTool::new(state.clone())),
        Arc::new(GetWorkingDirectoryTool::new(executor.clone(), state.clone())),
        Arc::new(ListFilesTool::new(executor.clone(), state.clone())),
        Arc::new(ReadFileTool::new(executor.clone(), state.clone())),
        Arc::new(RequestUserInputTool::new(state.clone(), app_handle, executor.clone())),
        Arc::new(RenderUITool::new()),
    ];

    // Add web search tool if API URL is configured
    if let Some(base_url) = api_base_url {
        tools.push(Arc::new(WebSearchTool::new(base_url, api_key, search_counter)));
    }

    tools
}
