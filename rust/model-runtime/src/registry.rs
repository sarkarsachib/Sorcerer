//! Model registry: manages providers and models

use std::collections::HashMap;
use std::sync::Arc;
use tokio::sync::RwLock;

use crate::provider::ModelProvider;
use crate::types::{ModelError, ModelRequest, ModelResponse};

/// Registry of model providers
pub struct ModelRegistry {
    providers: Arc<RwLock<HashMap<String, Arc<dyn ModelProvider>>>>,
}

impl ModelRegistry {
    pub fn new() -> Self {
        Self {
            providers: Arc::new(RwLock::new(HashMap::new())),
        }
    }

    /// Register a provider
    pub async fn register(&self, provider: Arc<dyn ModelProvider>) {
        self.providers
            .write()
            .await
            .insert(provider.name().to_string(), provider);
    }

    /// Get a provider by name
    pub async fn get_provider(&self, name: &str) -> Option<Arc<dyn ModelProvider>> {
        self.providers.read().await.get(name).cloned()
    }

    /// List provider names
    pub async fn list_providers(&self) -> Vec<String> {
        self.providers.read().await.keys().cloned().collect()
    }

    /// Find provider that supports a model
    pub async fn find_provider_for_model(&self, model: &str) -> Option<Arc<dyn ModelProvider>> {
        let providers = self.providers.read().await;
        for provider in providers.values() {
            if provider.supports_model(model) {
                return Some(provider.clone());
            }
        }
        None
    }

    /// Complete a request, routing to appropriate provider
    pub async fn complete(&self, request: &ModelRequest) -> Result<ModelResponse, ModelError> {
        let provider = self
            .find_provider_for_model(&request.model)
            .await
            .ok_or_else(|| ModelError::ModelNotFound(request.model.clone()))?;
        provider.complete(request).await
    }
}

impl Default for ModelRegistry {
    fn default() -> Self {
        Self::new()
    }
}

/// Clone support for registry
impl Clone for ModelRegistry {
    fn clone(&self) -> Self {
        Self {
            providers: self.providers.clone(),
        }
    }
}
