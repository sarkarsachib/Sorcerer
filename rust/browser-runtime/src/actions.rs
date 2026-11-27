//! Action execution with pre/post-condition verification
//!
//! Agents act on a page through a small, explicit action set. Every action
//! declares the conditions it requires before it runs and the evidence that
//! proves it took effect afterwards, so an agent can tell an action that
//! worked from one that silently did nothing.

use crate::accessibility::AccessibilityTree;
use crate::dom::DomTree;
use crate::navigation::ParsedUrl;
use crate::security::{Decision, SecurityContext};
use serde::{Deserialize, Serialize};
use sorcerer_core::permissions::{Permission, PermissionManager, SandboxPolicy};

/// Page state an action operates on
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PageState {
    pub url: String,
    pub dom: DomTree,
    /// Bumped whenever the document changes
    pub revision: u64,
}

impl PageState {
    pub fn new(url: &str) -> Self {
        Self {
            url: url.to_string(),
            dom: DomTree::empty(),
            revision: 0,
        }
    }

    /// Replace the document, bumping the revision
    pub fn load(&mut self, url: &str, html: &str) {
        self.url = url.to_string();
        self.dom = DomTree::parse(html);
        self.revision += 1;
    }

    /// Accessibility snapshot of the current document
    pub fn accessibility(&self) -> AccessibilityTree {
        AccessibilityTree::from_dom(&self.dom)
    }

    fn touch(&mut self) {
        self.revision += 1;
    }
}

/// How to locate a target element
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum Target {
    /// Accessible name, case-insensitive substring
    Name(String),
    /// Element id attribute
    Id(String),
    /// Tag name
    Tag(String),
    /// Text of a link
    Link(String),
}

impl Target {
    fn describe(&self) -> String {
        match self {
            Target::Name(n) => format!("name \"{}\"", n),
            Target::Id(i) => format!("#{}", i),
            Target::Tag(t) => t.clone(),
            Target::Link(t) => format!("link \"{}\"", t),
        }
    }
}

/// An action an agent can perform
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum Action {
    /// Activate a link or button
    Click(Target),
    /// Type into a text field, replacing its value
    Type { target: Target, text: String },
    /// Navigate to a URL
    Navigate(String),
    /// Scroll the viewport by a delta in pixels
    Scroll { delta_y: i32 },
    /// Read the text of a target or of the whole page
    Read(Option<Target>),
}

impl Action {
    /// Short human-readable label
    pub fn label(&self) -> String {
        match self {
            Action::Click(t) => format!("click({})", t.describe()),
            Action::Type { target, text } => {
                format!("type({}, \"{}\")", target.describe(), text)
            }
            Action::Navigate(url) => format!("navigate({})", url),
            Action::Scroll { delta_y } => format!("scroll({})", delta_y),
            Action::Read(Some(t)) => format!("read({})", t.describe()),
            Action::Read(None) => "read(page)".to_string(),
        }
    }

    /// Permission required to run this action
    pub fn permission(&self) -> Permission {
        match self {
            Action::Navigate(_) => Permission::NetworkAccess,
            _ => Permission::ExecuteAction,
        }
    }
}

/// Result of an action attempt
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum ActionOutcome {
    /// Ran and the post-condition held
    Verified,
    /// Ran but the post-condition did not hold
    Unverified(String),
    /// Refused before running: a pre-condition failed
    Rejected(String),
}

impl ActionOutcome {
    pub fn is_success(&self) -> bool {
        matches!(self, ActionOutcome::Verified)
    }
}

/// Full record of an action attempt
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ActionRecord {
    pub action: Action,
    pub outcome: ActionOutcome,
    /// Value observed while verifying, when there is one
    pub observed: Option<String>,
    /// DOM revision after the attempt
    pub revision: u64,
}

impl ActionRecord {
    pub fn success(&self) -> bool {
        self.outcome.is_success()
    }
}

/// Executes actions against a page and verifies their effects
pub struct ActionExecutor {
    agent: String,
    policy: SandboxPolicy,
    /// Optional security gate; when present every action is authorized and
    /// audited before it runs, and its policy governs domain checks.
    security: Option<SecurityContext>,
    history: Vec<ActionRecord>,
    scroll_offset: i32,
}

