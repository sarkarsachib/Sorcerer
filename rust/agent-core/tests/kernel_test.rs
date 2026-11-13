use sorcerer_agent_core::{AgentId, AgentKernel, AgentMessage, MessageType, TaskState};
use sorcerer_core::AgentType;

#[tokio::test]
async fn test_kernel_register_agent() {
    let kernel = AgentKernel::new();
    let id = kernel
        .register_agent("scout-1", AgentType::Scout, vec!["search".to_string()])
        .await;
    assert_eq!(kernel.agent_count().await, 1);

    let agent = kernel.get_agent(&id).await;
    assert!(agent.is_some());
    assert_eq!(agent.unwrap().name, "scout-1");
}

#[tokio::test]
async fn test_kernel_find_by_type() {
    let kernel = AgentKernel::new();
    kernel
        .register_agent("scout-1", AgentType::Scout, vec![])
        .await;
    kernel
        .register_agent("analyst-1", AgentType::Analyst, vec![])
        .await;

    let scouts = kernel.find_agents_by_type(&AgentType::Scout).await;
    assert_eq!(scouts.len(), 1);
    assert_eq!(scouts[0].name, "scout-1");
}

#[tokio::test]
async fn test_kernel_find_by_capability() {
    let kernel = AgentKernel::new();
    kernel
        .register_agent(
            "agent-1",
            AgentType::Scout,
            vec!["search".to_string(), "crawl".to_string()],
        )
        .await;
    kernel
        .register_agent("agent-2", AgentType::Analyst, vec!["analyze".to_string()])
        .await;

    let searchers = kernel.find_agents_by_capability("search").await;
    assert_eq!(searchers.len(), 1);
}

#[tokio::test]
async fn test_kernel_create_task() {
    let kernel = AgentKernel::new();
    let task_id = kernel.create_task("Research Rust browser engines").await;
    assert!(!task_id.is_empty());

    let state = kernel.get_task_state(&task_id).await;
    assert!(state.is_some());
    assert_eq!(state.unwrap().goal, "Research Rust browser engines");
}

#[tokio::test]
async fn test_kernel_task_status() {
    let kernel = AgentKernel::new();
    let task_id = kernel.create_task("Test task").await;

    kernel
        .update_task_status(&task_id, sorcerer_agent_core::TaskStatus::Running)
        .await;
    let state = kernel.get_task_state(&task_id).await.unwrap();
    assert_eq!(state.status, sorcerer_agent_core::TaskStatus::Running);
}

#[tokio::test]
async fn test_kernel_messaging() {
    let kernel = AgentKernel::new();
    let sender = AgentId::from_name("sender");
    let receiver = AgentId::from_name("receiver");

    let msg = AgentMessage::new(
        sender.clone(),
        Some(receiver.clone()),
        MessageType::StatusUpdate {
            task_id: "task-1".to_string(),
            progress: 0.5,
            message: "Half done".to_string(),
        },
    );
    kernel.send_message(msg).await;

    let msgs = kernel.get_messages(&receiver).await;
    assert_eq!(msgs.len(), 1);
}

#[tokio::test]
async fn test_kernel_deregister() {
    let kernel = AgentKernel::new();
    let id = kernel
        .register_agent("temp-agent", AgentType::Scout, vec![])
        .await;
    assert_eq!(kernel.agent_count().await, 1);

    let removed = kernel.deregister_agent(&id).await;
    assert!(removed);
    assert_eq!(kernel.agent_count().await, 0);
}

#[tokio::test]
async fn test_kernel_start_stop() {
    let kernel = AgentKernel::new();
    assert!(!kernel.is_running().await);

    kernel.start().await;
    assert!(kernel.is_running().await);

    kernel.stop().await;
    assert!(!kernel.is_running().await);
}

#[test]
fn test_task_state_goals() {
    let mut state = TaskState::new("Test goal");
    let goal_id = state.add_goal("Sub-goal 1");
    state.add_goal("Sub-goal 2");

    assert_eq!(state.goals.len(), 2);
    assert_eq!(state.completion_percentage(), 0.0);

    state.complete_goal(&goal_id);
    assert_eq!(state.completion_percentage(), 50.0);
}

#[test]
fn test_task_state_evidence() {
    use sorcerer_agent_core::Evidence;
    let mut state = TaskState::new("Research task");
    let evidence = Evidence::new("Found important fact")
        .with_source("https://example.com")
        .with_confidence(0.9);
    state.add_evidence(evidence);

    assert_eq!(state.evidence.len(), 1);
    assert_eq!(state.evidence[0].confidence, 0.9);
}

#[test]
fn test_task_state_checkpoint() {
    let mut state = TaskState::new("Test");
    state.record_execution("action1", "result1", true);
    let checkpoint_id = state.checkpoint();

    assert!(!checkpoint_id.is_empty());
    assert_eq!(state.checkpoints.len(), 1);
    assert_eq!(state.step_count, 1);
}
