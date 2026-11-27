//! Accessibility tree derived from the DOM
//!
//! Agents reason over a compact accessibility snapshot rather than raw markup.
//! Each node carries a role, an accessible name, optional value, and state
//! flags; nodes that carry no meaning for an agent (scripts, styles, layout
//! wrappers without text) are pruned from the tree.

use crate::dom::{DomTree, NodeType};
use serde::{Deserialize, Serialize};

/// Semantic role of an accessibility node
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum Role {
    Document,
    Heading { level: u8 },
    Link,
    Button,
    TextBox,
    CheckBox,
    Radio,
    ComboBox,
    TextArea,
    List,
    ListItem,
    Image,
    Paragraph,
    Form,
    Navigation,
    Table,
    Cell,
    Text,
    Generic,
}

impl Role {
    /// Short stable name used in agent-facing snapshots
    pub fn name(&self) -> &'static str {
        match self {
            Role::Document => "document",
            Role::Heading { .. } => "heading",
            Role::Link => "link",
            Role::Button => "button",
            Role::TextBox => "textbox",
            Role::CheckBox => "checkbox",
            Role::Radio => "radio",
            Role::ComboBox => "combobox",
            Role::TextArea => "textarea",
            Role::List => "list",
            Role::ListItem => "listitem",
            Role::Image => "image",
            Role::Paragraph => "paragraph",
            Role::Form => "form",
            Role::Navigation => "navigation",
            Role::Table => "table",
            Role::Cell => "cell",
            Role::Text => "text",
            Role::Generic => "generic",
        }
    }

    /// Whether an agent can interact with this role
    pub fn is_interactive(&self) -> bool {
        matches!(
            self,
            Role::Link
                | Role::Button
                | Role::TextBox
                | Role::CheckBox
                | Role::Radio
                | Role::ComboBox
                | Role::TextArea
        )
    }
}

/// A node in the accessibility tree
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AxNode {
    /// Index of the originating DOM node
    pub dom_index: usize,
    pub role: Role,
    /// Accessible name: what the agent should call this element
    pub name: String,
    /// Current value for inputs and text areas
    pub value: Option<String>,
    /// Reference target for links and images
    pub target: Option<String>,
    pub disabled: bool,
    pub checked: Option<bool>,
    pub hidden: bool,
    /// Child indices into the accessibility tree arena
    pub children: Vec<usize>,
}

impl AxNode {
    /// Compact single-line description, e.g. `button "Sign in"`
    pub fn describe(&self) -> String {
        let mut out = self.role.name().to_string();
        if !self.name.is_empty() {
            out.push_str(&format!(" \"{}\"", self.name));
        }
        if let Some(level) = self.heading_level() {
            out.push_str(&format!(" level={}", level));
        }
        if let Some(value) = &self.value {
            out.push_str(&format!(" value=\"{}\"", value));
        }
        if let Some(target) = &self.target {
            out.push_str(&format!(" -> {}", target));
        }
        if self.disabled {
            out.push_str(" [disabled]");
        }
        if let Some(true) = self.checked {
            out.push_str(" [checked]");
        }
        out
    }

    fn heading_level(&self) -> Option<u8> {
        match self.role {
            Role::Heading { level } => Some(level),
            _ => None,
        }
    }
}

/// An accessibility snapshot of a document
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AccessibilityTree {
    nodes: Vec<AxNode>,
    root: usize,
}

impl AccessibilityTree {
    /// Build an accessibility tree from a DOM tree
    pub fn from_dom(dom: &DomTree) -> Self {
        let mut tree = Self {
            nodes: Vec::new(),
            root: 0,
        };
        let root = tree.build(dom, dom.root());
        tree.root = root;
        tree
    }

