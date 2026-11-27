//! Tests for multi-agent coordination.

use sorcerer_agent_core::coordination::{
    AgentCoordinator, CoordinatorConfig, Plan, Stage, StageOutcome,
};
use sorcerer_agent_core::task_state::{TaskState, TaskStatus};
use sorcerer_agent_core::{AnalystAgent, ScoutAgent, VerifierAgent};
use sorcerer_core::{Agent, AgentError, AgentResult, AgentType, ExecutionStatus, Memory, Task};
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::Arc;

fn scout_pool() -> Vec<Box<dyn Agent>> {
    let index = Arc::new(tokio::sync::Mutex::new(sorcerer_core::MemoryIndex::new()));
    vec![
        Box::new(ScoutAgent::new("scout-1", index)),
        Box::new(AnalystAgent::new("analyst-1")),
        Box::new(VerifierAgent::new("verifier-1")),
    ]
}

/// Agent that always fails, counting attempts.
struct FailingAgent {
    name: String,
    attempts: Arc<AtomicU32>,
}

#[async_trait::async_trait]
impl Agent for FailingAgent {
    fn name(&self) -> &str {
        &self.name
    }

    fn agent_type(&self) -> AgentType {
        AgentType::Scout
    }

    async fn execute(&mut self, _task: Task) -> Result<AgentResult, AgentError> {
        self.attempts.fetch_add(1, Ordering::SeqCst);
        Err(AgentError::ExecutionFailed("boom".to_string()))
    }

    fn memory(&self) -> &Memory {
        static MEMORY: std::sync::OnceLock<Memory> = std::sync::OnceLock::new();
        MEMORY.get_or_init(Memory::new)
    }
}

#[test]
fn plan_orders_stages_by_dependency() {
    let plan = Plan::new(
        "ordered",
        vec![
            Stage::new("verify", AgentType::Verifier, "v").after(["analyze"]),
            Stage::new("analyze", AgentType::Analyst, "a").after(["discover"]),
            Stage::new("discover", AgentType::Scout, "d"),
        ],
    );

    let order: Vec<&str> = plan
        .execution_order()
        .expect("plan should be acyclic")
        .iter()
        .map(|s| s.id.as_str())
        .collect();
    assert_eq!(order, vec!["discover", "analyze", "verify"]);
}

#[test]
fn plan_detects_cycles_and_unknown_dependencies() {
    let cyclic = Plan::new(
        "cyclic",
        vec![
            Stage::new("a", AgentType::Scout, "x").after(["b"]),
            Stage::new("b", AgentType::Analyst, "y").after(["a"]),
        ],
    );
    assert!(cyclic.execution_order().unwrap_err().contains("cycle"));

    let dangling = Plan::new(
        "dangling",
        vec![Stage::new("a", AgentType::Scout, "x").after(["ghost"])],
    );
    assert!(dangling
        .execution_order()
        .unwrap_err()
        .contains("unknown stage"));
}

#[tokio::test]
async fn research_plan_runs_every_stage_in_order() {
    let mut coordinator = AgentCoordinator::with_agents(scout_pool());
    assert_eq!(coordinator.pool_size(), 3);
    assert_eq!(coordinator.available_types().len(), 3);

    let plan = AgentCoordinator::research_plan("research rust runtimes");
    let mut state = TaskState::new("research rust runtimes");
    let report = coordinator.execute(&plan, &mut state).await;

    assert!(report.success, "failures: {:?}", report.failures());
    let ids: Vec<&str> = report.stages.iter().map(|s| s.stage_id.as_str()).collect();
    assert_eq!(ids, vec!["discover", "analyze", "verify"]);
    assert!(report.stages.iter().all(|s| s.attempts == 1));
    assert!(report.mean_confidence() > 0.0);
    assert_eq!(report.task_id, state.id);
    assert_eq!(state.status, TaskStatus::Completed);
    assert_eq!(state.history.len(), 3);
}

