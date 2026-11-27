//! DOM tree model and parsing
//!
//! A compact, allocation-light DOM representation used for agent perception.
//! This is not a full HTML5 parser: it handles well-formed and common
//! malformed markup sufficiently for agent reasoning over page structure.

use serde::{Deserialize, Serialize};
use uuid::Uuid;

/// A DOM node identifier
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct NodeId(pub String);

impl NodeId {
    pub fn new() -> Self {
        Self(Uuid::new_v4().to_string())
    }
}

impl Default for NodeId {
    fn default() -> Self {
        Self::new()
    }
}

impl std::fmt::Display for NodeId {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.0)
    }
}

/// Type of a DOM node
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum NodeType {
    /// Element node with a tag name
    Element,
    /// Text node
    Text,
    /// Document root
    Document,
}

/// A single DOM node
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DomNode {
    pub id: NodeId,
    pub node_type: NodeType,
    /// Tag name in lowercase for elements, empty otherwise
    pub tag: String,
    /// Text content for text nodes
    pub text: String,
    /// Element attributes
    pub attributes: Vec<(String, String)>,
    /// Child node indices into the tree arena
    pub children: Vec<usize>,
    /// Parent index, if any
    pub parent: Option<usize>,
    /// Depth from document root
    pub depth: usize,
}

impl DomNode {
    fn new(node_type: NodeType, tag: &str, text: &str, depth: usize) -> Self {
        Self {
            id: NodeId::new(),
            node_type,
            tag: tag.to_ascii_lowercase(),
            text: text.to_string(),
            attributes: Vec::new(),
            children: Vec::new(),
            parent: None,
            depth,
        }
    }

    /// Get an attribute value
    pub fn attr(&self, name: &str) -> Option<&str> {
        self.attributes
            .iter()
            .find(|(k, _)| k.eq_ignore_ascii_case(name))
            .map(|(_, v)| v.as_str())
    }

    /// Whether this node has an attribute
    pub fn has_attr(&self, name: &str) -> bool {
        self.attr(name).is_some()
    }

    /// Whether this is an element with the given tag
    pub fn is_tag(&self, tag: &str) -> bool {
        self.node_type == NodeType::Element && self.tag == tag
    }

    /// Whether this is a text node with non-whitespace content
    pub fn is_meaningful_text(&self) -> bool {
        self.node_type == NodeType::Text && !self.text.trim().is_empty()
    }

    /// Whether the element itself is marked hidden
    fn is_hidden_element(&self) -> bool {
        if self.has_attr("hidden") {
            return true;
        }
        match self.attr("style") {
            Some(style) => {
                let compact: String = style.chars().filter(|c| !c.is_whitespace()).collect();
                compact.contains("display:none") || compact.contains("visibility:hidden")
            }
            None => false,
        }
    }

    fn set_attr(&mut self, name: &str, value: &str) {
        if let Some(entry) = self
            .attributes
            .iter_mut()
            .find(|(k, _)| k.eq_ignore_ascii_case(name))
        {
            entry.1 = value.to_string();
        } else {
            self.attributes
                .push((name.to_ascii_lowercase(), value.to_string()));
        }
    }
}

/// Tags whose content is never rendered to the user
const NON_RENDERED: &[&str] = &["script", "style", "head", "meta", "link", "noscript"];

/// Tags that are treated as void (self-closing)
const VOID_TAGS: &[&str] = &[
    "area", "base", "br", "col", "embed", "hr", "img", "input", "link", "meta", "param", "source",
    "track", "wbr",
];

/// A parsed DOM document stored in a flat arena
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DomTree {
    nodes: Vec<DomNode>,
    root: usize,
}

impl DomTree {
    /// Create an empty document with only a root node
    pub fn empty() -> Self {
        let root = DomNode::new(NodeType::Document, "", "", 0);
        Self {
            nodes: vec![root],
            root: 0,
        }
    }