    fn build(&mut self, dom: &DomTree, dom_index: usize) -> usize {
        let node = dom.get(dom_index);
        let role = node.map(role_of).unwrap_or(Role::Generic);

        let mut children = Vec::new();
        if let Some(node) = node {
            for &child in &node.children {
                if let Some(child_node) = dom.get(child) {
                    if child_node.node_type == NodeType::Text {
                        // Roles that take their name from their contents already
                        // carry this text; a child text node would repeat it.
                        if child_node.is_meaningful_text() && !names_from_contents(&role) {
                            let hidden = dom.is_hidden(child);
                            let text_index =
                                self.push_text(child_node.text.trim().to_string(), hidden);
                            children.push(text_index);
                        }
                        continue;
                    }
                    if !is_informative(dom, child, child_node) {
                        continue;
                    }
                    let idx = self.build(dom, child);
                    children.push(idx);
                }
            }
        }

        let (name, value, target) = node
            .map(|n| accessible_properties(dom, dom_index, n, &role))
            .unwrap_or_default();
        let disabled = node.map(|n| n.has_attr("disabled")).unwrap_or(false);
        let checked =
            node.and_then(|n| n.attr("checked").map(|v| !v.eq_ignore_ascii_case("false")));
        let hidden = dom.is_hidden(dom_index);

        self.nodes.push(AxNode {
            dom_index,
            role,
            name,
            value,
            target,
            disabled,
            checked,
            hidden,
            children,
        });
        self.nodes.len() - 1
    }

    fn push_text(&mut self, text: String, hidden: bool) -> usize {
        self.nodes.push(AxNode {
            dom_index: 0,
            role: Role::Text,
            name: text,
            value: None,
            target: None,
            disabled: false,
            checked: None,
            hidden,
            children: Vec::new(),
        });
        self.nodes.len() - 1
    }

    /// All nodes
    pub fn nodes(&self) -> &[AxNode] {
        &self.nodes
    }

    /// Root node index
    pub fn root(&self) -> usize {
        self.root
    }

    /// Get a node by index
    pub fn get(&self, index: usize) -> Option<&AxNode> {
        self.nodes.get(index)
    }

    /// Node count
    pub fn len(&self) -> usize {
        self.nodes.len()
    }

    /// Whether the snapshot has no meaningful content
    pub fn is_empty(&self) -> bool {
        self.nodes.is_empty()
    }

    /// Every visible interactive node, in document order
    pub fn interactive(&self) -> Vec<&AxNode> {
        self.nodes
            .iter()
            .filter(|n| n.role.is_interactive() && !n.hidden)
            .collect()
    }

    /// Visible nodes with a given role
    pub fn find_by_role(&self, role: &Role) -> Vec<&AxNode> {
        self.nodes
            .iter()
            .filter(|n| &n.role == role && !n.hidden)
            .collect()
    }

    /// Visible interactive nodes whose accessible name contains `needle`, case-insensitive
    pub fn find_by_name(&self, needle: &str) -> Vec<&AxNode> {
        let needle = needle.to_ascii_lowercase();
        self.nodes
            .iter()
            .filter(|n| {
                n.role.is_interactive()
                    && !n.hidden
                    && n.name.to_ascii_lowercase().contains(&needle)
            })
            .collect()
    }

    /// First interactive node matching `needle` by name
    pub fn find_one(&self, needle: &str) -> Option<&AxNode> {
        self.find_by_name(needle).into_iter().next()
    }

    /// Render an indented, line-per-node snapshot for an agent prompt
    pub fn snapshot(&self) -> String {
        let mut out = String::new();
        self.render(self.root, 0, &mut out);
        out.trim_end().to_string()
    }

    fn render(&self, index: usize, depth: usize, out: &mut String) {
        let Some(node) = self.nodes.get(index) else {
            return;
        };
        if !node.hidden && (node.role != Role::Generic || !node.name.is_empty()) {
            for _ in 0..depth {
                out.push_str("  ");
            }
            out.push_str(&node.describe());
            out.push('\n');
        }
        let child_depth = if node.role == Role::Generic && node.name.is_empty() {
            depth
        } else {
            depth + 1
        };
        for &child in &node.children {
            self.render(child, child_depth, out);
        }
    }
}

