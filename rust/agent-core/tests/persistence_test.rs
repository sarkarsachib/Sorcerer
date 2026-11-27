//! Tests for checkpoint persistence and crash recovery.

use sorcerer_agent_core::persistence::{CheckpointStore, PersistenceError};
use sorcerer_agent_core::task_state::{Evidence, TaskState, TaskStatus};

fn temp_store(name: &str) -> CheckpointStore {
    let dir = std::env::temp_dir().join(format!(
        "sorcerer-checkpoints-{name}-{}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&dir);
    CheckpointStore::new(&dir).expect("store should be created")
}

#[test]
fn save_and_load_round_trip() {
    let store = temp_store("round-trip");
    let mut state = TaskState::new("research rust async runtimes");
    state.add_goal("collect sources");
    state.record_execution("search", "found 3 results", true);

    let path = store.save(&state).expect("save should succeed");
    assert!(path.exists());
    assert!(store.exists(&state.id));

    let loaded = store.load(&state.id).expect("load should succeed");
    assert_eq!(loaded.goal, state.goal);
    assert_eq!(loaded.goals.len(), 1);
    assert_eq!(loaded.history.len(), 1);
    assert_eq!(loaded.history[0].action, "search");

    let _ = std::fs::remove_dir_all(store.root());
}

#[test]
fn recover_restores_latest_checkpoint_as_paused() {
    let store = temp_store("recover");
    let mut state = TaskState::new("compare databases");
    state.add_goal("gather benchmarks");
    state.record_execution("search", "found benchmarks", true);
    store.save_checkpoint(&mut state).expect("checkpoint one");

    state.add_evidence(Evidence::new("Postgres is durable").with_confidence(0.8));
    state.record_execution("read", "read doc", true);
    store.save_checkpoint(&mut state).expect("checkpoint two");

    let recovered = store.recover(&state.id).expect("recover should succeed");
    assert_eq!(recovered.id, state.id);
    assert_eq!(recovered.step_count, 2);
    assert_eq!(recovered.evidence.len(), 1);
    assert_eq!(recovered.history.len(), 2);
    assert_eq!(recovered.goals.len(), 1);
    assert!(matches!(recovered.status, TaskStatus::Paused(_)));
    assert_eq!(
        recovered.status,
        TaskStatus::Paused("recovered from checkpoint".into())
    );

    let _ = std::fs::remove_dir_all(store.root());
}

#[test]
fn recover_without_checkpoint_fails() {
    let store = temp_store("no-checkpoint");
    let state = TaskState::new("nothing persisted");
    store.save(&state).expect("save should succeed");

    match store.recover(&state.id) {
        Err(PersistenceError::NotFound(id)) => assert_eq!(id, state.id),
        other => panic!("expected NotFound, got {other:?}"),
    }

    let _ = std::fs::remove_dir_all(store.root());
}

#[test]
fn load_unknown_task_is_not_found() {
    let store = temp_store("unknown");
    match store.load("does-not-exist") {
        Err(PersistenceError::NotFound(id)) => assert_eq!(id, "does-not-exist"),
        other => panic!("expected NotFound, got {other:?}"),
    }
    let _ = std::fs::remove_dir_all(store.root());
}

#[test]
fn list_and_delete_tracked_tasks() {
    let store = temp_store("list-delete");
    let a = TaskState::new("task a");
    let b = TaskState::new("task b");
    store.save(&a).unwrap();
    store.save(&b).unwrap();

    let mut ids = store.list().unwrap();
    ids.sort();
    let mut expected = vec![a.id.clone(), b.id.clone()];
    expected.sort();
    assert_eq!(ids, expected);

    assert!(store.delete(&a.id).unwrap());
    assert!(!store.delete(&a.id).unwrap());
    assert!(!store.exists(&a.id));
    assert!(store.exists(&b.id));

    let _ = std::fs::remove_dir_all(store.root());
}

#[test]
fn hostile_task_ids_cannot_escape_store_directory() {
    let store = temp_store("sanitize");
    let mut state = TaskState::new("hostile id");
    state.id = "../../escape".to_string();
    let path = store.save(&state).expect("save should succeed");

    assert_eq!(path.parent(), Some(store.root()));
    assert!(path
        .file_name()
        .unwrap()
        .to_str()
        .unwrap()
        .contains("escape"));

    let _ = std::fs::remove_dir_all(store.root());
}

#[test]
fn persist_helper_writes_checkpoint() {
    let store = temp_store("persist-helper");
    let mut state = TaskState::new("helper");
    let checkpoint_id = state.persist(&store).expect("persist should succeed");

    assert!(state.checkpoints.iter().any(|c| c.id == checkpoint_id));
    let reloaded = store.load(&state.id).unwrap();
    assert_eq!(reloaded.checkpoints.len(), 1);

    let _ = std::fs::remove_dir_all(store.root());
}
