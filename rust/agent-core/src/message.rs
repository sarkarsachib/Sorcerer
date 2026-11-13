//! Typed inter-agent messaging system
//!
//! Agents communicate through typed messages rather than uncontrolled
//! agent-to-agent conversations. All messages are serializable and
//! carry provenance information.

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

/// Unique identifier for an agent instance
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct AgentId(pub String);

impl AgentId {
    pub fn new(name: &str) -> Self {
        Self(format!("{}-{}", name, Uuid::new_v4()))
    }

    pub fn from_name(name: &str) -> Self {
        Self(name.to_string())
    }
}

impl std::fmt::Display for AgentId {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.0)
    }
}

/// Priority levels for messages
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum MessagePriority {
    Low = 0,
    Normal = 1,
    High = 2,
    Critical = 3,
}

/// Types of messages agents can exchange
#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum MessageType {
    /// Task assignment from orchestrator to agent
    TaskAssignment {
        task_id: String,
        description: String,
        constraints: serde_json::Value,
    },
    /// Result returned from agent
    TaskResult {
        task_id: String,
        status: String,
        output: serde_json::Value,
        confidence: f32,
    },
    /// Request for information from another agent
    InformationRequest {
        query: String,
        context: serde_json::Value,
    },
    /// Response to an information request
    InformationResponse {
        request_id: String,
        data: serde_json::Value,
    },
    /// Status update during task execution
    StatusUpdate {
        task_id: String,
        progress: f32,
        message: String,
    },
    /// Error notification
    Error {
        task_id: Option<String>,
        error: String,
        recoverable: bool,
    },
    /// Verification result
    VerificationResult {
        task_id: String,
        verified: bool,
        confidence: f32,
        issues: Vec<String>,
    },
    /// Permission request for sensitive action
    PermissionRequest {
        action: String,
        reason: String,
        risk_level: String,
    },
    /// Permission response
    PermissionResponse {
        request_id: String,
        granted: bool,
        conditions: Vec<String>,
    },
}

/// A typed message between agents
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AgentMessage {
    /// Unique message ID
    pub id: String,
    /// Sender agent
    pub from: AgentId,
    /// Recipient agent (None = broadcast)
    pub to: Option<AgentId>,
    /// Message type and payload
    pub message_type: MessageType,
    /// Priority
    pub priority: MessagePriority,
    /// When the message was created
    pub timestamp: DateTime<Utc>,
    /// Correlation ID for request/response pairing
    pub correlation_id: Option<String>,
    /// Parent message ID for threading
    pub parent_id: Option<String>,
}

impl AgentMessage {
    pub fn new(from: AgentId, to: Option<AgentId>, message_type: MessageType) -> Self {
        Self {
            id: Uuid::new_v4().to_string(),
            from,
            to,
            message_type,
            priority: MessagePriority::Normal,
            timestamp: Utc::now(),
            correlation_id: None,
            parent_id: None,
        }
    }

    pub fn with_priority(mut self, priority: MessagePriority) -> Self {
        self.priority = priority;
        self
    }

    pub fn with_correlation(mut self, id: String) -> Self {
        self.correlation_id = Some(id);
        self
    }
}

/// A message channel for agent communication
#[derive(Debug, Clone)]
pub struct MessageChannel {
    pub id: String,
    pub name: String,
}

impl MessageChannel {
    pub fn new(name: &str) -> Self {
        Self {
            id: Uuid::new_v4().to_string(),
            name: name.to_string(),
        }
    }
}
