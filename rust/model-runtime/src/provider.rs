//! Model provider abstraction

use crate::types::{ModelError, ModelRequest, ModelResponse};
use async_trait::async_trait;

/// Trait for model providers (OpenAI, Anthropic, local, mock, etc.)
#[async_trait]
pub trait ModelProvider: Send + Sync {
    /// Provider name
    fn name(&self) -> &str;

    /// List supported model IDs
    fn supported_models(&self) -> Vec<String>;

    /// Generate a completion
    async fn complete(&self, request: &ModelRequest) -> Result<ModelResponse, ModelError>;

    /// Check if a model is supported
    fn supports_model(&self, model: &str) -> bool {
        self.supported_models().iter().any(|m| m == model)
    }
}
