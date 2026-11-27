//! Sorcerer Core - Core abstractions for the agentic search OS
//!
//! This library provides the foundational types and traits for Sorcerer's
//! multi-layered architecture including agents, indices, queries, and results.

pub mod agent;
pub mod arcana;
pub mod config;
pub mod error;
pub mod index;
pub mod memory_index;
pub mod permissions;
pub mod query;
pub mod result;
pub mod vector;

pub use agent::{Agent, AgentError, AgentResult, AgentType, ExecutionStatus, Memory, Task};

pub use arcana::{
    repetition_ratio, ArcanaRanker, ArcanaScore, Penalty, RankConfig, RankSignals, RankWeights,
};

pub use config::{
    AgentsConfig, ApiConfig, CrawlerConfig, DatabaseConfig, IndexingConfig, SorcererConfig,
    SystemConfig,
};

pub use error::{Result, SorcererError};

pub use index::{
    Document, Entity, IndexError, IndexStore, Metadata, SearchQuery as IndexSearchQuery,
    SearchResult as IndexSearchResult,
};

pub use memory_index::MemoryIndex;
pub use permissions::{Permission, PermissionManager, PermissionRequest, RiskLevel, SandboxPolicy};

pub use query::{QueryAction, QueryConstraints, QueryMode, SearchQuery};

pub use result::{QueryResult, SearchResult};

pub use vector::{cosine_similarity, similarity_to_score};
