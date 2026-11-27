//! Permissions and security module

use serde::{Deserialize, Serialize};
use std::collections::HashSet;

/// Risk level of an action
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum RiskLevel {
    Low,
    Medium,
    High,
    Critical,
}

/// A permission that can be granted
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Permission {
    ReadIndex,
    WriteIndex,
    Crawl,
    ExecuteAction,
    AccessMemory,
    NetworkAccess,
    FileSystemRead,
    FileSystemWrite,
}

/// A permission request
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PermissionRequest {
    pub id: String,
    pub action: String,
    pub reason: String,
    pub risk_level: RiskLevel,
    pub permissions: Vec<Permission>,
}

/// A permission grant with conditions
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PermissionGrant {
    pub request_id: String,
    pub granted: bool,
    pub conditions: Vec<String>,
    pub expires_at: Option<chrono::DateTime<chrono::Utc>>,
}

/// Permission manager: tracks granted permissions per agent
#[derive(Debug, Clone)]
pub struct PermissionManager {
    /// Global allowed permissions
    global: HashSet<Permission>,
    /// Per-agent granted permissions
    agent_grants: std::collections::HashMap<String, HashSet<Permission>>,
    /// Pending requests
    pending: Vec<PermissionRequest>,
}

impl PermissionManager {
    pub fn new() -> Self {
        Self {
            global: HashSet::new(),
            agent_grants: std::collections::HashMap::new(),
            pending: Vec::new(),
        }
    }

    /// Grant a permission globally
    pub fn grant_global(&mut self, perm: Permission) {
        self.global.insert(perm);
    }

    /// Grant permissions to an agent
    pub fn grant_to_agent(&mut self, agent: &str, perms: Vec<Permission>) {
        let entry = self.agent_grants.entry(agent.to_string()).or_default();
        for p in perms {
            entry.insert(p);
        }
    }

    /// Check if an agent has a permission
    pub fn has_permission(&self, agent: &str, perm: &Permission) -> bool {
        if self.global.contains(perm) {
            return true;
        }
        self.agent_grants
            .get(agent)
            .map(|s| s.contains(perm))
            .unwrap_or(false)
    }

    /// Request permission
    pub fn request(&mut self, req: PermissionRequest) {
        self.pending.push(req);
    }

    /// Approve a pending request
    pub fn approve(&mut self, request_id: &str, agent: &str) -> bool {
        if let Some(pos) = self.pending.iter().position(|r| r.id == request_id) {
            let req = self.pending.remove(pos);
            self.grant_to_agent(agent, req.permissions);
            true
        } else {
            false
        }
    }

    /// Deny a pending request
    pub fn deny(&mut self, request_id: &str) -> bool {
        if let Some(pos) = self.pending.iter().position(|r| r.id == request_id) {
            self.pending.remove(pos);
            true
        } else {
            false
        }
    }

    /// List pending requests
    pub fn pending_requests(&self) -> &[PermissionRequest] {
        &self.pending
    }

    /// Revoke all permissions for an agent
    pub fn revoke_agent(&mut self, agent: &str) {
        self.agent_grants.remove(agent);
    }
}

impl Default for PermissionManager {
    fn default() -> Self {
        Self::new()
    }
}

/// Sandbox policy for restricting agent actions
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SandboxPolicy {
    pub allowed_domains: Vec<String>,
    pub blocked_domains: Vec<String>,
    pub max_crawl_depth: usize,
    pub allow_filesystem: bool,
    pub allow_network: bool,
}

impl Default for SandboxPolicy {
    fn default() -> Self {
        Self {
            allowed_domains: Vec::new(), // empty = all allowed
            blocked_domains: vec!["localhost".to_string(), "127.0.0.1".to_string()],
            max_crawl_depth: 3,
            allow_filesystem: false,
            allow_network: true,
        }
    }
}

impl SandboxPolicy {
    pub fn is_domain_allowed(&self, domain: &str) -> bool {
        if self.blocked_domains.iter().any(|d| domain.contains(d)) {
            return false;
        }
        if self.allowed_domains.is_empty() {
            return true;
        }
        self.allowed_domains.iter().any(|d| domain.contains(d))
    }
}
