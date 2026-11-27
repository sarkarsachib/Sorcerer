//! Sorcerer Search - VOID SEARCH API implementation
//!
//! This module provides the raw, uncensored search API layer.

pub mod api;
pub mod handlers;
pub mod research_graph;

pub use api::SearchApi;
pub use handlers::{AuthContext, Request, Response, SearchHandlers, USER_ID_HEADER};
pub use research_graph::{GraphEdge, GraphNode, RelationType, ResearchGraph};
