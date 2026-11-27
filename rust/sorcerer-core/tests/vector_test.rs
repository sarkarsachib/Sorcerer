use sorcerer_core::index::{Document, IndexStore, SearchQuery};
use sorcerer_core::vector::{cosine_similarity, similarity_to_score};
use sorcerer_core::MemoryIndex;

fn embedded(content: &str, embedding: Vec<f32>) -> Document {
    let mut doc = Document::new(content, "https://example.com/doc");
    doc.embeddings = Some(embedding);
    doc
}

#[test]
fn cosine_similarity_of_identical_vectors_is_one() {
    let sim = cosine_similarity(&[1.0, 2.0, 3.0], &[1.0, 2.0, 3.0]).unwrap();
    assert!((sim - 1.0).abs() < 1e-6, "{sim}");
}

#[test]
fn cosine_similarity_is_scale_invariant() {
    let a = cosine_similarity(&[1.0, 0.0], &[1.0, 0.0]).unwrap();
    let b = cosine_similarity(&[1.0, 0.0], &[50.0, 0.0]).unwrap();
    assert!((a - b).abs() < 1e-6);
}

#[test]
fn cosine_similarity_handles_orthogonal_and_opposed_vectors() {
    let orthogonal = cosine_similarity(&[1.0, 0.0], &[0.0, 1.0]).unwrap();
    assert!(orthogonal.abs() < 1e-6);

    let opposed = cosine_similarity(&[1.0, 0.0], &[-1.0, 0.0]).unwrap();
    assert!((opposed + 1.0).abs() < 1e-6);
}

#[test]
fn cosine_similarity_rejects_incomparable_input() {
    assert!(cosine_similarity(&[], &[]).is_none());
    assert!(cosine_similarity(&[1.0, 2.0], &[1.0]).is_none());
    assert!(cosine_similarity(&[0.0, 0.0], &[1.0, 0.0]).is_none());
}

#[test]
fn similarity_score_never_rewards_opposed_vectors() {
    assert_eq!(similarity_to_score(1.0), 1.0);
    assert_eq!(similarity_to_score(0.0), 0.0);
    assert_eq!(similarity_to_score(-1.0), 0.0);
    assert_eq!(similarity_to_score(2.0), 1.0);
}

#[tokio::test]
async fn vector_query_orders_by_similarity() {
    let mut index = MemoryIndex::new();
    let near = embedded("near neighbour", vec![1.0, 0.0, 0.0]);
    let far = embedded("far neighbour", vec![0.0, 1.0, 0.0]);
    let near_id = near.id.clone();
    let far_id = far.id.clone();
    index.insert(near).await.unwrap();
    index.insert(far).await.unwrap();

    let query = SearchQuery {
        text: String::new(),
        limit: 10,
        min_trust_score: None,
        vector: Some(vec![0.9, 0.1, 0.0]),
    };
    let results = index.search(query).await.unwrap();

    assert_eq!(results.len(), 2);
    assert_eq!(results[0].id, near_id);
    assert_eq!(results[1].id, far_id);
    assert!(results[0].confidence > results[1].confidence);
}

#[tokio::test]
async fn vector_query_skips_documents_without_embeddings() {
    let mut index = MemoryIndex::new();
    index
        .insert(embedded("has embedding", vec![1.0, 0.0]))
        .await
        .unwrap();
    index
        .insert(Document::new("no embedding", "https://example.com/plain"))
        .await
        .unwrap();
    index
        .insert(embedded("wrong dimension", vec![1.0, 0.0, 0.0]))
        .await
        .unwrap();

    let query = SearchQuery {
        text: String::new(),
        limit: 10,
        min_trust_score: None,
        vector: Some(vec![1.0, 0.0]),
    };
    let results = index.search(query).await.unwrap();

    assert_eq!(results.len(), 1);
    assert_eq!(results[0].content, "has embedding");
}

#[tokio::test]
async fn vector_query_respects_trust_filter_and_limit() {
    let mut index = MemoryIndex::new();
    let mut low = embedded("low trust", vec![1.0, 0.0]);
    low.metadata.trust_score = 0.1;
    let mut high = embedded("high trust", vec![1.0, 0.0]);
    high.metadata.trust_score = 0.9;
    index.insert(low).await.unwrap();
    index.insert(high).await.unwrap();

    let filtered = index
        .search(SearchQuery {
            text: String::new(),
            limit: 10,
            min_trust_score: Some(0.5),
            vector: Some(vec![1.0, 0.0]),
        })
        .await
        .unwrap();
    assert_eq!(filtered.len(), 1);
    assert_eq!(filtered[0].content, "high trust");

    let limited = index
        .search(SearchQuery {
            text: String::new(),
            limit: 1,
            min_trust_score: None,
            vector: Some(vec![1.0, 0.0]),
        })
        .await
        .unwrap();
    assert_eq!(limited.len(), 1);
}

#[tokio::test]
async fn text_query_still_uses_keywords() {
    let mut index = MemoryIndex::new();
    index
        .insert(Document::new(
            "Rust ownership model",
            "https://example.com/rust",
        ))
        .await
        .unwrap();

    let results = index.search(SearchQuery::new("ownership")).await.unwrap();
    assert_eq!(results.len(), 1);
}