    /// Parse HTML into a DOM tree
    pub fn parse(html: &str) -> Self {
        let mut tree = Self::empty();
        let mut open: Vec<usize> = vec![tree.root];

        let bytes: Vec<char> = html.chars().collect();
        let mut i = 0;
        let mut text_buf = String::new();

        while i < bytes.len() {
            let c = bytes[i];

            if c != '<' {
                text_buf.push(c);
                i += 1;
                continue;
            }

            // Flush pending text
            if !text_buf.trim().is_empty() {
                let depth = open.len();
                let mut node = DomNode::new(NodeType::Text, "", &text_buf, depth);
                node.parent = open.last().copied();
                let idx = tree.push(node);
                if let Some(&p) = open.last() {
                    tree.nodes[p].children.push(idx);
                }
            }
            text_buf.clear();

            // Comment or doctype
            if bytes.get(i + 1) == Some(&'!') {
                while i < bytes.len() && bytes[i] != '>' {
                    i += 1;
                }
                i += 1;
                continue;
            }

            // Closing tag
            if bytes.get(i + 1) == Some(&'/') {
                i += 2;
                let mut name = String::new();
                while i < bytes.len() && bytes[i] != '>' {
                    if !bytes[i].is_whitespace() {
                        name.push(bytes[i]);
                    }
                    i += 1;
                }
                i += 1;
                let name = name.to_ascii_lowercase();
                // Pop until matching open tag
                if let Some(pos) = open.iter().rposition(|&n| tree.nodes[n].tag == name) {
                    if pos > 0 {
                        open.truncate(pos);
                    }
                }
                continue;
            }

            // Opening tag: parse name and attributes
            i += 1;
            let mut name = String::new();
            while i < bytes.len() && !bytes[i].is_whitespace() && bytes[i] != '>' && bytes[i] != '/'
            {
                name.push(bytes[i]);
                i += 1;
            }
            let tag = name.to_ascii_lowercase();

            let mut attributes: Vec<(String, String)> = Vec::new();
            let mut self_closing = false;

            while i < bytes.len() && bytes[i] != '>' {
                if bytes[i].is_whitespace() {
                    i += 1;
                    continue;
                }
                if bytes[i] == '/' {
                    self_closing = true;
                    i += 1;
                    continue;
                }
                let mut aname = String::new();
                while i < bytes.len()
                    && !bytes[i].is_whitespace()
                    && bytes[i] != '='
                    && bytes[i] != '>'
                {
                    aname.push(bytes[i]);
                    i += 1;
                }
                while i < bytes.len() && bytes[i].is_whitespace() {
                    i += 1;
                }
                let mut avalue = String::new();
                if i < bytes.len() && bytes[i] == '=' {
                    i += 1;
                    while i < bytes.len() && bytes[i].is_whitespace() {
                        i += 1;
                    }
                    if i < bytes.len() && (bytes[i] == '"' || bytes[i] == '\'') {
                        let quote = bytes[i];
                        i += 1;
                        while i < bytes.len() && bytes[i] != quote {
                            avalue.push(bytes[i]);
                            i += 1;
                        }
                        i += 1;
                    } else {
                        while i < bytes.len() && !bytes[i].is_whitespace() && bytes[i] != '>' {
                            avalue.push(bytes[i]);
                            i += 1;
                        }
                    }
                }
                if !aname.is_empty() {
                    attributes.push((aname.to_ascii_lowercase(), avalue));
                }
            }
            i += 1; // skip '>'

            let depth = open.len();
            let mut node = DomNode::new(NodeType::Element, &tag, "", depth);
            node.attributes = attributes;
            node.parent = open.last().copied();
            let idx = tree.push(node);
            if let Some(&p) = open.last() {
                tree.nodes[p].children.push(idx);
            }

            if !self_closing && !VOID_TAGS.contains(&tag.as_str()) {
                open.push(idx);
            }
        }

        // Flush trailing text
        if !text_buf.trim().is_empty() {
            let depth = open.len();
            let mut node = DomNode::new(NodeType::Text, "", &text_buf, depth);
            node.parent = open.last().copied();
            let idx = tree.push(node);
            if let Some(&p) = open.last() {
                tree.nodes[p].children.push(idx);
            }
        }

        tree
    }

    fn push(&mut self, node: DomNode) -> usize {
        self.nodes.push(node);
        self.nodes.len() - 1
    }

    /// All nodes
    pub fn nodes(&self) -> &[DomNode] {
        &self.nodes
    }

    /// Root node index
    pub fn root(&self) -> usize {
        self.root
    }

    /// Get a node by index
    pub fn get(&self, index: usize) -> Option<&DomNode> {
        self.nodes.get(index)
    }