#[tokio::test]
async fn missing_agent_type_fails_the_stage() {
    let index = Arc::new(tokio::sync::Mutex::new(sorcerer_core::MemoryIndex::new()));
    let mut coordinator =
        AgentCoordinator::with_agents(vec![Box::new(ScoutAgent::new("scout-only", index))]);

    let plan = Plan::new(
        "needs-analyst",
        vec![Stage::new("analyze", AgentType::Analyst, "x")],
    );
    let mut state = TaskState::new("needs analyst");
    let report = coordinator.execute(&plan, &mut state).await;

    assert!(!report.success);
    let failure: &StageOutcome = &report.stages[0];
    assert_eq!(failure.attempts, 0);
    assert!(failure
        .error
        .as_deref()
        .unwrap()
        .contains("no agent available"));
    assert!(matches!(state.status, TaskStatus::Failed(_)));
}

#[tokio::test]
async fn failing_stage_is_retried_then_aborts_plan() {
    let attempts = Arc::new(AtomicU32::new(0));
    let mut coordinator = AgentCoordinator::new(
        vec![Box::new(FailingAgent {
            name: "always-fails".to_string(),
            attempts: attempts.clone(),
        })],
        CoordinatorConfig {
            max_retries: 2,
            fail_fast: true,
        },
    );

    let plan = Plan::new(
        "retry",
        vec![
            Stage::new("first", AgentType::Scout, "a"),
            Stage::new("second", AgentType::Analyst, "b").after(["first"]),
        ],
    );
    let mut state = TaskState::new("retry plan");
    let report = coordinator.execute(&plan, &mut state).await;

    assert!(!report.success);
    assert_eq!(attempts.load(Ordering::SeqCst), 3, "1 try + 2 retries");
    assert_eq!(report.stages[0].attempts, 3);
    assert_eq!(report.stages.len(), 2);
    assert_eq!(
        report.stages[1].error.as_deref(),
        Some("dependency failed"),
        "dependent stage should be skipped"
    );
}

#[tokio::test]
async fn cyclic_plan_fails_without_running_agents() {
    let mut coordinator = AgentCoordinator::with_agents(scout_pool());
    let plan = Plan::new(
        "cyclic",
        vec![
            Stage::new("a", AgentType::Scout, "x").after(["b"]),
            Stage::new("b", AgentType::Analyst, "y").after(["a"]),
        ],
    );
    let mut state = TaskState::new("cyclic");
    let report = coordinator.execute(&plan, &mut state).await;

    assert!(!report.success);
    assert!(report.stages.is_empty());
    match &state.status {
        TaskStatus::Failed(message) => assert!(message.contains("cycle")),
        other => panic!("expected Failed, got {other:?}"),
    }
}

#[tokio::test]
async fn successful_stage_reports_agent_and_output() {
    let mut coordinator = AgentCoordinator::with_agents(scout_pool());
    let plan = Plan::new(
        "single",
        vec![Stage::new("analyze", AgentType::Analyst, "analyze async")],
    );
    let mut state = TaskState::new("single stage");
    let report = coordinator.execute(&plan, &mut state).await;

    assert!(report.success);
    let stage = &report.stages[0];
    assert_eq!(stage.agent_name, "analyst-1");
    assert!(!stage.output.is_null());
    assert!(matches!(stage.confidence, c if (0.0..=1.0).contains(&c)));
}

#[tokio::test]
async fn agent_result_status_is_respected() {
    struct NonSuccessAgent;

    #[async_trait::async_trait]
    impl Agent for NonSuccessAgent {
        fn name(&self) -> &str {
            "non-success"
        }
        fn agent_type(&self) -> AgentType {
            AgentType::Verifier
        }
        async fn execute(&mut self, task: Task) -> Result<AgentResult, AgentError> {
            Ok(AgentResult {
                task_id: task.id,
                status: ExecutionStatus::Failed("nope".to_string()),
                output: serde_json::Value::Null,
                confidence: 0.1,
                execution_time_ms: 0,
            })
        }
        fn memory(&self) -> &Memory {
            static MEMORY: std::sync::OnceLock<Memory> = std::sync::OnceLock::new();
            MEMORY.get_or_init(Memory::new)
        }
    }

    let mut coordinator = AgentCoordinator::new(
        vec![Box::new(NonSuccessAgent)],
        CoordinatorConfig {
            max_retries: 0,
            fail_fast: true,
        },
    );
    let plan = Plan::new(
        "non-success",
        vec![Stage::new("verify", AgentType::Verifier, "x")],
    );
    let mut state = TaskState::new("non success");
    let report = coordinator.execute(&plan, &mut state).await;

    assert!(!report.success);
    assert!(report.stages[0]
        .error
        .as_deref()
        .unwrap()
        .contains("Failed"));
}