/// Map a DOM node to a semantic role
fn role_of(node: &crate::dom::DomNode) -> Role {
    if node.node_type == NodeType::Text {
        return Role::Text;
    }
    if node.node_type == NodeType::Document {
        return Role::Document;
    }

    if let Some(aria) = node.attr("role") {
        if let Some(role) = role_from_aria(aria, node) {
            return role;
        }
    }

    match node.tag.as_str() {
        "h1" => Role::Heading { level: 1 },
        "h2" => Role::Heading { level: 2 },
        "h3" => Role::Heading { level: 3 },
        "h4" => Role::Heading { level: 4 },
        "h5" => Role::Heading { level: 5 },
        "h6" => Role::Heading { level: 6 },
        "a" => {
            if node.has_attr("href") {
                Role::Link
            } else {
                Role::Generic
            }
        }
        "button" => Role::Button,
        "input" => match node
            .attr("type")
            .unwrap_or("text")
            .to_ascii_lowercase()
            .as_str()
        {
            "checkbox" => Role::CheckBox,
            "radio" => Role::Radio,
            "submit" | "button" | "reset" => Role::Button,
            "hidden" => Role::Generic,
            _ => Role::TextBox,
        },
        "textarea" => Role::TextArea,
        "select" => Role::ComboBox,
        "img" => Role::Image,
        "p" => Role::Paragraph,
        "form" => Role::Form,
        "nav" => Role::Navigation,
        "ul" | "ol" => Role::List,
        "li" => Role::ListItem,
        "table" => Role::Table,
        "td" | "th" => Role::Cell,
        _ => Role::Generic,
    }
}

fn role_from_aria(aria: &str, node: &crate::dom::DomNode) -> Option<Role> {
    let aria = aria.trim().to_ascii_lowercase();
    Some(match aria.as_str() {
        "link" => Role::Link,
        "button" => Role::Button,
        "textbox" | "searchbox" => Role::TextBox,
        "checkbox" => Role::CheckBox,
        "radio" => Role::Radio,
        "combobox" | "listbox" => Role::ComboBox,
        "heading" => Role::Heading {
            level: node
                .attr("aria-level")
                .and_then(|l| l.parse().ok())
                .unwrap_or(2),
        },
        "list" => Role::List,
        "listitem" => Role::ListItem,
        "img" => Role::Image,
        "navigation" => Role::Navigation,
        "table" | "grid" => Role::Table,
        "cell" | "gridcell" => Role::Cell,
        "paragraph" => Role::Paragraph,
        "document" => Role::Document,
        "none" | "presentation" => return None,
        _ => return None,
    })
}

/// Accessible name, value and reference target for a DOM node
fn accessible_properties(
    dom: &DomTree,
    index: usize,
    node: &crate::dom::DomNode,
    role: &Role,
) -> (String, Option<String>, Option<String>) {
    let target = node
        .attr("href")
        .or_else(|| node.attr("src"))
        .map(|s| s.to_string());

    let value = match node.tag.as_str() {
        "input" | "textarea" | "select" => {
            node.attr("value").map(|v| v.to_string()).or_else(|| {
                if node.tag == "textarea" {
                    let text = dom.text_of(index);
                    if text.is_empty() {
                        None
                    } else {
                        Some(text)
                    }
                } else {
                    None
                }
            })
        }
        _ => None,
    };

    let name = node
        .attr("aria-label")
        .or_else(|| node.attr("alt"))
        .or_else(|| node.attr("title"))
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .or_else(|| {
            // Only leaf-like semantics take their name from descendant text;
            // container roles would otherwise repeat all of their children.
            if !names_from_contents(role) {
                return None;
            }
            let text = dom.text_of(index);
            let text = text.trim().to_string();
            if text.is_empty() {
                None
            } else {
                Some(text)
            }
        })
        .or_else(|| node.attr("placeholder").map(|s| s.to_string()))
        .unwrap_or_default();

    (name, value, target)
}

/// Whether a role takes its accessible name from its descendant text
fn names_from_contents(role: &Role) -> bool {
    matches!(
        role,
        Role::Heading { .. }
            | Role::Link
            | Role::Button
            | Role::Paragraph
            | Role::ListItem
            | Role::Cell
            | Role::Text
    )
}

/// Whether a DOM subtree contributes anything an agent should see
fn is_informative(dom: &DomTree, index: usize, node: &crate::dom::DomNode) -> bool {
    if dom.is_hidden(index) {
        return false;
    }
    if node.node_type != NodeType::Element {
        return node.is_meaningful_text();
    }
    if matches!(
        node.tag.as_str(),
        "script" | "style" | "head" | "meta" | "link" | "noscript" | "template"
    ) {
        return false;
    }
    let role = role_of(node);
    if role != Role::Generic || node.has_attr("aria-label") || node.has_attr("id") {
        return true;
    }
    !dom.text_of(index).is_empty()
        || node
            .children
            .iter()
            .any(|&c| is_informative(dom, c, dom.get(c).unwrap_or(node)))
}
