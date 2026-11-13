//! Sorcerer Browser Runtime - Session, navigation, and tab management
//!
//! Provides the unified browser runtime that supports both GUI and headless modes.
//! The key principle: GUI and headless are two interfaces to the same runtime.

pub mod navigation;
pub mod session;
pub mod tab;

pub use navigation::{
    NavigationController, NavigationEvent, NavigationRequest, NavigationResponse, ParsedUrl,
};
pub use session::{BrowserMode, BrowserSession, SessionId, SessionManager};
pub use tab::{Tab, TabId, TabManager, TabState};
