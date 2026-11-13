use sorcerer_core::{Document, IndexSearchQuery, IndexStore, MemoryIndex};

#[tokio::test]
async fn test_memory_index_insert_and_get() {
    let mut index = MemoryIndex::new();
    let doc = Document::new("Hello world test content", "http://example.com");
    let id = doc.id.clone();
    let result_id = index.insert(doc).await.unwrap();
    assert_eq!(result_id, id);

    let retrieved = index.get(&id).await.unwrap();
    assert!(retrieved.is_some());
    assert!(retrieved.unwrap().content.contains("Hello world"));
}

#[tokio::test]
async fn test_memory_index_search() {
    let mut index = MemoryIndex::new();
    index
        .insert(Document::new(
            "Rust programming language",
            "http://rust-lang.org",
        ))
        .await
        .unwrap();
    index
        .insert(Document::new(
            "Python programming language",
            "http://python.org",
        ))
        .await
        .unwrap();
    index
        .insert(Document::new(
            "Cooking recipes for dinner",
            "http://recipes.com",
        ))
        .await
        .unwrap();

    let query = IndexSearchQuery {
        text: "programming language".to_string(),
        limit: 10,
        min_trust_score: None,
        vector: None,
    };
    let results = index.search(query).await.unwrap();
    assert_eq!(results.len(), 2);
}

#[tokio::test]
async fn test_memory_index_delete() {
    let mut index = MemoryIndex::new();
    let doc = Document::new("Test content", "http://example.com");
    let id = doc.id.clone();
    index.insert(doc).await.unwrap();

    let deleted = index.delete(&id).await.unwrap();
    assert!(deleted);

    let retrieved = index.get(&id).await.unwrap();
    assert!(retrieved.is_none());
}

#[tokio::test]
async fn test_memory_index_count() {
    let mut index = MemoryIndex::new();
    assert_eq!(index.count().await, 0);

    index
        .insert(Document::new("Doc 1", "http://example.com/1"))
        .await
        .unwrap();
    index
        .insert(Document::new("Doc 2", "http://example.com/2"))
        .await
        .unwrap();
    assert_eq!(index.count().await, 2);
}

#[tokio::test]
async fn test_memory_index_min_trust_score_filter() {
    let mut index = MemoryIndex::new();
    let mut doc1 = Document::new("High trust content", "http://example.com/1");
    doc1.metadata.trust_score = 0.9;
    index.insert(doc1).await.unwrap();

    let mut doc2 = Document::new("Low trust content", "http://example.com/2");
    doc2.metadata.trust_score = 0.1;
    index.insert(doc2).await.unwrap();

    let query = IndexSearchQuery {
        text: "content".to_string(),
        limit: 10,
        min_trust_score: Some(0.5),
        vector: None,
    };
    let results = index.search(query).await.unwrap();
    assert_eq!(results.len(), 1);
    assert!(results[0].content.contains("High trust"));
}
