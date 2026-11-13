//! Browser tab management
//!
//! Tabs are the primary browsing unit. Each tab has its own
//! navigation history, DOM state, and agent context.

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

/// Unique tab identifier
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct TabId(pub String);

impl TabId {
    pub fn new() -> Self {
        Self(Uuid::new_v4().to_string())
    }
}

impl Default for TabId {
    fn default() -> Self {
        Self::new()
    }
}

impl std::fmt::Display for TabId {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.0)
    }
}

/// State of a browser tab
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum TabState {
    /// Tab is loading
    Loading,
    /// Tab has loaded content
    Loaded,
    /// Tab encountered an error
    Error(String),
    /// Tab is blank/new
    Blank,
}

/// A single browser tab
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Tab {
    pub id: TabId,
    pub title: String,
    pub url: String,
    pub state: TabState,
    pub favicon_url: Option<String>,
    pub created_at: DateTime<Utc>,
    pub last_accessed: DateTime<Utc>,
    /// Navigation history for this tab
    pub history: Vec<String>,
    pub history_index: usize,
    /// Whether this tab is pinned
    pub pinned: bool,
    /// Whether this tab is muted
    pub muted: bool,
}

impl Tab {
    pub fn new(url: &str) -> Self {
        let now = Utc::now();
        Self {
            id: TabId::new(),
            title: "New Tab".to_string(),
            url: url.to_string(),
            state: TabState::Blank,
            favicon_url: None,
            created_at: now,
            last_accessed: now,
            history: vec![url.to_string()],
            history_index: 0,
            pinned: false,
            muted: false,
        }
    }

    /// Navigate this tab to a new URL
    pub fn navigate(&mut self, url: &str) {
        // Truncate forward history
        self.history.truncate(self.history_index + 1);
        self.history.push(url.to_string());
        self.history_index = self.history.len() - 1;
        self.url = url.to_string();
        self.state = TabState::Loading;
        self.last_accessed = Utc::now();
    }

    /// Go back in history
    pub fn go_back(&mut self) -> bool {
        if self.history_index > 0 {
            self.history_index -= 1;
            self.url = self.history[self.history_index].clone();
            self.state = TabState::Loading;
            true
        } else {
            false
        }
    }

    /// Go forward in history
    pub fn go_forward(&mut self) -> bool {
        if self.history_index < self.history.len() - 1 {
            self.history_index += 1;
            self.url = self.history[self.history_index].clone();
            self.state = TabState::Loading;
            true
        } else {
            false
        }
    }

    /// Reload the current page
    pub fn reload(&mut self) {
        self.state = TabState::Loading;
        self.last_accessed = Utc::now();
    }

    /// Set the page title
    pub fn set_title(&mut self, title: &str) {
        self.title = title.to_string();
    }

    /// Mark as loaded
    pub fn set_loaded(&mut self) {
        self.state = TabState::Loaded;
        self.last_accessed = Utc::now();
    }

    /// Mark as errored
    pub fn set_error(&mut self, error: &str) {
        self.state = TabState::Error(error.to_string());
    }
}

/// Tab manager for handling multiple tabs
pub struct TabManager {
    tabs: Vec<Tab>,
    active_index: Option<usize>,
}

impl TabManager {
    pub fn new() -> Self {
        Self {
            tabs: Vec::new(),
            active_index: None,
        }
    }

    /// Create a new tab
    pub fn create_tab(&mut self, url: &str) -> TabId {
        let tab = Tab::new(url);
        let id = tab.id.clone();
        self.tabs.push(tab);
        if self.active_index.is_none() {
            self.active_index = Some(self.tabs.len() - 1);
        }
        id
    }

    /// Close a tab by ID
    pub fn close_tab(&mut self, id: &TabId) -> bool {
        if let Some(pos) = self.tabs.iter().position(|t| t.id == *id) {
            self.tabs.remove(pos);
            // Adjust active index
            if let Some(active) = self.active_index {
                if pos < active {
                    self.active_index = Some(active - 1);
                } else if pos == active {
                    if self.tabs.is_empty() {
                        self.active_index = None;
                    } else if active >= self.tabs.len() {
                        self.active_index = Some(self.tabs.len() - 1);
                    }
                }
            }
            true
        } else {
            false
        }
    }

    /// Get the active tab
    pub fn active_tab(&self) -> Option<&Tab> {
        self.active_index.map(|i| &self.tabs[i])
    }

    /// Get mutable active tab
    pub fn active_tab_mut(&mut self) -> Option<&mut Tab> {
        self.active_index.map(|i| &mut self.tabs[i])
    }

    /// Set active tab by index
    pub fn set_active(&mut self, index: usize) -> bool {
        if index < self.tabs.len() {
            self.active_index = Some(index);
            if let Some(tab) = self.tabs.get_mut(index) {
                tab.last_accessed = Utc::now();
            }
            true
        } else {
            false
        }
    }

    /// Set active tab by ID
    pub fn set_active_by_id(&mut self, id: &TabId) -> bool {
        if let Some(pos) = self.tabs.iter().position(|t| t.id == *id) {
            self.set_active(pos)
        } else {
            false
        }
    }

    /// Get tab by ID
    pub fn get_tab(&self, id: &TabId) -> Option<&Tab> {
        self.tabs.iter().find(|t| t.id == *id)
    }

    /// Get mutable tab by ID
    pub fn get_tab_mut(&mut self, id: &TabId) -> Option<&mut Tab> {
        self.tabs.iter_mut().find(|t| t.id == *id)
    }

    /// Get all tabs
    pub fn tabs(&self) -> &[Tab] {
        &self.tabs
    }

    /// Get tab count
    pub fn tab_count(&self) -> usize {
        self.tabs.len()
    }

    /// Get active index
    pub fn active_index(&self) -> Option<usize> {
        self.active_index
    }

    /// Pin a tab
    pub fn pin_tab(&mut self, id: &TabId) -> bool {
        if let Some(tab) = self.get_tab_mut(id) {
            tab.pinned = true;
            true
        } else {
            false
        }
    }

    /// Unpin a tab
    pub fn unpin_tab(&mut self, id: &TabId) -> bool {
        if let Some(tab) = self.get_tab_mut(id) {
            tab.pinned = false;
            true
        } else {
            false
        }
    }
}

impl Default for TabManager {
    fn default() -> Self {
        Self::new()
    }
}
