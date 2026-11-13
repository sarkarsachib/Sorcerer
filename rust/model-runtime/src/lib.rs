//! Sorcerer Model Runtime - Native AI model provider abstraction
//!
//! Provides model provider traits, registry, and routing for LLM inference.

pub mod mock;
pub mod provider;
pub mod registry;
pub mod router;
pub mod types;

pub use mock::MockProvider;
pub use provider::ModelProvider;
pub use registry::ModelRegistry;
pub use router::ModelRouter;
pub use types::{ModelConfig, ModelError, ModelMessage, ModelRequest, ModelResponse, TokenUsage};
