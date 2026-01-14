//! Agent executor - the main agent run loop
//! 
//! Similar to PydanticAI's Agent class, handles the conversation loop,
//! tool execution, and message management.

use super::client::{ClientError, OpenAIClient, ClientConfig};
use super::tools::{Tool, ToolContext, ToolError, ToolRegistry};
use super::types::*;
use super::output_optimizer::optimize_message_history;
use serde::{Deserialize, Serialize};
use std::sync::Arc;
use tokio::sync::mpsc;
use uuid::Uuid;

/// Number of recent messages to keep untruncated
/// Number of recent messages to keep un-truncated in conversation history
/// This represents ~3 user/assistant exchanges, which is usually enough context
const KEEP_RECENT_MESSAGES: usize = 6;

/// Configuration for an agent
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AgentConfig {
    /// System prompt / instructions for the agent
    pub system_prompt: String,
    /// Model settings
    pub model_settings: ModelSettings,
    /// Usage limits
    pub usage_limits: UsageLimits,
}

impl Default for AgentConfig {
    fn default() -> Self {
        Self {
            system_prompt: String::new(),
            model_settings: ModelSettings::default(),
            usage_limits: UsageLimits::default(),
        }
    }
}

/// The main Agent struct that orchestrates conversations with tool use
pub struct Agent {
    client: OpenAIClient,
    config: AgentConfig,
    tools: ToolRegistry,
}

impl Agent {
    pub fn new(client_config: ClientConfig, agent_config: AgentConfig) -> Self {
        Self {
            client: OpenAIClient::new(client_config),
            config: agent_config,
            tools: ToolRegistry::new(),
        }
    }

    /// Get mutable access to the tool registry
    pub fn tools_mut(&mut self) -> &mut ToolRegistry {
        &mut self.tools
    }

