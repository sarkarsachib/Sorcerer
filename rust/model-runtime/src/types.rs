//! Model runtime types: requests, responses, configs, errors

use serde::{Deserialize, Serialize};

/// Configuration for a model
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ModelConfig {
    /// Human-readable name
    pub name: String,
    /// Provider name (e.g. "openai", "anthropic", "mock")
    pub provider: String,
    /// Model identifier (e.g. "gpt-4", "claude-3")
    pub model_id: String,
    /// Maximum tokens to generate
    pub max_tokens: usize,
    /// Sampling temperature (0.0 - 2.0)
    pub temperature: f32,
}

impl Default for ModelConfig {
    fn default() -> Self {
        Self {
            name: "default".to_string(),
            provider: "mock".to_string(),
            model_id: "mock-model".to_string(),
            max_tokens: 1024,
            temperature: 0.7,
        }
    }
}

/// A message in a model conversation
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ModelMessage {
    pub role: String,
    pub content: String,
}

impl ModelMessage {
    pub fn system(content: impl Into<String>) -> Self {
        Self {
            role: "system".to_string(),
            content: content.into(),
        }
    }

    pub fn user(content: impl Into<String>) -> Self {
        Self {
            role: "user".to_string(),
            content: content.into(),
        }
    }

    pub fn assistant(content: impl Into<String>) -> Self {
        Self {
            role: "assistant".to_string(),
            content: content.into(),
        }
    }
}

/// A request to a model provider
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ModelRequest {
    pub messages: Vec<ModelMessage>,
    pub model: String,
    pub max_tokens: usize,
    pub temperature: f32,
}

impl ModelRequest {
    pub fn new(messages: Vec<ModelMessage>, model: impl Into<String>) -> Self {
        Self {
            messages,
            model: model.into(),
            max_tokens: 1024,
            temperature: 0.7,
        }
    }

    pub fn with_max_tokens(mut self, max_tokens: usize) -> Self {
        self.max_tokens = max_tokens;
        self
    }

    pub fn with_temperature(mut self, temperature: f32) -> Self {
        self.temperature = temperature;
        self
    }
}

/// Token usage statistics
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct TokenUsage {
    pub prompt_tokens: usize,
    pub completion_tokens: usize,
    pub total_tokens: usize,
}

/// A response from a model provider
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ModelResponse {
    pub content: String,
    pub model: String,
    pub usage: TokenUsage,
    pub finish_reason: String,
}

/// Errors from model runtime
#[derive(Debug, Clone)]
pub enum ModelError {
    ProviderNotFound(String),
    ModelNotFound(String),
    RequestFailed(String),
    InvalidRequest(String),
    RateLimited,
    Timeout,
}

impl std::fmt::Display for ModelError {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        match self {
            ModelError::ProviderNotFound(p) => write!(f, "Provider not found: {}", p),
            ModelError::ModelNotFound(m) => write!(f, "Model not found: {}", m),
            ModelError::RequestFailed(msg) => write!(f, "Request failed: {}", msg),
            ModelError::InvalidRequest(msg) => write!(f, "Invalid request: {}", msg),
            ModelError::RateLimited => write!(f, "Rate limited"),
            ModelError::Timeout => write!(f, "Request timeout"),
        }
    }
}

impl std::error::Error for ModelError {}
