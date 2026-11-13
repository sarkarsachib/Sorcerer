//! Sorcerer Agent Core - Agent kernel, messaging, and task state
//!
//! Provides the foundational agent infrastructure including:
//! - Typed inter-agent messaging
//! - Shared task state (blackboard)
//! - Agent kernel for lifecycle management
//! - Task scheduling and dispatch

pub mod agents;
pub mod kernel;
pub mod message;
pub mod orchestrator;
pub mod task_state;

pub use agents::{AnalystAgent, ExecutorAgent, MemoryAgent, ScoutAgent, VerifierAgent};
pub use kernel::AgentKernel;
pub use message::{AgentId, AgentMessage, MessageChannel, MessagePriority, MessageType};
pub use orchestrator::AgentOrchestrator;
pub use task_state::{Checkpoint, Claim, Evidence, ExecutionRecord, Goal, TaskState, TaskStatus};