    /// Register a tool with the agent
    pub fn register_tool<T: Tool + 'static>(&mut self, tool: T) {
        self.tools.register(tool);
    }

    /// Register multiple tools
    pub fn register_tools<T: Tool + 'static>(&mut self, tools: Vec<T>) {
        for tool in tools {
            self.tools.register(tool);
        }
    }

    /// Run the agent with a user prompt (synchronous, non-streaming)
    pub async fn run(
        &self,
        user_prompt: &str,
        ctx: &ToolContext,
        message_history: Option<Vec<Message>>,
    ) -> AgentRunResult {
        let run_id = Uuid::new_v4().to_string();
        let mut usage = RunUsage::default();
        let mut messages = message_history.unwrap_or_default();

        // Add system prompt if not already present
        if messages.is_empty() || !matches!(messages.first(), Some(Message::System(_))) {
            if !self.config.system_prompt.is_empty() {
                messages.insert(0, Message::system(&self.config.system_prompt));
            }
        }

        // Add user message
        messages.push(Message::user(user_prompt));

        // Get tool definitions
        let tool_defs = self.tools.definitions();
        let tools_option = if tool_defs.is_empty() { None } else { Some(tool_defs.as_slice()) };

        // Main agent loop
        loop {
            // Check usage limits
            if let Some(error) = self.config.usage_limits.check_exceeded(&usage) {
                return AgentRunResult {
                    output: String::new(),
                    messages,
                    usage,
                    run_id,
                    success: false,
                    error: Some(error),
                };
            }

            // Make API request
            let (assistant_msg, req_usage) = match self.client.chat_completion(
                &messages,
                tools_option,
                &self.config.model_settings,
            ).await {
                Ok(result) => result,
                Err(e) => {
                    return AgentRunResult {
                        output: String::new(),
                        messages,
                        usage,
                        run_id,
                        success: false,
                        error: Some(e.to_string()),
                    };
                }
            };

            usage.add_request(&req_usage);

            // Check if there are tool calls
            if assistant_msg.tool_calls.is_empty() {
                // No tool calls, we have a final response
                let output = assistant_msg.content.clone().unwrap_or_default();
                messages.push(Message::Assistant(assistant_msg));
                
                return AgentRunResult {
                    output,
                    messages,
                    usage,
                    run_id,
                    success: true,
                    error: None,
                };
            }

            // Process tool calls
            let tool_calls = assistant_msg.tool_calls.clone();
            messages.push(Message::Assistant(assistant_msg));

            for tool_call in tool_calls {
                usage.add_tool_call();

                let result = self.tools.execute(&tool_call, ctx).await;
                
                match result {
                    Ok(output) => {
                        messages.push(Message::tool_result(&tool_call.id, output));
                    }
                    Err(e) => {
                        messages.push(Message::tool_error(&tool_call.id, e.to_string()));
                    }
                }
            }
        }
    }

    /// Run the agent with streaming events
    pub async fn run_stream(
        &self,
        user_prompt: &str,
        ctx: &ToolContext,
        message_history: Option<Vec<Message>>,
        event_tx: mpsc::Sender<AgentStreamEvent>,
    ) -> AgentRunResult {
        let run_id = Uuid::new_v4().to_string();
        let mut usage = RunUsage::default();
        let mut messages = message_history.unwrap_or_default();

        // Send run start event
        let _ = event_tx.send(AgentStreamEvent::RunStart { run_id: run_id.clone() }).await;

        // Add system prompt if not already present
        if messages.is_empty() || !matches!(messages.first(), Some(Message::System(_))) {
            if !self.config.system_prompt.is_empty() {
                messages.insert(0, Message::system(&self.config.system_prompt));
            }
        }

        // Add user message
        messages.push(Message::user(user_prompt));

        // Get tool definitions
        let tool_defs = self.tools.definitions();
        let tools_option = if tool_defs.is_empty() { None } else { Some(tool_defs.as_slice()) };

        // Main agent loop
        loop {
            // Check if run has been cancelled
            if let Some(cancel_flag) = &ctx.cancel_flag {
                if cancel_flag.load(std::sync::atomic::Ordering::SeqCst) {
                    let error = "Run cancelled by user".to_string();
                    let _ = event_tx.send(AgentStreamEvent::RunError { run_id: run_id.clone(), error: error.clone() }).await;
                    return AgentRunResult {
                        output: String::new(),
                        messages,
                        usage,
                        run_id,
                        success: false,
                        error: Some(error),
                    };
                }
            }
            
            // Optimize message history to reduce token usage
            // This truncates old tool results while keeping recent messages intact
            optimize_message_history(&mut messages, KEEP_RECENT_MESSAGES);
            
            // Check usage limits
            if let Some(error) = self.config.usage_limits.check_exceeded(&usage) {
                let _ = event_tx.send(AgentStreamEvent::RunError { run_id: run_id.clone(), error: error.clone() }).await;
                return AgentRunResult {
                    output: String::new(),
                    messages,
                    usage,
                    run_id,
                    success: false,
                    error: Some(error),
                };
            }

            // Make API request with cancellation support
            let (assistant_msg, req_usage) = match self.client.chat_completion_cancellable(
                &messages,
                tools_option,
                &self.config.model_settings,
                ctx.cancel_flag.clone(),
            ).await {
                Ok(result) => result,
                Err(e) => {
                    let error = e.to_string();
                    // Handle cancellation specifically
                    if matches!(e, super::client::ClientError::Cancelled) {
                        let error = "Run cancelled by user".to_string();
                        let _ = event_tx.send(AgentStreamEvent::RunError { run_id: run_id.clone(), error: error.clone() }).await;
                        return AgentRunResult {
                            output: String::new(),
                            messages,
                            usage,
                            run_id,
                            success: false,
                            error: Some(error),
                        };
                    }
                    let _ = event_tx.send(AgentStreamEvent::RunError { run_id: run_id.clone(), error: error.clone() }).await;
                    return AgentRunResult {
                        output: String::new(),
                        messages,
                        usage,
                        run_id,
                        success: false,
                        error: Some(error),
                    };
                }
            };

            usage.add_request(&req_usage);

            // Send text delta if there's content
            if let Some(content) = &assistant_msg.content {
                let _ = event_tx.send(AgentStreamEvent::TextDelta { delta: content.clone() }).await;
            }

            // Check if there are tool calls
            if assistant_msg.tool_calls.is_empty() {
                let output = assistant_msg.content.clone().unwrap_or_default();
                messages.push(Message::Assistant(assistant_msg));
                
                let _ = event_tx.send(AgentStreamEvent::RunComplete {
                    run_id: run_id.clone(),
                    output: output.clone(),
                    usage: usage.clone(),
                }).await;

                return AgentRunResult {
                    output,
                    messages,
                    usage,
                    run_id,
                    success: true,
                    error: None,
                };
            }

            // Process tool calls
            let tool_calls = assistant_msg.tool_calls.clone();
            messages.push(Message::Assistant(assistant_msg));

            for tool_call in tool_calls {
                // Check for cancellation BEFORE each tool execution
                if let Some(cancel_flag) = &ctx.cancel_flag {
                    if cancel_flag.load(std::sync::atomic::Ordering::SeqCst) {
                        let error = "Run cancelled by user".to_string();
                        let _ = event_tx.send(AgentStreamEvent::RunError { run_id: run_id.clone(), error: error.clone() }).await;
                        return AgentRunResult {
                            output: String::new(),
                            messages,
                            usage,
                            run_id,
                            success: false,
                            error: Some(error),
                        };
                    }
                }

                usage.add_tool_call();

                // Send tool call start event
                let _ = event_tx.send(AgentStreamEvent::ToolCallStart {
                    tool_call_id: tool_call.id.clone(),
                    tool_name: tool_call.name.clone(),
                }).await;

                // Send tool call complete event
                let _ = event_tx.send(AgentStreamEvent::ToolCallComplete {
                    tool_call_id: tool_call.id.clone(),
                    tool_name: tool_call.name.clone(),
                    arguments: tool_call.arguments.clone(),
                }).await;

                // Check cancellation one more time right before execution
                if let Some(cancel_flag) = &ctx.cancel_flag {
                    if cancel_flag.load(std::sync::atomic::Ordering::SeqCst) {
                        let error = "Run cancelled by user".to_string();
                        let _ = event_tx.send(AgentStreamEvent::ToolResult {
                            tool_call_id: tool_call.id.clone(),
                            result: error.clone(),
                            is_error: true,
                        }).await;
                        let _ = event_tx.send(AgentStreamEvent::RunError { run_id: run_id.clone(), error: error.clone() }).await;
                        return AgentRunResult {
                            output: String::new(),
                            messages,
                            usage,
                            run_id,
                            success: false,
                            error: Some(error),
                        };
                    }
                }

                let result = self.tools.execute(&tool_call, ctx).await;
                
                // Check for cancellation AFTER tool execution
                if let Some(cancel_flag) = &ctx.cancel_flag {
                    if cancel_flag.load(std::sync::atomic::Ordering::SeqCst) {
                        let error = "Run cancelled by user".to_string();
                        let _ = event_tx.send(AgentStreamEvent::RunError { run_id: run_id.clone(), error: error.clone() }).await;
                        return AgentRunResult {
                            output: String::new(),
                            messages,
                            usage,
                            run_id,
                            success: false,
                            error: Some(error),
                        };
                    }
                }
                
                match result {
                    Ok(output) => {
                        let _ = event_tx.send(AgentStreamEvent::ToolResult {
                            tool_call_id: tool_call.id.clone(),
                            result: output.clone(),
                            is_error: false,
                        }).await;
                        messages.push(Message::tool_result(&tool_call.id, output));
                    }
                    Err(e) => {
                        // If cancelled, don't continue with more tool calls
                        let error = e.to_string();
                        if error.contains("Cancelled") {
                            let _ = event_tx.send(AgentStreamEvent::RunError { run_id: run_id.clone(), error: error.clone() }).await;
                            return AgentRunResult {
                                output: String::new(),
                                messages,
                                usage,
                                run_id,
                                success: false,
                                error: Some(error),
                            };
                        }
                        let _ = event_tx.send(AgentStreamEvent::ToolResult {
                            tool_call_id: tool_call.id.clone(),
                            result: error.clone(),
                            is_error: true,
                        }).await;
                        messages.push(Message::tool_error(&tool_call.id, error));
                    }
                }
            }
        }
    }

    pub fn config(&self) -> &AgentConfig {
        &self.config
    }

    pub fn tools(&self) -> &ToolRegistry {
        &self.tools
    }
}

