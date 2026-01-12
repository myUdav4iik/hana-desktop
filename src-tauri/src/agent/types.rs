//! Core types for the Hana AI agent system
//! 
//! This module defines the fundamental types used throughout the agent system,
//! inspired by PydanticAI's architecture.

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use uuid::Uuid;

// ============================================================================
// Message Types (similar to PydanticAI's ModelMessage)
// ============================================================================

/// Represents a message in the conversation
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Message {
    System(SystemMessage),
    User(UserMessage),
    Assistant(AssistantMessage),
    ToolResult(ToolResultMessage),
}

impl Message {
    pub fn system(content: impl Into<String>) -> Self {
        Message::System(SystemMessage {
            content: content.into(),
            timestamp: Utc::now(),
        })
    }

    pub fn user(content: impl Into<String>) -> Self {
        Message::User(UserMessage {
            content: content.into(),
            timestamp: Utc::now(),
        })
    }

    pub fn assistant(content: impl Into<String>) -> Self {
        Message::Assistant(AssistantMessage {
            content: Some(content.into()),
            tool_calls: Vec::new(),
            timestamp: Utc::now(),
        })
    }

    pub fn assistant_with_tool_calls(content: Option<String>, tool_calls: Vec<ToolCall>) -> Self {
        Message::Assistant(AssistantMessage {
            content,
            tool_calls,
            timestamp: Utc::now(),
        })
    }

    pub fn tool_result(tool_call_id: impl Into<String>, content: impl Into<String>) -> Self {
        Message::ToolResult(ToolResultMessage {
            tool_call_id: tool_call_id.into(),
            content: content.into(),
            is_error: false,
            timestamp: Utc::now(),
        })
    }

