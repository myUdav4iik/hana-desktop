//! OpenAI-compatible API client for the agent
//! 
//! Supports both the Hana proxy (with auth) and custom endpoints (BYOK)

use super::types::*;
use reqwest::Client;
use serde::{Deserialize, Serialize};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

/// Configuration for the OpenAI client
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ClientConfig {
    /// API base URL (e.g., "http://localhost:3100" for Hana proxy or "https://api.openai.com")
    pub api_base_url: String,
    /// API key (for custom endpoints) or Hana OAuth token (for Hana proxy)
    pub api_key: Option<String>,
    /// Model to use (ignored when using Hana proxy - server decides)
    pub model: String,
    /// Request timeout in seconds
    pub timeout_secs: u64,
    /// Whether this is using Hana's proxy (affects auth header format)
    pub is_hana_proxy: bool,
}

impl Default for ClientConfig {
    fn default() -> Self {
        Self {
            api_base_url: "http://localhost:3100".to_string(),
            api_key: None,
            model: "default".to_string(), // Server will override for Hana proxy
            timeout_secs: 120,
            is_hana_proxy: true,
        }
    }
}

impl ClientConfig {
    /// Create config for Hana proxy with OAuth token
    pub fn with_hana_proxy(oauth_token: Option<String>, model: impl Into<String>) -> Self {
        Self {
            api_base_url: "http://localhost:3100".to_string(),
            api_key: oauth_token,
            model: model.into(), // 'conductor' or 'conductor-max'
            timeout_secs: 120,
            is_hana_proxy: true,
        }
    }

    /// Create config for OpenAI API
    pub fn with_openai(api_key: impl Into<String>) -> Self {
        Self {
            api_base_url: "https://api.openai.com".to_string(),
            api_key: Some(api_key.into()),
            model: "gpt-4o".to_string(),
            timeout_secs: 120,
            is_hana_proxy: false,
        }
    }

    /// Create config for custom endpoint (BYOK)
    pub fn with_custom(
        api_base_url: impl Into<String>, 
        api_key: Option<String>, 
        model: impl Into<String>
    ) -> Self {
        Self {
            api_base_url: api_base_url.into(),
            api_key,
            model: model.into(),
            timeout_secs: 120,
            is_hana_proxy: false,
        }
    }
}

// ============================================================================
// OpenAI API Types
// ============================================================================

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ChatCompletionRequest {
    pub model: String,
    pub messages: Vec<ApiMessage>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub temperature: Option<f32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub max_tokens: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub max_completion_tokens: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub stream: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tools: Option<Vec<ApiToolDefinition>>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "role", rename_all = "lowercase")]