impl ActionExecutor {
    pub fn new(agent: &str) -> Self {
        Self {
            agent: agent.to_string(),
            policy: SandboxPolicy::default(),
            security: None,
            history: Vec::new(),
            scroll_offset: 0,
        }
    }

    /// Use a custom sandbox policy
    pub fn with_policy(mut self, policy: SandboxPolicy) -> Self {
        self.policy = policy;
        self
    }

    /// Route every action through a security gate that also keeps an audit log.
    ///
    /// While a context is attached its sandbox policy governs domain checks and
    /// its permission grants replace the ones passed to [`Self::execute`].
    pub fn with_security(mut self, security: SecurityContext) -> Self {
        self.policy = security.policy.clone();
        self.security = Some(security);
        self
    }

    /// The attached security gate, if any
    pub fn security(&self) -> Option<&SecurityContext> {
        self.security.as_ref()
    }

    /// Mutable access to the attached security gate, if any
    pub fn security_mut(&mut self) -> Option<&mut SecurityContext> {
        self.security.as_mut()
    }

    /// Sandbox policy currently in force
    fn active_policy(&self) -> &SandboxPolicy {
        match &self.security {
            Some(ctx) => &ctx.policy,
            None => &self.policy,
        }
    }

    /// Records of every action attempted so far
    pub fn history(&self) -> &[ActionRecord] {
        &self.history
    }

    /// Current scroll offset in pixels
    pub fn scroll_offset(&self) -> i32 {
        self.scroll_offset
    }

    /// Execute an action, optionally checking permissions first
    pub fn execute(
        &mut self,
        page: &mut PageState,
        action: Action,
        permissions: Option<&PermissionManager>,
    ) -> ActionRecord {
        let record = self.attempt(page, action, permissions);
        self.history.push(record.clone());
        record
    }

