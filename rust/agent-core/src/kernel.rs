//! Agent kernel - manages agent lifecycle, execution, and coordination
//!
//! The kernel is the central authority for agent management. It handles:
//! - Agent registration and deregistration
//! - Task scheduling and dispatch
//! - Message routing between agents
//! - Execution monitoring and recovery
//! - Resource allocation

use crate::message::{AgentId, AgentMessage};
use crate::task_state::{TaskState, TaskStatus};
use sorcerer_core::AgentType;
use std::collections::HashMap;
use std::sync::Arc;
use tokio::sync::RwLock;

/// Status of an agent in the kernel
#[derive(Debug, Clone, PartialEq)]
pub enum AgentStatus {
    Idle,
    Running,
    Paused,
    Stopped,
    Failed(String),
}

/// Metadata about a registered agent
#[derive(Debug, Clone)]
pub struct AgentRegistration {
    pub id: AgentId,
    pub name: String,
    pub agent_type: AgentType,
    pub status: AgentStatus,
    pub capabilities: Vec<String>,
    pub created_at: chrono::DateTime<chrono::Utc>,
}

/// The agent kernel manages all agents and task execution
pub struct AgentKernel {
    agents: Arc<RwLock<HashMap<AgentId, AgentRegistration>>>,
    task_states: Arc<RwLock<HashMap<String, TaskState>>>,
    message_queue: Arc<RwLock<Vec<AgentMessage>>>,
    running: Arc<RwLock<bool>>,
}

impl AgentKernel {
    pub fn new() -> Self {
        Self {
            agents: Arc::new(RwLock::new(HashMap::new())),
            task_states: Arc::new(RwLock::new(HashMap::new())),
            message_queue: Arc::new(RwLock::new(Vec::new())),
            running: Arc::new(RwLock::new(false)),
        }
    }

    /// Register a new agent
    pub async fn register_agent(
        &self,
        name: &str,
        agent_type: AgentType,
        capabilities: Vec<String>,
    ) -> AgentId {
        let id = AgentId::new(name);
        let registration = AgentRegistration {
            id: id.clone(),
            name: name.to_string(),
            agent_type,
            status: AgentStatus::Idle,
            capabilities,
            created_at: chrono::Utc::now(),
        };
        self.agents.write().await.insert(id.clone(), registration);
        id
    }

    /// Deregister an agent
    pub async fn deregister_agent(&self, id: &AgentId) -> bool {
        self.agents.write().await.remove(id).is_some()
    }

    /// Get agent registration
    pub async fn get_agent(&self, id: &AgentId) -> Option<AgentRegistration> {
        self.agents.read().await.get(id).cloned()
    }

    /// List all registered agents
    pub async fn list_agents(&self) -> Vec<AgentRegistration> {
        self.agents.read().await.values().cloned().collect()
    }

    /// Find agents by type
    pub async fn find_agents_by_type(&self, agent_type: &AgentType) -> Vec<AgentRegistration> {
        self.agents
            .read()
            .await
            .values()
            .filter(|a| a.agent_type == *agent_type)
            .cloned()
            .collect()
    }

    /// Find agents by capability
    pub async fn find_agents_by_capability(&self, capability: &str) -> Vec<AgentRegistration> {
        self.agents
            .read()
            .await
            .values()
            .filter(|a| a.capabilities.iter().any(|c| c == capability))
            .cloned()
            .collect()
    }

    /// Create a new task
    pub async fn create_task(&self, goal: &str) -> String {
        let state = TaskState::new(goal);
        let id = state.id.clone();
        self.task_states.write().await.insert(id.clone(), state);
        id
    }

    /// Get task state
    pub async fn get_task_state(&self, task_id: &str) -> Option<TaskState> {
        self.task_states.read().await.get(task_id).cloned()
    }

    /// Update task status
    pub async fn update_task_status(&self, task_id: &str, status: TaskStatus) {
        if let Some(state) = self.task_states.write().await.get_mut(task_id) {
            state.status = status;
            state.updated_at = chrono::Utc::now();
        }
    }

    /// Add a sub-goal to a task
    pub async fn add_task_goal(&self, task_id: &str, description: &str) -> Option<String> {
        let mut states = self.task_states.write().await;
        if let Some(state) = states.get_mut(task_id) {
            let id = state.add_goal(description);
            Some(id)
        } else {
            None
        }
    }

    /// Record an execution step on a task
    pub async fn record_task_execution(
        &self,
        task_id: &str,
        action: &str,
        result: &str,
        success: bool,
    ) {
        if let Some(state) = self.task_states.write().await.get_mut(task_id) {
            state.record_execution(action, result, success);
        }
    }

    /// Send a message between agents
    pub async fn send_message(&self, message: AgentMessage) {
        self.message_queue.write().await.push(message);
    }

    /// Get pending messages for an agent
    pub async fn get_messages(&self, agent_id: &AgentId) -> Vec<AgentMessage> {
        let queue = self.message_queue.read().await;
        queue
            .iter()
            .filter(|m| m.to.as_ref() == Some(agent_id) || m.to.is_none())
            .cloned()
            .collect()
    }

    /// Get high-priority messages first
    pub async fn get_priority_messages(&self, agent_id: &AgentId) -> Vec<AgentMessage> {
        let mut msgs = self.get_messages(agent_id).await;
        msgs.sort_by_key(|a| std::cmp::Reverse(a.priority));
        msgs
    }

    /// Start the kernel
    pub async fn start(&self) {
        *self.running.write().await = true;
    }

    /// Stop the kernel
    pub async fn stop(&self) {
        *self.running.write().await = false;
    }

    /// Check if kernel is running
    pub async fn is_running(&self) -> bool {
        *self.running.read().await
    }

    /// Get number of registered agents
    pub async fn agent_count(&self) -> usize {
        self.agents.read().await.len()
    }

    /// Get number of active tasks
    pub async fn task_count(&self) -> usize {
        self.task_states.read().await.len()
    }
}

impl Default for AgentKernel {
    fn default() -> Self {
        Self::new()
    }
}