pub enum ApiMessage {
    System { content: String },
    User { content: String },
    Assistant {
        #[serde(skip_serializing_if = "Option::is_none")]
        content: Option<String>,
        #[serde(skip_serializing_if = "Option::is_none")]
        tool_calls: Option<Vec<ApiToolCall>>,
    },
    Tool { content: String, tool_call_id: String },
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ApiToolDefinition {
    #[serde(rename = "type")]
    pub tool_type: String,
    pub function: ApiFunctionDef,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ApiFunctionDef {
    pub name: String,
    pub description: String,
    pub parameters: serde_json::Value,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ApiToolCall {
    pub id: String,
    #[serde(rename = "type")]
    pub call_type: String,
    pub function: ApiFunctionCall,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ApiFunctionCall {
    pub name: String,
    pub arguments: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ChatCompletionResponse {
    pub id: String,
    pub choices: Vec<ChatChoice>,
    pub usage: Option<ApiUsage>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ChatChoice {
    pub index: u32,
    pub message: ApiAssistantMessage,
    pub finish_reason: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ApiAssistantMessage {
    pub role: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub content: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tool_calls: Option<Vec<ApiToolCall>>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ApiUsage {
    pub prompt_tokens: u32,
    pub completion_tokens: u32,
    pub total_tokens: u32,
}

// ============================================================================
// Client Implementation
// ============================================================================

pub struct OpenAIClient {
    client: Client,
    config: ClientConfig,
}

impl OpenAIClient {
    pub fn new(config: ClientConfig) -> Self {
        let client = Client::builder()
            .timeout(Duration::from_secs(config.timeout_secs))
            .build()
            .expect("Failed to create HTTP client");

        Self { client, config }
    }

    /// Convert internal messages to API format
    fn messages_to_api(&self, messages: &[Message]) -> Vec<ApiMessage> {
        messages.iter().map(|m| match m {
            Message::System(s) => ApiMessage::System { content: s.content.clone() },
            Message::User(u) => ApiMessage::User { content: u.content.clone() },
            Message::Assistant(a) => {
                let tool_calls = if a.tool_calls.is_empty() {
                    None
                } else {
                    Some(a.tool_calls.iter().map(|tc| ApiToolCall {
                        id: tc.id.clone(),
                        call_type: "function".to_string(),
                        function: ApiFunctionCall {
                            name: tc.name.clone(),
                            arguments: tc.arguments.to_string(),
                        },
                    }).collect())
                };
                ApiMessage::Assistant {
                    content: a.content.clone(),
                    tool_calls,
                }
            }
            Message::ToolResult(t) => ApiMessage::Tool {
                content: t.content.clone(),
                tool_call_id: t.tool_call_id.clone(),
            },
        }).collect()
    }

    /// Convert tool definitions to API format
    fn tools_to_api(&self, tools: &[ToolDefinition]) -> Vec<ApiToolDefinition> {
        tools.iter().map(|t| ApiToolDefinition {
            tool_type: "function".to_string(),
            function: ApiFunctionDef {
                name: t.name.clone(),
                description: t.description.clone(),
                parameters: serde_json::to_value(&t.parameters).unwrap_or_default(),
            },
        }).collect()
    }

    /// Normalize the API URL to always end with /chat/completions
    fn normalize_api_url(base_url: &str) -> String {
        let url = base_url.trim_end_matches('/');
        
        // Already ends with /chat/completions
        if url.ends_with("/chat/completions") {
            return url.to_string();
        }
        
        // Ends with /v1 or similar version path - append /chat/completions
        if url.ends_with("/v1") || url.ends_with("/v2") || url.ends_with("/v3") || url.ends_with("/v4") {
            return format!("{}/chat/completions", url);
        }
        
        // Check if it's a base URL like https://api.openai.com - append /v1/chat/completions
        // But if it already has a path like /api/paas/v4, just append /chat/completions
        if url.contains("/v1/") || url.contains("/v2/") || url.contains("/v3/") || url.contains("/v4/") {
            // Has version in path but doesn't end with it, append /chat/completions
            return format!("{}/chat/completions", url);
        }
        
        // Default: assume it needs /v1/chat/completions
        format!("{}/v1/chat/completions", url)
    }

    /// Check if a model is a GPT-5 variant (uses max_completion_tokens instead of max_tokens)
    fn is_gpt5_model(model: &str) -> bool {
        let model_lower = model.to_lowercase();
        model_lower.contains("gpt-5") || model_lower.contains("gpt5")
    }

    /// Make a chat completion request
    pub async fn chat_completion(
        &self,
        messages: &[Message],
        tools: Option<&[ToolDefinition]>,
        settings: &ModelSettings,
    ) -> Result<(AssistantMessage, RequestUsage), ClientError> {
        let url = Self::normalize_api_url(&self.config.api_base_url);

        // GPT-5 models have restrictions: no max_tokens (use max_completion_tokens), no custom temperature
        let is_gpt5 = Self::is_gpt5_model(&self.config.model);
        
        let (max_tokens, max_completion_tokens) = if is_gpt5 {
            // GPT-5 models use max_completion_tokens
            (None, settings.max_tokens)
        } else {
            // Other models use max_tokens
            (settings.max_tokens, None)
        };

        // GPT-5 models only support temperature=1 (default), so don't send it
        let temperature = if is_gpt5 { None } else { settings.temperature };

        let request = ChatCompletionRequest {
            model: self.config.model.clone(),
            messages: self.messages_to_api(messages),
            temperature,
            max_tokens,
            max_completion_tokens,
            stream: Some(false),
            tools: tools.map(|t| self.tools_to_api(t)),
        };

        let mut req_builder = self.client
            .post(&url)
            .header("Content-Type", "application/json")
            .json(&request);

        if let Some(key) = &self.config.api_key {
            req_builder = req_builder.header("Authorization", format!("Bearer {}", key));
        }

        let response = req_builder
            .send()
            .await
            .map_err(|e| {
                // Categorize connection errors without logging to console
                if e.is_connect() || e.is_timeout() {
                    ClientError::ConnectionFailed
                } else {
                    ClientError::ConnectionFailed
                }
            })?;

        let status = response.status();

        if !status.is_success() {
            let status_code = status.as_u16();
            let error_text = response.text().await.unwrap_or_default();
            
            // Categorize HTTP errors
            return Err(match status_code {
                401 | 403 => ClientError::Unauthorized,
                404 => ClientError::NotFound,
                429 => ClientError::RateLimited,
                500..=599 => {
                    // Check for quota exceeded in error body
                    if error_text.to_lowercase().contains("quota") {
                        ClientError::QuotaExceeded(error_text)
                    } else {
                        ClientError::ServerError(status_code)
                    }
                }
                _ => {
                    // Check for quota exceeded in other responses
                    if error_text.to_lowercase().contains("quota") {
                        ClientError::QuotaExceeded(error_text)
                    } else {
                        ClientError::ApiError(status_code, error_text)
                    }
                }
            });
        }

        let response: ChatCompletionResponse = response
            .json()
            .await
            .map_err(|e| ClientError::ParseError(e.to_string()))?;

        let choice = response.choices.into_iter().next()
            .ok_or_else(|| ClientError::ParseError("No choices in response".to_string()))?;

        let tool_calls: Vec<ToolCall> = choice.message.tool_calls
            .unwrap_or_default()
            .into_iter()
            .map(|tc| {
                let args: serde_json::Value = serde_json::from_str(&tc.function.arguments)
                    .unwrap_or(serde_json::Value::Object(serde_json::Map::new()));
                ToolCall {
                    id: tc.id,
                    name: tc.function.name,
                    arguments: args,
                }
            })
            .collect();

        let assistant_message = AssistantMessage {
            content: choice.message.content,
            tool_calls,
            timestamp: chrono::Utc::now(),
        };

        let usage = response.usage.map(|u| RequestUsage {
            input_tokens: u.prompt_tokens,
            output_tokens: u.completion_tokens,
        }).unwrap_or_default();

        Ok((assistant_message, usage))
    }

    /// Make a chat completion request with cancellation support
    /// This version checks the cancel flag periodically during the request
    pub async fn chat_completion_cancellable(
        &self,
        messages: &[Message],
        tools: Option<&[ToolDefinition]>,
        settings: &ModelSettings,
        cancel_flag: Option<Arc<AtomicBool>>,
    ) -> Result<(AssistantMessage, RequestUsage), ClientError> {
        // If no cancel flag, just use the regular method
        let cancel_flag = match cancel_flag {
            Some(flag) => flag,
            None => return self.chat_completion(messages, tools, settings).await,
        };

        // Check cancellation before starting
        if cancel_flag.load(Ordering::SeqCst) {
            return Err(ClientError::Cancelled);
        }

        let url = Self::normalize_api_url(&self.config.api_base_url);

        let is_gpt5 = Self::is_gpt5_model(&self.config.model);
        
        let (max_tokens, max_completion_tokens) = if is_gpt5 {
            (None, settings.max_tokens)
        } else {
            (settings.max_tokens, None)
        };

        let temperature = if is_gpt5 { None } else { settings.temperature };

        let request = ChatCompletionRequest {
            model: self.config.model.clone(),
            messages: self.messages_to_api(messages),
            temperature,
            max_tokens,
            max_completion_tokens,
            stream: Some(false),
            tools: tools.map(|t| self.tools_to_api(t)),
        };

        let mut req_builder = self.client
            .post(&url)
            .header("Content-Type", "application/json")
            .json(&request);

        if let Some(key) = &self.config.api_key {
            req_builder = req_builder.header("Authorization", format!("Bearer {}", key));
        }

        // Use tokio::select! to race the HTTP request against cancellation checks
        let http_future = req_builder.send();
        
        // Check cancellation every 100ms while waiting for the request
        let response = tokio::select! {
            biased;
            
            result = http_future => {
                result.map_err(|e| {
                    if e.is_connect() || e.is_timeout() {
                        ClientError::ConnectionFailed
                    } else {
                        ClientError::ConnectionFailed
                    }
                })?
            }
            _ = Self::wait_for_cancellation(cancel_flag.clone()) => {
                return Err(ClientError::Cancelled);
            }
        };

        // Check cancellation after response received but before processing
        if cancel_flag.load(Ordering::SeqCst) {
            return Err(ClientError::Cancelled);
        }

        let status = response.status();

        if !status.is_success() {
            let status_code = status.as_u16();
            let error_text = response.text().await.unwrap_or_default();
            
            return Err(match status_code {
                401 | 403 => ClientError::Unauthorized,
                404 => ClientError::NotFound,
                429 => ClientError::RateLimited,
                500..=599 => {
                    if error_text.to_lowercase().contains("quota") {
                        ClientError::QuotaExceeded(error_text)
                    } else {
                        ClientError::ServerError(status_code)
                    }
                }
                _ => {
                    if error_text.to_lowercase().contains("quota") {
                        ClientError::QuotaExceeded(error_text)
                    } else {
                        ClientError::ApiError(status_code, error_text)
                    }
                }
            });
        }

        let response: ChatCompletionResponse = response
            .json()
            .await
            .map_err(|e| ClientError::ParseError(e.to_string()))?;

        let choice = response.choices.into_iter().next()
            .ok_or_else(|| ClientError::ParseError("No choices in response".to_string()))?;

        let tool_calls: Vec<ToolCall> = choice.message.tool_calls
            .unwrap_or_default()
            .into_iter()
            .map(|tc| {
                let args: serde_json::Value = serde_json::from_str(&tc.function.arguments)
                    .unwrap_or(serde_json::Value::Object(serde_json::Map::new()));
                ToolCall {
                    id: tc.id,
                    name: tc.function.name,
                    arguments: args,
                }
            })
            .collect();

        let assistant_message = AssistantMessage {
            content: choice.message.content,
            tool_calls,
            timestamp: chrono::Utc::now(),
        };

        let usage = response.usage.map(|u| RequestUsage {
            input_tokens: u.prompt_tokens,
            output_tokens: u.completion_tokens,
        }).unwrap_or_default();

        Ok((assistant_message, usage))
    }

    /// Helper that waits until the cancel flag is set
    async fn wait_for_cancellation(cancel_flag: Arc<AtomicBool>) {
        loop {
            if cancel_flag.load(Ordering::SeqCst) {
                return;
            }
            tokio::time::sleep(Duration::from_millis(50)).await;
        }
    }

    pub fn config(&self) -> &ClientConfig {
        &self.config
    }
}

#[derive(Debug, Clone)]
pub enum ClientError {
    /// Connection failed (network unreachable, DNS failure, connection refused)
    ConnectionFailed,
    /// Server returned 429 Too Many Requests
    RateLimited,
    /// Server returned 404 Not Found
    NotFound,
    /// Server returned 5xx error
    ServerError(u16),
    /// Server returned 401/403 (authentication issues)
    Unauthorized,
    /// Quota exceeded (extracted from response body)
    QuotaExceeded(String),
    /// Other API errors
    ApiError(u16, String),
    /// Failed to parse response
    ParseError(String),
    /// Request was cancelled by user
    Cancelled,
}

impl std::fmt::Display for ClientError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            ClientError::ConnectionFailed => write!(f, "connection_failed"),
            ClientError::RateLimited => write!(f, "rate_limit_exceeded"),
            ClientError::NotFound => write!(f, "api_not_found"),
            ClientError::ServerError(code) => write!(f, "server_error_{}", code),
            ClientError::Unauthorized => write!(f, "unauthorized"),
            ClientError::QuotaExceeded(msg) => write!(f, "quota_exceeded: {}", msg),
            ClientError::ApiError(code, msg) => write!(f, "api_error_{}: {}", code, msg),
            ClientError::ParseError(s) => write!(f, "parse_error: {}", s),
            ClientError::Cancelled => write!(f, "cancelled"),
        }
    }
}

impl std::error::Error for ClientError {}
