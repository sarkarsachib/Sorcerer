//! Mock model provider for testing and offline use

use crate::provider::ModelProvider;
use crate::types::{ModelError, ModelRequest, ModelResponse, TokenUsage};
use async_trait::async_trait;

/// A mock provider that returns canned responses
pub struct MockProvider {
    name: String,
    models: Vec<String>,
    response_template: String,
}

impl MockProvider {
    pub fn new(name: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            models: vec!["mock-model".to_string()],
            response_template: "Mock response".to_string(),
        }
    }

    pub fn with_models(mut self, models: Vec<String>) -> Self {
        self.models = models;
        self
    }

    pub fn with_response(mut self, response: impl Into<String>) -> Self {
        self.response_template = response.into();
        self
    }
}

#[async_trait]
impl ModelProvider for MockProvider {
    fn name(&self) -> &str {
        &self.name
    }

    fn supported_models(&self) -> Vec<String> {
        self.models.clone()
    }

    async fn complete(&self, request: &ModelRequest) -> Result<ModelResponse, ModelError> {
        // Echo back a simple response based on the last user message
        let last_user = request
            .messages
            .iter()
            .rev()
            .find(|m| m.role == "user")
            .map(|m| m.content.clone())
            .unwrap_or_default();

        let content = if self.response_template != "Mock response" {
            self.response_template.clone()
        } else {
            format!("Mock analysis of: {}", last_user)
        };

        let completion_tokens = content.len() / 4;
        let total_tokens = (last_user.len() + content.len()) / 4;

        Ok(ModelResponse {
            content,
            model: request.model.clone(),
            usage: TokenUsage {
                prompt_tokens: last_user.len() / 4,
                completion_tokens,
                total_tokens,
            },
            finish_reason: "stop".to_string(),
        })
    }
}
