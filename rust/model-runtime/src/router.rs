//! Model router: routes requests to providers with fallback

use crate::registry::ModelRegistry;
use crate::types::{ModelError, ModelRequest, ModelResponse};

/// Routes model requests to the appropriate provider
pub struct ModelRouter {
    registry: ModelRegistry,
    default_model: String,
}

impl ModelRouter {
    pub fn new(registry: ModelRegistry, default_model: impl Into<String>) -> Self {
        Self {
            registry,
            default_model: default_model.into(),
        }
    }

    /// Route a request, using default model if none specified
    pub async fn route(&self, mut request: ModelRequest) -> Result<ModelResponse, ModelError> {
        if request.model.is_empty() {
            request.model = self.default_model.clone();
        }
        self.registry.complete(&request).await
    }

    /// Get the default model
    pub fn default_model(&self) -> &str {
        &self.default_model
    }

    /// Get registry reference
    pub fn registry(&self) -> &ModelRegistry {
        &self.registry
    }
}
