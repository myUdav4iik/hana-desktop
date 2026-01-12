//! Tool trait and registry for the Hana AI agent system

use super::types::{ToolCall, ToolDefinition, ToolParameters, ParameterSchema};
use async_trait::async_trait;
use serde_json::Value;
use std::collections::HashMap;
use std::sync::Arc;

pub type ToolResult = Result<String, ToolError>;

#[derive(Debug, Clone)]
pub enum ToolError {
    InvalidArguments(String),
    ExecutionFailed(String),
    PermissionDenied(String),
    Retry(String),
    NotFound(String),
}

impl std::fmt::Display for ToolError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            ToolError::InvalidArguments(s) => write!(f, "Invalid arguments: {}", s),
            ToolError::ExecutionFailed(s) => write!(f, "Execution failed: {}", s),
            ToolError::PermissionDenied(s) => write!(f, "Permission denied: {}", s),
            ToolError::Retry(s) => write!(f, "Retry requested: {}", s),
            ToolError::NotFound(s) => write!(f, "Not found: {}", s),
        }
    }
}

impl std::error::Error for ToolError {}

/// Context provided to tools during execution (similar to PydanticAI's RunContext)
#[derive(Debug, Clone)]
pub struct ToolContext {
    /// The terminal ID this agent is connected to
    pub terminal_id: Option<String>,
    /// The connection ID for the SSH session
    pub connection_id: Option<String>,
    /// Current working directory
    pub working_directory: Option<String>,
    /// Custom data that can be passed to tools
    pub custom_data: HashMap<String, Value>,
    /// Cancellation flag to abort running operations
    pub cancel_flag: Option<std::sync::Arc<std::sync::atomic::AtomicBool>>,
    /// Whether this is a local Windows terminal (affects line endings)
    pub is_local_windows: bool,
}

impl Default for ToolContext {
    fn default() -> Self {
        Self {
            terminal_id: None,
            connection_id: None,
            working_directory: None,
            custom_data: HashMap::new(),
            cancel_flag: None,
            is_local_windows: false,
        }
    }
}

impl ToolContext {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn with_terminal(mut self, terminal_id: impl Into<String>) -> Self {
        self.terminal_id = Some(terminal_id.into());
        self
    }

    pub fn with_connection(mut self, connection_id: impl Into<String>) -> Self {
        self.connection_id = Some(connection_id.into());
        self
    }

    pub fn with_cancel_flag(mut self, cancel_flag: std::sync::Arc<std::sync::atomic::AtomicBool>) -> Self {
        self.cancel_flag = Some(cancel_flag);
        self
    }

    pub fn with_local_windows(mut self, is_local: bool) -> Self {
        self.is_local_windows = is_local;
        self
    }

    /// Get the appropriate line ending for this terminal
    /// Windows PowerShell uses \r, Unix/SSH uses \n
    pub fn line_ending(&self) -> &'static str {
        if self.is_local_windows {
            "\r"
        } else {
            "\n"
        }
    }
}

/// Trait for implementing tools that can be called by the agent
#[async_trait]
pub trait Tool: Send + Sync {
    fn definition(&self) -> ToolDefinition;
    async fn execute(&self, args: Value, ctx: &ToolContext) -> ToolResult;
    fn max_retries(&self) -> u32 {
        1
    }
}

/// Registry that holds all available tools for an agent
pub struct ToolRegistry {
    tools: HashMap<String, Arc<dyn Tool>>,
}

impl Default for ToolRegistry {
    fn default() -> Self {
        Self::new()
    }
}

impl ToolRegistry {
    pub fn new() -> Self {
        Self {
            tools: HashMap::new(),
        }
    }

    pub fn register<T: Tool + 'static>(&mut self, tool: T) {
        let def = tool.definition();
        self.tools.insert(def.name.clone(), Arc::new(tool));
    }

    pub fn register_arc(&mut self, tool: Arc<dyn Tool>) {
        let def = tool.definition();
        self.tools.insert(def.name.clone(), tool);
    }

    pub fn get(&self, name: &str) -> Option<Arc<dyn Tool>> {
        self.tools.get(name).cloned()
    }

    pub fn definitions(&self) -> Vec<ToolDefinition> {
        self.tools.values().map(|t| t.definition()).collect()
    }

    pub async fn execute(&self, call: &ToolCall, ctx: &ToolContext) -> ToolResult {
        let tool = self.get(&call.name).ok_or_else(|| {
            ToolError::NotFound(format!("Tool '{}' not found", call.name))
        })?;
        
        tool.execute(call.arguments.clone(), ctx).await
    }

    pub fn has(&self, name: &str) -> bool {
        self.tools.contains_key(name)
    }

    pub fn len(&self) -> usize {
        self.tools.len()
    }

    pub fn is_empty(&self) -> bool {
        self.tools.is_empty()
    }
}