    /// Set an attribute on a node
    pub fn set_attr(&mut self, index: usize, name: &str, value: &str) -> bool {
        match self.nodes.get_mut(index) {
            Some(node) => {
                node.set_attr(name, value);
                true
            }
            None => false,
        }
    }

    /// Replace the text content of a text node
    pub fn set_text(&mut self, index: usize, text: &str) -> bool {
        match self.nodes.get_mut(index) {
            Some(node) if node.node_type == NodeType::Text => {
                node.text = text.to_string();
                true
            }
            _ => false,
        }
    }

    /// Mutable access to a node
    pub fn get_mut(&mut self, index: usize) -> Option<&mut DomNode> {
        self.nodes.get_mut(index)
    }

    /// Node count
    pub fn len(&self) -> usize {
        self.nodes.len()
    }

    /// Whether the tree is empty
    pub fn is_empty(&self) -> bool {
        self.nodes.len() <= 1
    }

    /// Find elements by tag name
    pub fn find_by_tag(&self, tag: &str) -> Vec<usize> {
        let tag = tag.to_ascii_lowercase();
        self.nodes
            .iter()
            .enumerate()
            .filter(|(_, n)| n.is_tag(&tag))
            .map(|(i, _)| i)
            .collect()
    }

    /// Find elements carrying a given attribute
    pub fn find_by_attr(&self, name: &str) -> Vec<usize> {
        self.nodes
            .iter()
            .enumerate()
            .filter(|(_, n)| n.node_type == NodeType::Element && n.has_attr(name))
            .map(|(i, _)| i)
            .collect()
    }

    /// Find an element by id attribute
    pub fn find_by_id(&self, id: &str) -> Option<usize> {
        self.nodes.iter().position(|n| n.attr("id") == Some(id))
    }

    /// Descendant indices of a node, depth-first
    pub fn descendants(&self, index: usize) -> Vec<usize> {
        let mut out = Vec::new();
        let mut stack = vec![index];
        while let Some(i) = stack.pop() {
            if let Some(node) = self.nodes.get(i) {
                for &c in node.children.iter().rev() {
                    stack.push(c);
                }
                if i != index {
                    out.push(i);
                }
            }
        }
        out
    }

    /// Concatenated visible text of a subtree
    ///
    /// Hidden subtrees (`hidden`, `display: none`, or non-rendered tags) and
    /// their descendants are excluded.
    pub fn text_of(&self, index: usize) -> String {
        let mut parts: Vec<String> = Vec::new();
        let mut stack = vec![index];
        while let Some(i) = stack.pop() {
            let Some(node) = self.nodes.get(i) else {
                continue;
            };
            if node.node_type == NodeType::Element
                && (NON_RENDERED.contains(&node.tag.as_str()) || node.is_hidden_element())
            {
                continue;
            }
            if node.is_meaningful_text() {
                parts.push(node.text.trim().to_string());
            }
            for &c in node.children.iter().rev() {
                stack.push(c);
            }
        }
        parts.join(" ")
    }

    /// Visible text of the whole document
    pub fn visible_text(&self) -> String {
        self.text_of(self.root)
    }

    /// Title of the document, if a `<title>` element exists
    pub fn title(&self) -> Option<String> {
        for idx in self.find_by_tag("title") {
            let text = self.text_of(idx);
            if !text.trim().is_empty() {
                return Some(text.trim().to_string());
            }
        }
        None
    }

    /// All links as (text, href) pairs
    pub fn links(&self) -> Vec<(String, String)> {
        self.find_by_tag("a")
            .into_iter()
            .filter_map(|i| {
                let node = self.get(i)?;
                let href = node.attr("href")?.to_string();
                let text = self.text_of(i);
                Some((text, href))
            })
            .collect()
    }

    /// Whether a node is inside a non-rendered subtree
    pub fn is_hidden(&self, index: usize) -> bool {
        let mut cur = Some(index);
        while let Some(i) = cur {
            let Some(node) = self.nodes.get(i) else {
                return false;
            };
            if node.node_type == NodeType::Element
                && (NON_RENDERED.contains(&node.tag.as_str()) || node.is_hidden_element())
            {
                return true;
            }
            cur = node.parent;
        }
        false
    }
}

impl Default for DomTree {
    fn default() -> Self {
        Self::empty()
    }
}
