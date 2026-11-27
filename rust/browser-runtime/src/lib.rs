//! Sorcerer Browser Runtime - Session, navigation, and tab management
//!
//! Provides the unified browser runtime that supports both GUI and headless modes.
//! The key principle: GUI and headless are two interfaces to the same runtime.

pub mod accessibility;
pub mod actions;
pub mod dom;
pub mod navigation;
pub mod security;
pub mod session;
pub mod tab;

pub use accessibility::{AccessibilityTree, AxNode, Role};
pub use actions::{
    resolve, Action, ActionExecutor, ActionOutcome, ActionRecord, PageState, Target,
};
pub use dom::{DomNode, DomTree, NodeId, NodeType};
pub use navigation::{
    NavigationController, NavigationEvent, NavigationRequest, NavigationResponse, ParsedUrl,
};
pub use security::{AuditEntry, Decision, SecurityContext};
pub use session::{BrowserMode, BrowserSession, SessionId, SessionManager};
pub use tab::{Tab, TabId, TabManager, TabState};