    fn attempt(
        &mut self,
        page: &mut PageState,
        action: Action,
        permissions: Option<&PermissionManager>,
    ) -> ActionRecord {
        let before_revision = page.revision;

        let denial = match self.security.as_mut() {
            Some(ctx) => {
                let agent = self.agent.clone();
                match ctx.authorize_action(&agent, &action) {
                    Decision::Denied(reason) => Some(reason),
                    Decision::Allowed => None,
                }
            }
            None => None,
        };
        if let Some(reason) = denial {
            return self.rejected(page, action, format!("security policy denied: {reason}"));
        }

        if self.security.is_none() {
            if let Some(manager) = permissions {
                let required = action.permission();
                if !manager.has_permission(&self.agent, &required) {
                    return self.rejected(
                        page,
                        action,
                        format!("agent '{}' lacks {:?} permission", self.agent, required),
                    );
                }
            }
        }

        match action.clone() {
            Action::Navigate(url) => {
                let parsed = match ParsedUrl::parse(&url) {
                    Ok(parsed) => parsed,
                    Err(e) => return self.rejected(page, action, format!("invalid URL: {}", e)),
                };
                if !self.active_policy().is_domain_allowed(&parsed.host) {
                    return self.rejected(
                        page,
                        action,
                        format!("domain '{}' blocked by sandbox policy", parsed.host),
                    );
                }
                page.url = url.clone();
                page.touch();
                let observed = page.url.clone();
                if page.url == url {
                    self.verified(page, action, Some(observed))
                } else {
                    self.unverified(page, action, "URL did not change".to_string(), None)
                }
            }

            Action::Click(target) => {
                let Some(index) = resolve(&page.dom, &target) else {
                    return self.rejected(
                        page,
                        action,
                        format!("no element matches {}", target.describe()),
                    );
                };
                let (disabled, target_url) = {
                    let node = match page.dom.get(index) {
                        Some(node) => node,
                        None => {
                            return self.rejected(page, action, "stale element".to_string());
                        }
                    };
                    (
                        node.has_attr("disabled"),
                        node.attr("href").map(|h| h.to_string()),
                    )
                };

                if disabled {
                    return self.rejected(
                        page,
                        action,
                        format!("element {} is disabled", target.describe()),
                    );
                }

                if let Some(href) = target_url {
                    if let Ok(parsed) = ParsedUrl::parse(&href) {
                        if !self.active_policy().is_domain_allowed(&parsed.host) {
                            return self.rejected(
                                page,
                                action,
                                format!("domain '{}' blocked by sandbox policy", parsed.host),
                            );
                        }
                        page.url = href.clone();
                        page.touch();
                        return self.verified(page, action, Some(href));
                    }
                }

                // Non-navigating activation: record the click on the element
                page.dom.set_attr(index, "data-activated", "true");
                page.touch();
                if page.revision > before_revision {
                    self.verified(page, action, None)
                } else {
                    self.unverified(
                        page,
                        action,
                        "activation produced no state change".to_string(),
                        None,
                    )
                }
            }

            Action::Type { target, text } => {
                let Some(index) = resolve(&page.dom, &target) else {
                    return self.rejected(
                        page,
                        action,
                        format!("no element matches {}", target.describe()),
                    );
                };
                let editable = page
                    .dom
                    .get(index)
                    .map(|n| matches!(n.tag.as_str(), "input" | "textarea"))
                    .unwrap_or(false);
                if !editable {
                    return self.rejected(
                        page,
                        action,
                        format!("{} is not an editable field", target.describe()),
                    );
                }
                page.dom.set_attr(index, "value", &text);
                if page.dom.get(index).map(|n| n.tag.as_str()) == Some("textarea") {
                    let text_nodes: Vec<usize> = page
                        .dom
                        .get(index)
                        .map(|n| n.children.clone())
                        .unwrap_or_default();
                    for child in text_nodes {
                        page.dom.set_text(child, &text);
                    }
                }
                page.touch();

                let observed = page
                    .dom
                    .get(index)
                    .and_then(|n| n.attr("value").map(|v| v.to_string()));
                if observed.as_deref() == Some(text.as_str()) {
                    self.verified(page, action, observed)
                } else {
                    self.unverified(page, action, "value was not applied".to_string(), observed)
                }
            }

            Action::Scroll { delta_y } => {
                let max_scroll = 100_000;
                let next = (self.scroll_offset + delta_y).clamp(0, max_scroll);
                if next == self.scroll_offset {
                    return self.rejected(page, action, "already at scroll boundary".to_string());
                }
                self.scroll_offset = next;
                page.touch();
                self.verified(page, action, Some(next.to_string()))
            }

            Action::Read(target) => {
                let text = match target {
                    Some(target) => match resolve(&page.dom, &target) {
                        Some(index) => page.dom.text_of(index),
                        None => {
                            return self.rejected(
                                page,
                                action,
                                format!("no element matches {}", target.describe()),
                            );
                        }
                    },
                    None => page.dom.visible_text(),
                };
                if text.trim().is_empty() {
                    self.unverified(page, action, "no readable text".to_string(), None)
                } else {
                    self.verified(page, action, Some(text))
                }
            }
        }
    }

    fn verified(&self, page: &PageState, action: Action, observed: Option<String>) -> ActionRecord {
        ActionRecord {
            action,
            outcome: ActionOutcome::Verified,
            observed,
            revision: page.revision,
        }
    }

    fn unverified(
        &self,
        page: &PageState,
        action: Action,
        reason: String,
        observed: Option<String>,
    ) -> ActionRecord {
        ActionRecord {
            action,
            outcome: ActionOutcome::Unverified(reason),
            observed,
            revision: page.revision,
        }
    }

    fn rejected(&self, page: &PageState, action: Action, reason: String) -> ActionRecord {
        ActionRecord {
            action,
            outcome: ActionOutcome::Rejected(reason),
            observed: None,
            revision: page.revision,
        }
    }
}

/// Resolve a target to a DOM node index
pub fn resolve(dom: &DomTree, target: &Target) -> Option<usize> {
    match target {
        Target::Id(id) => dom.find_by_id(id),
        Target::Tag(tag) => dom.find_by_tag(tag).into_iter().next(),
        Target::Name(name) => {
            let ax = AccessibilityTree::from_dom(dom);
            ax.find_one(name).map(|n| n.dom_index)
        }
        Target::Link(text) => {
            let needle = text.to_ascii_lowercase();
            dom.find_by_tag("a")
                .into_iter()
                .find(|&i| dom.text_of(i).to_ascii_lowercase().contains(&needle))
        }
    }
}
