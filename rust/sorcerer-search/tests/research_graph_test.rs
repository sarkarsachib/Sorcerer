use sorcerer_search::{GraphNode, RelationType, ResearchGraph};

#[test]
fn test_add_node_and_count() {
    let mut g = ResearchGraph::new();
    let id = g.add_node(GraphNode::Claim {
        id: "c1".to_string(),
        statement: "Rust is fast".to_string(),
        confidence: 0.9,
    });
    assert_eq!(id, "c1");
    assert_eq!(g.node_count(), 1);
}

#[test]
fn test_add_edge_and_neighbors() {
    let mut g = ResearchGraph::new();
    g.add_node(GraphNode::Claim {
        id: "c1".to_string(),
        statement: "claim".to_string(),
        confidence: 0.5,
    });
    g.add_node(GraphNode::Evidence {
        id: "e1".to_string(),
        content: "evidence".to_string(),
        source_url: None,
        confidence: 0.8,
    });
    g.add_edge("c1", "e1", RelationType::Supports, 1.0);
    assert_eq!(g.edge_count(), 1);
    let neighbors = g.neighbors("c1");
    assert_eq!(neighbors.len(), 1);
}

#[test]
fn test_supported_claims() {
    let mut g = ResearchGraph::new();
    g.add_node(GraphNode::Claim {
        id: "c1".to_string(),
        statement: "claim".to_string(),
        confidence: 0.5,
    });
    g.add_node(GraphNode::Evidence {
        id: "e1".to_string(),
        content: "ev".to_string(),
        source_url: None,
        confidence: 0.8,
    });
    g.add_edge("c1", "e1", RelationType::Supports, 1.0);
    let supported = g.supported_claims();
    assert_eq!(supported.len(), 1);
}

#[test]
fn test_traverse() {
    let mut g = ResearchGraph::new();
    g.add_node(GraphNode::Entity {
        id: "a".to_string(),
        name: "A".to_string(),
        entity_type: "thing".to_string(),
    });
    g.add_node(GraphNode::Entity {
        id: "b".to_string(),
        name: "B".to_string(),
        entity_type: "thing".to_string(),
    });
    g.add_edge("a", "b", RelationType::RelatedTo, 1.0);
    let visited = g.traverse("a", 1);
    assert!(visited.contains(&"a".to_string()));
    assert!(visited.contains(&"b".to_string()));
}
