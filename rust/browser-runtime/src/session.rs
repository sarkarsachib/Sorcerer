//! Browser session management
//!
//! Sessions are the top-level browsing context. Each session has:
//! - A mode (GUI or Headless)
//! - Tab management
//! - Navigation state
//! - Agent context
//! - Storage (cookies, local storage)
//! - Permissions

use crate::tab::{Tab, TabId, TabManager};
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

/// Operating mode of the browser
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum BrowserMode {
    /// GUI mode with visible window
    Gui,
    /// Headless mode without GUI
    Headless,
}

/// Session identifier
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct SessionId(pub String);

impl SessionId {
    pub fn new() -> Self {
        Self(Uuid::new_v4().to_string())
    }
}

impl Default for SessionId {
    fn default() -> Self {
        Self::new()
    }
}

impl std::fmt::Display for SessionId {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.0)
    }
}

/// A browser session
pub struct BrowserSession {
    pub id: SessionId,
    pub mode: BrowserMode,
    pub tab_manager: TabManager,
    pub created_at: DateTime<Utc>,
    pub last_activity: DateTime<Utc>,
    /// Session metadata
    pub metadata: std::collections::HashMap<String, String>,
    /// Whether the session is active
    pub active: bool,
}

impl BrowserSession {
    pub fn new(mode: BrowserMode) -> Self {
        let now = Utc::now();
        Self {
            id: SessionId::new(),
            mode,
            tab_manager: TabManager::new(),
            created_at: now,
            last_activity: now,
            metadata: std::collections::HashMap::new(),
            active: true,
        }
    }

    /// Create a new tab in this session
    pub fn create_tab(&mut self, url: &str) -> TabId {
        self.last_activity = Utc::now();
        self.tab_manager.create_tab(url)
    }

    /// Close a tab
    pub fn close_tab(&mut self, id: &TabId) -> bool {
        self.last_activity = Utc::now();
        self.tab_manager.close_tab(id)
    }

    /// Switch mode (GUI <-> Headless)
    pub fn switch_mode(&mut self, new_mode: BrowserMode) {
        self.mode = new_mode;
        self.last_activity = Utc::now();
    }

    /// Get active tab
    pub fn active_tab(&self) -> Option<&Tab> {
        self.tab_manager.active_tab()
    }

    /// Get tab count
    pub fn tab_count(&self) -> usize {
        self.tab_manager.tab_count()
    }

    /// Update last activity
    pub fn touch(&mut self) {
        self.last_activity = Utc::now();
    }

    /// Check if session is idle (no activity for given seconds)
    pub fn is_idle(&self, idle_threshold_secs: i64) -> bool {
        let now = Utc::now();
        let elapsed = now.signed_duration_since(self.last_activity).num_seconds();
        elapsed > idle_threshold_secs
    }
}

/// Session manager for handling multiple browser sessions
pub struct SessionManager {
    sessions: std::collections::HashMap<SessionId, BrowserSession>,
}

impl SessionManager {
    pub fn new() -> Self {
        Self {
            sessions: std::collections::HashMap::new(),
        }
    }

    /// Create a new session
    pub fn create_session(&mut self, mode: BrowserMode) -> SessionId {
        let session = BrowserSession::new(mode);
        let id = session.id.clone();
        self.sessions.insert(id.clone(), session);
        id
    }

    /// Get a session by ID
    pub fn get_session(&self, id: &SessionId) -> Option<&BrowserSession> {
        self.sessions.get(id)
    }

    /// Get mutable session by ID
    pub fn get_session_mut(&mut self, id: &SessionId) -> Option<&mut BrowserSession> {
        self.sessions.get_mut(id)
    }

    /// Close a session
    pub fn close_session(&mut self, id: &SessionId) -> bool {
        self.sessions.remove(id).is_some()
    }

    /// List all session IDs
    pub fn session_ids(&self) -> Vec<SessionId> {
        self.sessions.keys().cloned().collect()
    }

    /// Get session count
    pub fn session_count(&self) -> usize {
        self.sessions.len()
    }

    /// Find sessions by mode
    pub fn sessions_by_mode(&self, mode: BrowserMode) -> Vec<&BrowserSession> {
        self.sessions.values().filter(|s| s.mode == mode).collect()
    }

    /// Switch a session's mode
    pub fn switch_mode(&mut self, id: &SessionId, new_mode: BrowserMode) -> bool {
        if let Some(session) = self.sessions.get_mut(id) {
            session.switch_mode(new_mode);
            true
        } else {
            false
        }
    }
}

impl Default for SessionManager {
    fn default() -> Self {
        Self::new()
    }
}
