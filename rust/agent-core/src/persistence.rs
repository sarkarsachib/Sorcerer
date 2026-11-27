//! Persistent memory and crash recovery for task state.
//!
//! [`CheckpointStore`] persists [`TaskState`] snapshots to a directory on disk
//! so that an interrupted task can be resumed instead of restarted. Each task
//! is stored as a single JSON file named after its task id, and recovery reads
//! the newest checkpoint inside that file.

use std::fs;
use std::path::{Path, PathBuf};

use serde_json::Value;

use crate::task_state::{Checkpoint, TaskState, TaskStatus};

/// Errors produced while persisting or restoring task state.
#[derive(Debug, thiserror::Error)]
pub enum PersistenceError {
    /// Underlying filesystem failure
    #[error("io error: {0}")]
    Io(#[from] std::io::Error),

    /// The stored state could not be encoded or decoded
    #[error("serialization error: {0}")]
    Serialization(#[from] serde_json::Error),

    /// No checkpoint exists for the requested task
    #[error("no checkpoint found for task: {0}")]
    NotFound(String),

    /// The stored state contained no usable checkpoint snapshot
    #[error("checkpoint {0} has no restorable snapshot")]
    UnusableCheckpoint(String),
}

/// Result alias for persistence operations.
pub type Result<T> = std::result::Result<T, PersistenceError>;

/// Directory-backed store for task state checkpoints.
#[derive(Debug, Clone)]
pub struct CheckpointStore {
    root: PathBuf,
}

impl CheckpointStore {
    /// Create a store rooted at `root`, creating the directory if needed.
    pub fn new(root: impl Into<PathBuf>) -> Result<Self> {
        let root = root.into();
        fs::create_dir_all(&root)?;
        Ok(Self { root })
    }

    /// The directory backing this store.
    pub fn root(&self) -> &Path {
        &self.root
    }

    fn path_for(&self, task_id: &str) -> PathBuf {
        // Task ids are UUIDs, but sanitize defensively so a hostile id cannot
        // escape the store directory.
        let safe: String = task_id
            .chars()
            .map(|c| {
                if c.is_ascii_alphanumeric() || c == '-' || c == '_' {
                    c
                } else {
                    '_'
                }
            })
            .collect();
        self.root.join(format!("{safe}.json"))
    }

    /// Persist the current state of a task.
    pub fn save(&self, state: &TaskState) -> Result<PathBuf> {
        let path = self.path_for(&state.id);
        let encoded = serde_json::to_vec_pretty(state)?;
        fs::write(&path, encoded)?;
        Ok(path)
    }

    /// Create a checkpoint on the state and persist the result.
    ///
    /// Returns the id of the checkpoint that was written.
    pub fn save_checkpoint(&self, state: &mut TaskState) -> Result<String> {
        let checkpoint_id = state.checkpoint();
        self.save(state)?;
        Ok(checkpoint_id)
    }

    /// Load a task's persisted state as-is.
    pub fn load(&self, task_id: &str) -> Result<TaskState> {
        let path = self.path_for(task_id);
        if !path.exists() {
            return Err(PersistenceError::NotFound(task_id.to_string()));
        }
        let bytes = fs::read(path)?;
        Ok(serde_json::from_slice(&bytes)?)
    }

    /// Whether any state has been persisted for a task.
    pub fn exists(&self, task_id: &str) -> bool {
        self.path_for(task_id).exists()
    }

    /// Task ids that currently have persisted state.
    pub fn list(&self) -> Result<Vec<String>> {
        let mut ids = Vec::new();
        for entry in fs::read_dir(&self.root)? {
            let entry = entry?;
            let path = entry.path();
            if path.extension().and_then(|e| e.to_str()) != Some("json") {
                continue;
            }
            if let Some(stem) = path.file_stem().and_then(|s| s.to_str()) {
                ids.push(stem.to_string());
            }
        }
        ids.sort();
        Ok(ids)
    }

    /// Remove persisted state for a task.
    pub fn delete(&self, task_id: &str) -> Result<bool> {
        let path = self.path_for(task_id);
        if !path.exists() {
            return Ok(false);
        }
        fs::remove_file(path)?;
        Ok(true)
    }

    /// Restore a task from its most recent checkpoint.
    ///
    /// The recovered task is marked [`TaskStatus::Paused`] so the caller
    /// explicitly resumes it rather than treating it as still running.
    pub fn recover(&self, task_id: &str) -> Result<TaskState> {
        let stored = self.load(task_id)?;
        let latest = stored
            .checkpoints
            .iter()
            .max_by_key(|c| (c.step, c.timestamp))
            .ok_or_else(|| PersistenceError::NotFound(task_id.to_string()))?;

        let mut restored = Self::state_from_checkpoint(latest)?;
        restored.status = TaskStatus::Paused("recovered from checkpoint".to_string());
        Ok(restored)
    }

    /// Rebuild a [`TaskState`] from a checkpoint snapshot.
    pub fn state_from_checkpoint(checkpoint: &Checkpoint) -> Result<TaskState> {
        if checkpoint.state_snapshot.is_null() {
            return Err(PersistenceError::UnusableCheckpoint(checkpoint.id.clone()));
        }
        Self::state_from_snapshot(&checkpoint.state_snapshot)
    }

    /// Decode a raw snapshot value into a [`TaskState`].
    pub fn state_from_snapshot(snapshot: &Value) -> Result<TaskState> {
        Ok(serde_json::from_value(snapshot.clone())?)
    }
}

impl TaskState {
    /// Persist a checkpoint of this task to `store` and return its id.
    pub fn persist(&mut self, store: &CheckpointStore) -> Result<String> {
        store.save_checkpoint(self)
    }
}
