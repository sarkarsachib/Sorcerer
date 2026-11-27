//! Multi-agent coordination.
//!
//! [`AgentCoordinator`] runs a plan of [`Stage`]s over a pool of agents. Each
//! stage targets an [`AgentType`], may depend on earlier stages, and is
//! dispatched to the first idle agent of that type. Failed stages are retried
//! up to [`CoordinatorConfig::max_retries`] times before the plan is aborted,
//! and every stage outcome is recorded on the shared [`TaskState`].

use std::collections::HashMap;
use std::sync::Arc;
use std::time::Instant;

use sorcerer_core::{Agent, AgentResult, AgentType, ExecutionStatus, Task};

use crate::task_state::{TaskState, TaskStatus};

/// A single unit of work in a coordination plan.
#[derive(Debug, Clone)]
pub struct Stage {
    /// Stage identifier, unique within a plan
    pub id: String,
    /// Agent type that should execute the stage
    pub agent_type: AgentType,
    /// Query handed to the agent
    pub query: String,
    /// Stages that must complete before this one runs
    pub depends_on: Vec<String>,
}

impl Stage {
    /// Create a stage with no dependencies.
    pub fn new(id: impl Into<String>, agent_type: AgentType, query: impl Into<String>) -> Self {
        Self {
            id: id.into(),
            agent_type,
            query: query.into(),
            depends_on: Vec::new(),
        }
    }

    /// Declare dependencies on other stages.
    pub fn after(mut self, dependencies: impl IntoIterator<Item = impl Into<String>>) -> Self {
        self.depends_on = dependencies.into_iter().map(Into::into).collect();
        self
    }
}

/// A named sequence of stages executed in dependency order.
#[derive(Debug, Clone)]
pub struct Plan {
    /// Plan name, used for reporting
    pub name: String,
    /// Stages in the plan
    pub stages: Vec<Stage>,
}

impl Plan {
    /// Create a plan from its stages.
    pub fn new(name: impl Into<String>, stages: Vec<Stage>) -> Self {
        Self {
            name: name.into(),
            stages,
        }
    }

    /// Order stages so that dependencies always come first.
    ///
    /// Returns an error naming the offending stage when the graph has a cycle
    /// or refers to an unknown dependency.
    pub fn execution_order(&self) -> Result<Vec<&Stage>, String> {
        let mut remaining: Vec<&Stage> = self.stages.iter().collect();
        let mut done: Vec<String> = Vec::new();
        let mut ordered: Vec<&Stage> = Vec::new();

        for stage in &self.stages {
            for dep in &stage.depends_on {
                if !self.stages.iter().any(|s| &s.id == dep) {
                    return Err(format!(
                        "stage '{}' depends on unknown stage '{dep}'",
                        stage.id
                    ));
                }
            }
        }

        while !remaining.is_empty() {
            let ready: Vec<&Stage> = remaining
                .iter()
                .copied()
                .filter(|s| s.depends_on.iter().all(|d| done.contains(d)))
                .collect();

            if ready.is_empty() {
                let stuck: Vec<&str> = remaining.iter().map(|s| s.id.as_str()).collect();
                return Err(format!("dependency cycle among stages: {stuck:?}"));
            }

            for stage in ready {
                done.push(stage.id.clone());
                ordered.push(stage);
                remaining.retain(|s| s.id != stage.id);
            }
        }

        Ok(ordered)
    }
}

/// Result of executing a single stage.
#[derive(Debug, Clone)]
pub struct StageOutcome {
    /// Stage that ran
    pub stage_id: String,
    /// Agent that executed it
    pub agent_name: String,
    /// Number of attempts made
    pub attempts: u32,
    /// Whether the stage ultimately succeeded
    pub success: bool,
    /// Output produced by the agent
    pub output: serde_json::Value,
    /// Confidence reported by the agent
    pub confidence: f32,
    /// Failure message when the stage failed
    pub error: Option<String>,
}

/// Aggregate result of a coordination plan.
#[derive(Debug, Clone)]
pub struct CoordinationReport {
    /// Task the plan ran under
    pub task_id: String,
    /// Plan name
    pub plan_name: String,
    /// Per-stage outcomes in execution order
    pub stages: Vec<StageOutcome>,
    /// Whether every stage succeeded
    pub success: bool,
    /// Wall-clock duration of the plan
    pub duration_ms: u64,
}

impl CoordinationReport {
    /// Stages that failed, if any.
    pub fn failures(&self) -> Vec<&StageOutcome> {
        self.stages.iter().filter(|s| !s.success).collect()
    }

    /// Mean confidence across successful stages.
    pub fn mean_confidence(&self) -> f32 {
        let successful: Vec<&StageOutcome> = self.stages.iter().filter(|s| s.success).collect();
        if successful.is_empty() {
            return 0.0;
        }
        successful.iter().map(|s| s.confidence).sum::<f32>() / successful.len() as f32
    }
}

/// Coordination tuning knobs.
#[derive(Debug, Clone)]
pub struct CoordinatorConfig {
    /// How many times a failing stage is retried
    pub max_retries: u32,
    /// Stop the plan on the first unrecoverable stage failure
    pub fail_fast: bool,
}

impl Default for CoordinatorConfig {
    fn default() -> Self {
        Self {
            max_retries: 1,
            fail_fast: true,
        }
    }
}

/// Coordinates a plan across a pool of agents.
pub struct AgentCoordinator {
    agents: Vec<Box<dyn Agent>>,
    config: CoordinatorConfig,
}

