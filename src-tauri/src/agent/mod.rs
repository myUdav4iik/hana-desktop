//! Agent module - AI agent system for terminal automation
//! 
//! This module provides a PydanticAI-inspired agent system that can:
//! - Execute commands in terminals
//! - Use OpenAI-compatible APIs
//! - Support custom tools
//! - Stream responses

pub mod types;
pub mod tools;
pub mod client;
pub mod executor;
pub mod terminal_tools;
pub mod output_optimizer;

pub use types::*;
pub use tools::{Tool, ToolRegistry, ToolContext, ToolError, ToolResult};
pub use client::{OpenAIClient, ClientConfig};
pub use executor::{Agent, AgentConfig};
