//! Research graph: claims, evidence, entities, relationships

use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use uuid::Uuid;

/// A node in the research graph
#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum GraphNode {
    Entity {
        id: String,
        name: String,
        entity_type: String,
    },
    Claim {
        id: String,
        statement: String,
        confidence: f32,
    },
    Evidence {
        id: String,
        content: String,
        source_url: Option<String>,
        confidence: f32,
    },
    Document {
        id: String,
        title: String,
        source: String,
    },
}

impl GraphNode {
    pub fn id(&self) -> &str {
        match self {
            GraphNode::Entity { id, .. } => id,
            GraphNode::Claim { id, .. } => id,
            GraphNode::Evidence { id, .. } => id,
            GraphNode::Document { id, .. } => id,
        }
    }
}

/// Type of relationship between nodes
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub enum RelationType {
    Supports,
    Contradicts,
    Mentions,
    DerivedFrom,
    RelatedTo,
}

/// An edge in the research graph
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GraphEdge {
    pub id: String,
    pub from: String,
    pub to: String,
    pub relation: RelationType,
    pub weight: f32,
}

/// Research graph tracking claims, evidence, entities, relationships
pub struct ResearchGraph {
    nodes: HashMap<String, GraphNode>,
    edges: Vec<GraphEdge>,
    /// Adjacency list for traversal
    adjacency: HashMap<String, Vec<String>>,
}

impl ResearchGraph {
    pub fn new() -> Self {
        Self {
            nodes: HashMap::new(),
            edges: Vec::new(),
            adjacency: HashMap::new(),
        }
    }

    /// Add a node
    pub fn add_node(&mut self, node: GraphNode) -> String {
        let id = node.id().to_string();
        self.nodes.insert(id.clone(), node);
        self.adjacency.entry(id.clone()).or_default();
        id
    }

    /// Add an edge between two nodes
    pub fn add_edge(
        &mut self,
        from: &str,
        to: &str,
        relation: RelationType,
        weight: f32,
    ) -> String {
        let edge = GraphEdge {
            id: Uuid::new_v4().to_string(),
            from: from.to_string(),
            to: to.to_string(),
            relation,
            weight,
        };
        let id = edge.id.clone();
        self.edges.push(edge);
        self.adjacency
            .entry(from.to_string())
            .or_default()
            .push(to.to_string());
        id
    }

    /// Get a node by ID
    pub fn get_node(&self, id: &str) -> Option<&GraphNode> {
        self.nodes.get(id)
    }

    /// Get all nodes of a type
    pub fn nodes_of_type(&self, type_name: &str) -> Vec<&GraphNode> {
        self.nodes
            .values()
            .filter(|n| match n {
                GraphNode::Entity { .. } => type_name == "entity",
                GraphNode::Claim { .. } => type_name == "claim",
                GraphNode::Evidence { .. } => type_name == "evidence",
                GraphNode::Document { .. } => type_name == "document",
            })
            .collect()
    }

    /// Get neighbors of a node
    pub fn neighbors(&self, id: &str) -> Vec<&GraphNode> {
        self.adjacency
            .get(id)
            .map(|ids| ids.iter().filter_map(|i| self.nodes.get(i)).collect())
            .unwrap_or_default()
    }

    /// Find claims supported by evidence
    pub fn supported_claims(&self) -> Vec<(&GraphNode, Vec<&GraphNode>)> {
        let mut result = Vec::new();
        for node in self.nodes.values() {
            if let GraphNode::Claim { .. } = node {
                let supporting: Vec<&GraphNode> = self
                    .edges
                    .iter()
                    .filter(|e| e.from == node.id() && e.relation == RelationType::Supports)
                    .filter_map(|e| self.nodes.get(&e.to))
                    .collect();
                if !supporting.is_empty() {
                    result.push((node, supporting));
                }
            }
        }
        result
    }

    /// Detect contradictions
    pub fn contradictions(&self) -> Vec<(&GraphNode, &GraphNode)> {
        let mut result = Vec::new();
        for edge in &self.edges {
            if edge.relation == RelationType::Contradicts {
                if let (Some(a), Some(b)) = (self.nodes.get(&edge.from), self.nodes.get(&edge.to)) {
                    result.push((a, b));
                }
            }
        }
        result
    }

    /// Node count
    pub fn node_count(&self) -> usize {
        self.nodes.len()
    }

    /// Edge count
    pub fn edge_count(&self) -> usize {
        self.edges.len()
    }

    /// Traverse from a node up to depth
    pub fn traverse(&self, start: &str, depth: usize) -> Vec<String> {
        let mut visited = std::collections::HashSet::new();
        let mut result = Vec::new();
        let mut queue = std::collections::VecDeque::new();
        queue.push_back((start.to_string(), 0usize));
        visited.insert(start.to_string());

        while let Some((id, d)) = queue.pop_front() {
            if d > depth {
                continue;
            }
            result.push(id.clone());
            if let Some(neighbors) = self.adjacency.get(&id) {
                for n in neighbors {
                    if !visited.contains(n) && d < depth {
                        visited.insert(n.clone());
                        queue.push_back((n.clone(), d + 1));
                    }
                }
            }
        }
        result
    }
}

impl Default for ResearchGraph {
    fn default() -> Self {
        Self::new()
    }
}
