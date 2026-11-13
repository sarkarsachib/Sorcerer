use sorcerer_agent_core::{AnalystAgent, ExecutorAgent, MemoryAgent, ScoutAgent, VerifierAgent};
use sorcerer_core::Agent;
use sorcerer_core::AgentType;
use std::sync::Arc;
use tokio::sync::Mutex;

#[tokio::test]
async fn test_scout_agent_executes() {
    let index = Arc::new(Mutex::new(sorcerer_core::MemoryIndex::new()));
    let mut scout = ScoutAgent::new("scout-1", index);
    assert_eq!(scout.agent_type(), AgentType::Scout);
    let task = sorcerer_core::Task::new("https://example.com");
    let result = scout.execute(task).await.unwrap();
    assert!(matches!(
        result.status,
        sorcerer_core::ExecutionStatus::Success
    ));
}

#[tokio::test]
async fn test_analyst_agent_executes() {
    let mut analyst = AnalystAgent::new("analyst-1");
    let task = sorcerer_core::Task::new("analyze rust");
    let result = analyst.execute(task).await.unwrap();
    assert!(matches!(
        result.status,
        sorcerer_core::ExecutionStatus::Success
    ));
}

#[tokio::test]
async fn test_verifier_agent() {
    let mut verifier = VerifierAgent::new("verifier-1");
    let task = sorcerer_core::Task::new("verify claim with https://example.com");
    let result = verifier.execute(task).await.unwrap();
    assert!(matches!(
        result.status,
        sorcerer_core::ExecutionStatus::Success
    ));
}

#[tokio::test]
async fn test_executor_agent() {
    let mut executor = ExecutorAgent::new("executor-1");
    let task = sorcerer_core::Task::new("do something");
    let result = executor.execute(task).await.unwrap();
    assert!(matches!(
        result.status,
        sorcerer_core::ExecutionStatus::Success
    ));
}

#[tokio::test]
async fn test_memory_agent() {
    let index = Arc::new(Mutex::new(sorcerer_core::MemoryIndex::new()));
    let mut memory = MemoryAgent::new("memory-1", index);
    let task = sorcerer_core::Task::new("remember this");
    let result = memory.execute(task).await.unwrap();
    assert!(matches!(
        result.status,
        sorcerer_core::ExecutionStatus::Success
    ));
}

#[tokio::test]
async fn test_orchestrator() {
    use sorcerer_agent_core::AgentOrchestrator;
    use std::sync::Arc;
    let kernel = Arc::new(sorcerer_agent_core::AgentKernel::new());
    let orch = AgentOrchestrator::new(kernel.clone());
    let task_id = orch.execute_goal("research rust browsers").await;
    assert!(!task_id.is_empty());
    let state = kernel.get_task_state(&task_id).await.unwrap();
    assert!(!state.goals.is_empty());
}
