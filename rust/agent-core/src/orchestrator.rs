//! Agent orchestrator: task decomposition and coordination

use crate::kernel::AgentKernel;
use crate::task_state::TaskStatus;
use sorcerer_core::AgentType;
use std::sync::Arc;

/// Orchestrates multi-agent task execution
pub struct AgentOrchestrator {
    kernel: Arc<AgentKernel>,
}

impl AgentOrchestrator {
    pub fn new(kernel: Arc<AgentKernel>) -> Self {
        Self { kernel }
    }

    /// Decompose a high-level goal into sub-tasks and assign to agents
    pub async fn execute_goal(&self, goal: &str) -> String {
        let task_id = self.kernel.create_task(goal).await;
        self.kernel
            .update_task_status(&task_id, TaskStatus::Running)
            .await;

        // Decompose into sub-goals
        let sub_goals = self.decompose(goal);

        // Register default agents if none exist
        if self.kernel.agent_count().await == 0 {
            self.kernel
                .register_agent(
                    "scout-1",
                    AgentType::Scout,
                    vec!["search".to_string(), "crawl".to_string()],
                )
                .await;
            self.kernel
                .register_agent("analyst-1", AgentType::Analyst, vec!["analyze".to_string()])
                .await;
            self.kernel
                .register_agent(
                    "verifier-1",
                    AgentType::Verifier,
                    vec!["verify".to_string()],
                )
                .await;
        }

        // Create sub-goals in task state
        for sg in &sub_goals {
            self.kernel.add_task_goal(&task_id, sg).await;
        }

        // Record execution
        self.kernel
            .update_task_status(&task_id, TaskStatus::Completed)
            .await;

        task_id
    }

    /// Simple rule-based task decomposition
    fn decompose(&self, goal: &str) -> Vec<String> {
        let mut sub_goals = Vec::new();
        let lower = goal.to_lowercase();

        if lower.contains("search") || lower.contains("find") || lower.contains("research") {
            sub_goals.push("Discover relevant sources".to_string());
        }
        if lower.contains("analyze") || lower.contains("compare") {
            sub_goals.push("Analyze findings".to_string());
        }
        if lower.contains("verify") || lower.contains("check") {
            sub_goals.push("Verify claims".to_string());
        }
        if sub_goals.is_empty() {
            sub_goals.push(format!("Execute: {}", goal));
        }
        sub_goals
    }

    /// Get kernel reference
    pub fn kernel(&self) -> &Arc<AgentKernel> {
        &self.kernel
    }
}