/// Builder for creating agents with a fluent API
pub struct AgentBuilder {
    client_config: ClientConfig,
    system_prompt: String,
    model_settings: ModelSettings,
    usage_limits: UsageLimits,
    tools: Vec<Arc<dyn Tool>>,
}

impl AgentBuilder {
    pub fn new() -> Self {
        Self {
            client_config: ClientConfig::default(),
            system_prompt: String::new(),
            model_settings: ModelSettings::default(),
            usage_limits: UsageLimits::default(),
            tools: Vec::new(),
        }
    }

    /// Use Hana proxy with OAuth token
    pub fn with_hana_proxy(mut self, oauth_token: Option<String>, model: impl Into<String>) -> Self {
        self.client_config = ClientConfig::with_hana_proxy(oauth_token, model);
        self
    }

    pub fn with_openai(mut self, api_key: impl Into<String>) -> Self {
        self.client_config = ClientConfig::with_openai(api_key);
        self
    }

    pub fn with_custom_endpoint(
        mut self,
        api_base_url: impl Into<String>,
        api_key: Option<String>,
        model: impl Into<String>,
    ) -> Self {
        self.client_config = ClientConfig::with_custom(api_base_url, api_key, model);
        self
    }

    /// Set model (only effective for BYOK, ignored for Hana proxy)
    pub fn with_model(mut self, model: impl Into<String>) -> Self {
        self.client_config.model = model.into();
        self
    }

    pub fn with_system_prompt(mut self, prompt: impl Into<String>) -> Self {
        self.system_prompt = prompt.into();
        self
    }

    pub fn with_temperature(mut self, temp: f32) -> Self {
        self.model_settings.temperature = Some(temp);
        self
    }

    pub fn with_max_tokens(mut self, max: u32) -> Self {
        self.model_settings.max_tokens = Some(max);
        self
    }

    pub fn with_tool<T: Tool + 'static>(mut self, tool: T) -> Self {
        self.tools.push(Arc::new(tool));
        self
    }

    pub fn build(self) -> Agent {
        let agent_config = AgentConfig {
            system_prompt: self.system_prompt,
            model_settings: self.model_settings,
            usage_limits: self.usage_limits,
        };

        let mut agent = Agent::new(self.client_config, agent_config);
        
        for tool in self.tools {
            agent.tools.register_arc(tool);
        }

        agent
    }
}

impl Default for AgentBuilder {
    fn default() -> Self {
        Self::new()
    }
}