    pub fn tool_error(tool_call_id: impl Into<String>, error: impl Into<String>) -> Self {
        Message::ToolResult(ToolResultMessage {
            tool_call_id: tool_call_id.into(),
            content: error.into(),
            is_error: true,
            timestamp: Utc::now(),
        })
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SystemMessage {
    pub content: String,
    pub timestamp: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UserMessage {
    pub content: String,
    pub timestamp: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AssistantMessage {
    pub content: Option<String>,
    pub tool_calls: Vec<ToolCall>,
    pub timestamp: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ToolResultMessage {
    pub tool_call_id: String,
    pub content: String,
    pub is_error: bool,
    pub timestamp: DateTime<Utc>,
}

// ============================================================================
// Tool Call Types
// ============================================================================

/// Represents a tool call request from the model
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ToolCall {
    pub id: String,
    pub name: String,
    pub arguments: serde_json::Value,
}

impl ToolCall {
    pub fn new(name: impl Into<String>, arguments: serde_json::Value) -> Self {
        Self {
            id: format!("call_{}", Uuid::new_v4().to_string().replace("-", "")),
            name: name.into(),
            arguments,
        }
    }
}

// ============================================================================
// Tool Definition Types
// ============================================================================

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ParameterSchema {
    #[serde(rename = "type")]
    pub param_type: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
    #[serde(rename = "enum", skip_serializing_if = "Option::is_none")]
    pub enum_values: Option<Vec<String>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub items: Option<Box<ParameterSchema>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub properties: Option<HashMap<String, ParameterSchema>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub required: Option<Vec<String>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub default: Option<serde_json::Value>,
}

impl ParameterSchema {
    pub fn string() -> Self {
        Self {
            param_type: "string".to_string(),
            description: None,
            enum_values: None,
            items: None,
            properties: None,
            required: None,
            default: None,
        }
    }

    pub fn string_with_desc(description: impl Into<String>) -> Self {
        Self {
            param_type: "string".to_string(),
            description: Some(description.into()),
            enum_values: None,
            items: None,
            properties: None,
            required: None,
            default: None,
        }
    }

    pub fn integer() -> Self {
        Self {
            param_type: "integer".to_string(),
            description: None,
            enum_values: None,
            items: None,
            properties: None,
            required: None,
            default: None,
        }
    }

    pub fn boolean() -> Self {
        Self {
            param_type: "boolean".to_string(),
            description: None,
            enum_values: None,
            items: None,
            properties: None,
            required: None,
            default: None,
        }
    }

    pub fn array(items: ParameterSchema) -> Self {
        Self {
            param_type: "array".to_string(),
            description: None,
            enum_values: None,
            items: Some(Box::new(items)),
            properties: None,
            required: None,
            default: None,
        }
    }

    pub fn object() -> Self {
        Self {
            param_type: "object".to_string(),
            description: None,
            enum_values: None,
            items: None,
            properties: None,
            required: None,
            default: None,
        }
    }

    pub fn with_description(mut self, desc: impl Into<String>) -> Self {
        self.description = Some(desc.into());
        self
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ToolParameters {
    #[serde(rename = "type")]
    pub schema_type: String,
    pub properties: HashMap<String, ParameterSchema>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub required: Vec<String>,
    #[serde(rename = "additionalProperties", skip_serializing_if = "Option::is_none")]
    pub additional_properties: Option<bool>,
}

impl Default for ToolParameters {
    fn default() -> Self {
        Self {
            schema_type: "object".to_string(),
            properties: HashMap::new(),
            required: Vec::new(),
            additional_properties: Some(false),
        }
    }
}

impl ToolParameters {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn with_property(
        mut self,
        name: impl Into<String>,
        schema: ParameterSchema,
        required: bool,
    ) -> Self {
        let name = name.into();
        if required {
            self.required.push(name.clone());
        }
        self.properties.insert(name, schema);
        self
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ToolDefinition {
    pub name: String,
    pub description: String,
    pub parameters: ToolParameters,
}

// ============================================================================
// Usage Tracking
// ============================================================================

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct RequestUsage {
    pub input_tokens: u32,
    pub output_tokens: u32,
}

impl RequestUsage {
    pub fn total_tokens(&self) -> u32 {
        self.input_tokens + self.output_tokens
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct RunUsage {
    pub input_tokens: u32,
    pub output_tokens: u32,
    pub requests: u32,
    pub tool_calls: u32,
}

impl RunUsage {
    pub fn total_tokens(&self) -> u32 {
        self.input_tokens + self.output_tokens
    }

    pub fn add_request(&mut self, usage: &RequestUsage) {
        self.input_tokens += usage.input_tokens;
        self.output_tokens += usage.output_tokens;
        self.requests += 1;
    }

    pub fn add_tool_call(&mut self) {
        self.tool_calls += 1;
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UsageLimits {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub request_limit: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub total_tokens_limit: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tool_calls_limit: Option<u32>,
}

impl Default for UsageLimits {
    fn default() -> Self {
        Self {
            // Limits disabled for development
            request_limit: None,
            total_tokens_limit: None,
            tool_calls_limit: None,
        }
    }
}

impl UsageLimits {
    pub fn check_exceeded(&self, usage: &RunUsage) -> Option<String> {
        if let Some(limit) = self.request_limit {
            if usage.requests >= limit {
                return Some(format!("Request limit exceeded: {} >= {}", usage.requests, limit));
            }
        }
        if let Some(limit) = self.total_tokens_limit {
            if usage.total_tokens() >= limit {
                return Some(format!("Token limit exceeded: {} >= {}", usage.total_tokens(), limit));
            }
        }
        if let Some(limit) = self.tool_calls_limit {
            if usage.tool_calls >= limit {
                return Some(format!("Tool calls limit exceeded: {} >= {}", usage.tool_calls, limit));
            }
        }
        None
    }
}

// ============================================================================
// Model Settings
// ============================================================================

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ModelSettings {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub temperature: Option<f32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub max_tokens: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub top_p: Option<f32>,
}

impl Default for ModelSettings {
    fn default() -> Self {
        Self {
            temperature: Some(0.7),
            max_tokens: Some(4096),
            top_p: None,
        }
    }
}

// ============================================================================
// Agent Run Result
// ============================================================================

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AgentRunResult {
    pub output: String,
    pub messages: Vec<Message>,
    pub usage: RunUsage,
    pub run_id: String,
    pub success: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
}

// ============================================================================
// Streaming Event Types
// ============================================================================

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "event", rename_all = "snake_case")]
pub enum AgentStreamEvent {
    RunStart { run_id: String },
    TextDelta { delta: String },
    ToolCallStart { tool_call_id: String, tool_name: String },
    ToolCallComplete { tool_call_id: String, tool_name: String, arguments: serde_json::Value },
    ToolResult { tool_call_id: String, result: String, is_error: bool },
    RunComplete { run_id: String, output: String, usage: RunUsage },
    RunError { run_id: String, error: String },
}