impl AgentCoordinator {
    /// Build a coordinator over a pool of agents.
    pub fn new(agents: Vec<Box<dyn Agent>>, config: CoordinatorConfig) -> Self {
        Self { agents, config }
    }

    /// Build a coordinator with default settings.
    pub fn with_agents(agents: Vec<Box<dyn Agent>>) -> Self {
        Self::new(agents, CoordinatorConfig::default())
    }

    /// Number of agents in the pool.
    pub fn pool_size(&self) -> usize {
        self.agents.len()
    }

    /// Agent types available in the pool.
    pub fn available_types(&self) -> Vec<AgentType> {
        let mut types: Vec<AgentType> = Vec::new();
        for agent in &self.agents {
            let t = agent.agent_type();
            if !types.contains(&t) {
                types.push(t);
            }
        }
        types
    }

    fn agent_for(&mut self, agent_type: &AgentType) -> Option<usize> {
        self.agents
            .iter()
            .position(|agent| agent.agent_type() == *agent_type)
    }

    /// Execute a plan against the pool, recording progress on `state`.
    pub async fn execute(&mut self, plan: &Plan, state: &mut TaskState) -> CoordinationReport {
        let started = Instant::now();
        state.status = TaskStatus::Running;
        state.updated_at = chrono::Utc::now();

        let order = match plan.execution_order() {
            Ok(order) => order,
            Err(error) => {
                state.status = TaskStatus::Failed(error.clone());
                state.record_execution("plan", &error, false);
                return CoordinationReport {
                    task_id: state.id.clone(),
                    plan_name: plan.name.clone(),
                    stages: Vec::new(),
                    success: false,
                    duration_ms: started.elapsed().as_millis() as u64,
                };
            }
        };

        let mut outcomes: Vec<StageOutcome> = Vec::new();
        let mut failed: HashMap<String, ()> = HashMap::new();
        let mut aborted = false;

        for stage in order {
            if stage.depends_on.iter().any(|d| failed.contains_key(d)) {
                failed.insert(stage.id.clone(), ());
                outcomes.push(StageOutcome {
                    stage_id: stage.id.clone(),
                    agent_name: String::new(),
                    attempts: 0,
                    success: false,
                    output: serde_json::Value::Null,
                    confidence: 0.0,
                    error: Some("dependency failed".to_string()),
                });
                continue;
            }

            if aborted {
                continue;
            }

            let outcome = self.run_stage(stage, state).await;
            let success = outcome.success;
            let stage_id = outcome.stage_id.clone();
            let summary = if success {
                "completed".to_string()
            } else {
                outcome
                    .error
                    .clone()
                    .unwrap_or_else(|| "failed".to_string())
            };
            state.record_execution(&stage_id, &summary, success);
            outcomes.push(outcome);

            if !success {
                failed.insert(stage_id, ());
                if self.config.fail_fast {
                    aborted = true;
                }
            }
        }

        let success = !outcomes.is_empty() && outcomes.iter().all(|o| o.success);
        state.status = if success {
            TaskStatus::Completed
        } else {
            TaskStatus::Failed("coordination plan did not complete".to_string())
        };
        state.updated_at = chrono::Utc::now();

        CoordinationReport {
            task_id: state.id.clone(),
            plan_name: plan.name.clone(),
            stages: outcomes,
            success,
            duration_ms: started.elapsed().as_millis() as u64,
        }
    }

    async fn run_stage(&mut self, stage: &Stage, _state: &mut TaskState) -> StageOutcome {
        let Some(index) = self.agent_for(&stage.agent_type) else {
            return StageOutcome {
                stage_id: stage.id.clone(),
                agent_name: String::new(),
                attempts: 0,
                success: false,
                output: serde_json::Value::Null,
                confidence: 0.0,
                error: Some(format!(
                    "no agent available for type {:?}",
                    stage.agent_type
                )),
            };
        };

        let agent_name = self.agents[index].name().to_string();
        let mut attempts = 0;
        let mut last_error = None;
        let mut last_output = serde_json::Value::Null;
        let mut last_confidence = 0.0;

        while attempts <= self.config.max_retries {
            attempts += 1;
            let task = Task::new(stage.query.clone());
            let result: Result<AgentResult, _> = self.agents[index].execute(task).await;

            match result {
                Ok(result) => {
                    let succeeded = matches!(result.status, ExecutionStatus::Success);
                    last_output = result.output;
                    last_confidence = result.confidence;
                    if succeeded {
                        return StageOutcome {
                            stage_id: stage.id.clone(),
                            agent_name,
                            attempts,
                            success: true,
                            output: last_output,
                            confidence: last_confidence,
                            error: None,
                        };
                    }
                    last_error = Some(format!("agent reported status {:?}", result.status));
                }
                Err(error) => last_error = Some(error.to_string()),
            }
        }

        StageOutcome {
            stage_id: stage.id.clone(),
            agent_name,
            attempts,
            success: false,
            output: last_output,
            confidence: last_confidence,
            error: last_error,
        }
    }

    /// Build the default research plan used for search goals.
    pub fn research_plan(goal: &str) -> Plan {
        Plan::new(
            "research",
            vec![
                Stage::new("discover", AgentType::Scout, goal),
                Stage::new("analyze", AgentType::Analyst, goal).after(["discover"]),
                Stage::new("verify", AgentType::Verifier, goal).after(["analyze"]),
            ],
        )
    }
}

/// Convenience wrapper so callers can keep an `Arc` pool.
pub type SharedCoordinator = Arc<AgentCoordinator>;
