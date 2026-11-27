//! Security enforcement for the browser runtime.
//!
//! [`SecurityContext`] is the single gate every agent action passes through.
//! It combines the [`SandboxPolicy`] (which hosts may be reached at all) with
//! the [`PermissionManager`] (what a given agent is allowed to do) and records
//! every decision in an append-only [`AuditEntry`] trail so a denied or
//! surprising action can be explained after the fact.

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use sorcerer_core::permissions::{Permission, PermissionManager, RiskLevel, SandboxPolicy};

use crate::actions::Action;
use crate::navigation::ParsedUrl;

/// Whether a decision permitted or refused an action.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum Decision {
    /// The action was permitted
    Allowed,
    /// The action was refused, with the reason
    Denied(String),
}

impl Decision {
    /// Whether the decision permitted the action.
    pub fn is_allowed(&self) -> bool {
        matches!(self, Decision::Allowed)
    }
}

/// A single audited authorization decision.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AuditEntry {
    /// Agent the decision applied to
    pub agent: String,
    /// What the agent tried to do
    pub action: String,
    /// Risk classification of the attempt
    pub risk: RiskLevel,
    /// Outcome of the check
    pub decision: Decision,
    /// When the decision was made
    pub timestamp: DateTime<Utc>,
}

/// Sandbox + permission gate with an audit trail.
#[derive(Debug, Clone)]
pub struct SecurityContext {
    /// Host-level restrictions
    pub policy: SandboxPolicy,
    /// Per-agent permission grants
    pub permissions: PermissionManager,
    audit: Vec<AuditEntry>,
}

impl SecurityContext {
    /// Build a context with the default sandbox policy and no grants.
    pub fn new() -> Self {
        Self {
            policy: SandboxPolicy::default(),
            permissions: PermissionManager::new(),
            audit: Vec::new(),
        }
    }

    /// Use a custom sandbox policy.
    pub fn with_policy(mut self, policy: SandboxPolicy) -> Self {
        self.policy = policy;
        self
    }

    /// Use a custom set of permission grants.
    pub fn with_permissions(mut self, permissions: PermissionManager) -> Self {
        self.permissions = permissions;
        self
    }

    /// Read-only view of the audit trail.
    pub fn audit_log(&self) -> &[AuditEntry] {
        &self.audit
    }

    /// Most recent audit entry.
    pub fn last_entry(&self) -> Option<&AuditEntry> {
        self.audit.last()
    }

    /// Number of refused attempts recorded so far.
    pub fn denial_count(&self) -> usize {
        self.audit
            .iter()
            .filter(|e| !e.decision.is_allowed())
            .count()
    }

    /// Risk classification for an action.
    pub fn risk_of(action: &Action) -> RiskLevel {
        match action {
            Action::Read(_) | Action::Scroll { .. } => RiskLevel::Low,
            Action::Click(_) | Action::Type { .. } => RiskLevel::Medium,
            Action::Navigate(_) => RiskLevel::High,
        }
    }

    /// Check whether `agent` may navigate to `url`.
    pub fn authorize_navigation(&mut self, agent: &str, url: &str) -> Decision {
        let decision = self.check_navigation(agent, url);
        self.record(
            agent,
            format!("navigate({url})"),
            RiskLevel::High,
            decision.clone(),
        );
        decision
    }

    /// Check whether `agent` may run `action`.
    pub fn authorize_action(&mut self, agent: &str, action: &Action) -> Decision {
        let decision = self.check_action(agent, action);
        let risk = Self::risk_of(action);
        self.record(agent, action.label(), risk, decision.clone());
        decision
    }

    fn check_navigation(&self, agent: &str, url: &str) -> Decision {
        if !self.policy.allow_network {
            return Decision::Denied("network access disabled by sandbox policy".to_string());
        }
        if !self
            .permissions
            .has_permission(agent, &Permission::NetworkAccess)
        {
            return Decision::Denied(format!("agent '{agent}' lacks NetworkAccess permission"));
        }
        match ParsedUrl::parse(url) {
            Err(e) => Decision::Denied(format!("invalid URL: {e}")),
            Ok(parsed) => {
                if self.policy.is_domain_allowed(&parsed.host) {
                    Decision::Allowed
                } else {
                    Decision::Denied(format!(
                        "domain '{}' blocked by sandbox policy",
                        parsed.host
                    ))
                }
            }
        }
    }

    fn check_action(&self, agent: &str, action: &Action) -> Decision {
        let required = action.permission();
        if !self.permissions.has_permission(agent, &required) {
            return Decision::Denied(format!("agent '{agent}' lacks {required:?} permission"));
        }
        match action {
            Action::Navigate(url) => self.check_navigation(agent, url),
            _ => Decision::Allowed,
        }
    }

    fn record(&mut self, agent: &str, action: String, risk: RiskLevel, decision: Decision) {
        self.audit.push(AuditEntry {
            agent: agent.to_string(),
            action,
            risk,
            decision,
            timestamp: Utc::now(),
        });
    }
}

impl Default for SecurityContext {
    fn default() -> Self {
        Self::new()
    }
}
