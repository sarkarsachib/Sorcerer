//! Shared task state (blackboard) for agent coordination
//!
//! The blackboard is a shared working information space that all agents
//! can read from and write to. It maintains the current state of a task
//! including goals, findings, evidence, and execution progress.

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use uuid::Uuid;

/// Status of a task in the system
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum TaskStatus {
    /// Task is queued but not started
    Pending,
    /// Task is currently being executed
    Running,
    /// Task completed successfully
    Completed,
    /// Task failed
    Failed(String),
    /// Task is paused waiting for input/approval
    Paused(String),
    /// Task was cancelled
    Cancelled,
}

/// A goal within a task
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Goal {
    pub id: String,
    pub description: String,
    pub priority: u8,
    pub completed: bool,
    pub created_at: DateTime<Utc>,
}

impl Goal {
    pub fn new(description: impl Into<String>) -> Self {
        Self {
            id: Uuid::new_v4().to_string(),
            description: description.into(),
            priority: 1,
            completed: false,
            created_at: Utc::now(),
        }
    }
}

/// Evidence collected during task execution
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Evidence {
    pub id: String,
    pub source_url: Option<String>,
    pub content: String,
    pub confidence: f32,
    pub timestamp: DateTime<Utc>,
    pub verified: bool,
}

impl Evidence {
    pub fn new(content: impl Into<String>) -> Self {
        Self {
            id: Uuid::new_v4().to_string(),
            source_url: None,
            content: content.into(),
            confidence: 0.5,
            timestamp: Utc::now(),
            verified: false,
        }
    }

    pub fn with_source(mut self, url: impl Into<String>) -> Self {
        self.source_url = Some(url.into());
        self
    }

    pub fn with_confidence(mut self, confidence: f32) -> Self {
        self.confidence = confidence.clamp(0.0, 1.0);
        self
    }
}

/// A claim extracted during research
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Claim {
    pub id: String,
    pub statement: String,
    pub evidence_ids: Vec<String>,
    pub confidence: f32,
    pub contradicted: bool,
}

impl Claim {
    pub fn new(statement: impl Into<String>) -> Self {
        Self {
            id: Uuid::new_v4().to_string(),
            statement: statement.into(),
            evidence_ids: Vec::new(),
            confidence: 0.5,
            contradicted: false,
        }
    }
}

/// Shared task state (blackboard)
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TaskState {
    /// Unique task ID
    pub id: String,
    /// User's original goal
    pub goal: String,
    /// Current status
    pub status: TaskStatus,
    /// Sub-goals
    pub goals: Vec<Goal>,
    /// Collected evidence
    pub evidence: Vec<Evidence>,
    /// Extracted claims
    pub claims: Vec<Claim>,
    /// Entities discovered
    pub entities: HashMap<String, String>,
    /// Key-value working memory
    pub working_memory: HashMap<String, serde_json::Value>,
    /// Execution history (action + result)
    pub history: Vec<ExecutionRecord>,
    /// Checkpoints for recovery
    pub checkpoints: Vec<Checkpoint>,
    /// When the task was created
    pub created_at: DateTime<Utc>,
    /// When the task was last updated
    pub updated_at: DateTime<Utc>,
    /// Number of steps taken
    pub step_count: u32,
    /// Maximum steps allowed
    pub max_steps: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ExecutionRecord {
    pub step: u32,
    pub action: String,
    pub result: String,
    pub success: bool,
    pub timestamp: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Checkpoint {
    pub id: String,
    pub step: u32,
    pub state_snapshot: serde_json::Value,
    pub timestamp: DateTime<Utc>,
}

impl TaskState {
    pub fn new(goal: impl Into<String>) -> Self {
        let now = Utc::now();
        Self {
            id: Uuid::new_v4().to_string(),
            goal: goal.into(),
            status: TaskStatus::Pending,
            goals: Vec::new(),
            evidence: Vec::new(),
            claims: Vec::new(),
            entities: HashMap::new(),
            working_memory: HashMap::new(),
            history: Vec::new(),
            checkpoints: Vec::new(),
            created_at: now,
            updated_at: now,
            step_count: 0,
            max_steps: 100,
        }
    }

    /// Add a sub-goal
    pub fn add_goal(&mut self, description: impl Into<String>) -> String {
        let goal = Goal::new(description);
        let id = goal.id.clone();
        self.goals.push(goal);
        self.updated_at = Utc::now();
        id
    }

    /// Mark a goal as completed
    pub fn complete_goal(&mut self, goal_id: &str) {
        if let Some(goal) = self.goals.iter_mut().find(|g| g.id == goal_id) {
            goal.completed = true;
        }
        self.updated_at = Utc::now();
    }

    /// Add evidence
    pub fn add_evidence(&mut self, evidence: Evidence) {
        self.evidence.push(evidence);
        self.updated_at = Utc::now();
    }

    /// Add a claim
    pub fn add_claim(&mut self, claim: Claim) {
        self.claims.push(claim);
        self.updated_at = Utc::now();
    }

    /// Record an execution step
    pub fn record_execution(
        &mut self,
        action: impl Into<String>,
        result: impl Into<String>,
        success: bool,
    ) {
        self.step_count += 1;
        self.history.push(ExecutionRecord {
            step: self.step_count,
            action: action.into(),
            result: result.into(),
            success,
            timestamp: Utc::now(),
        });
        self.updated_at = Utc::now();
    }

    /// Create a checkpoint
    pub fn checkpoint(&mut self) -> String {
        let checkpoint = Checkpoint {
            id: Uuid::new_v4().to_string(),
            step: self.step_count,
            state_snapshot: serde_json::to_value(&*self).unwrap_or_default(),
            timestamp: Utc::now(),
        };
        let id = checkpoint.id.clone();
        self.checkpoints.push(checkpoint);
        id
    }

    /// Check if max steps exceeded
    pub fn is_exhausted(&self) -> bool {
        self.step_count >= self.max_steps
    }

    /// Get completion percentage
    pub fn completion_percentage(&self) -> f32 {
        if self.goals.is_empty() {
            return 0.0;
        }
        let completed = self.goals.iter().filter(|g| g.completed).count();
        (completed as f32 / self.goals.len() as f32) * 100.0
    }
}
