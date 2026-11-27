//! In-memory index implementation for SPELLBOOK INDEX
//!
//! Provides a thread-safe, in-memory implementation of the IndexStore trait
//! supporting keyword search, document storage, and basic filtering.

use async_trait::async_trait;
use std::collections::HashMap;
use std::sync::Arc;
use tokio::sync::RwLock;

use crate::index::{Document, IndexError, IndexStore, SearchQuery, SearchResult};
use crate::vector::{cosine_similarity, similarity_to_score};

/// In-memory index store with keyword search support
#[derive(Clone)]
pub struct MemoryIndex {
    documents: Arc<RwLock<HashMap<String, Document>>>,
}

impl MemoryIndex {
    /// Create a new empty memory index
    pub fn new() -> Self {
        Self {
            documents: Arc::new(RwLock::new(HashMap::new())),
        }
    }

    /// Get the number of documents in the index
    pub async fn count(&self) -> usize {
        self.documents.read().await.len()
    }

    /// Search documents by keyword (case-insensitive substring match)
    async fn keyword_search(&self, query: &str, limit: usize) -> Vec<SearchResult> {
        let docs = self.documents.read().await;
        let query_lower = query.to_lowercase();
        let terms: Vec<&str> = query_lower.split_whitespace().collect();

        let mut results: Vec<(f32, SearchResult)> = docs
            .values()
            .filter_map(|doc| {
                let content_lower = doc.content.to_lowercase();
                let title_lower = doc.content.to_lowercase();

                // Calculate simple relevance score based on term matches
                let mut score = 0.0f32;
                let mut matched = false;
                for term in &terms {
                    if content_lower.contains(term) {
                        score += 1.0;
                        matched = true;
                    }
                    if title_lower.contains(term) {
                        score += 0.5;
                    }
                }

                if !matched {
                    return None;
                }

                // Normalize score
                let max_score = terms.len() as f32 * 1.5;
                let normalized = if max_score > 0.0 {
                    (score / max_score).min(1.0)
                } else {
                    0.0
                };

                // Apply trust score boost
                let final_score = normalized * 0.7 + doc.metadata.trust_score * 0.3;

                let snippet = if doc.content.len() > 200 {
                    format!("{}...", &doc.content[..200])
                } else {
                    doc.content.clone()
                };

                Some((
                    final_score,
                    SearchResult {
                        id: doc.id.clone(),
                        title: doc.content.lines().next().unwrap_or("Untitled").to_string(),
                        content: snippet,
                        source: doc.metadata.source.clone(),
                        confidence: final_score,
                        trust_score: doc.metadata.trust_score,
                        metadata: serde_json::json!({
                            "tags": doc.metadata.tags,
                            "created_at": doc.metadata.created_at.to_rfc3339(),
                        }),
                    },
                ))
            })
            .collect();

        // Sort by score descending
        results.sort_by(|a, b| b.0.partial_cmp(&a.0).unwrap_or(std::cmp::Ordering::Equal));

        results.into_iter().take(limit).map(|(_, r)| r).collect()
    }
    /// Search documents by embedding similarity.
    ///
    /// Documents without embeddings, or with embeddings of a different
    /// dimension than the query vector, are skipped: comparing mismatched
    /// vectors would produce a meaningless number rather than a poor match.
    async fn vector_search(&self, vector: &[f32], limit: usize) -> Vec<SearchResult> {
        let docs = self.documents.read().await;

        let mut scored: Vec<(f32, SearchResult)> = docs
            .values()
            .filter_map(|doc| {
                let embedding = doc.embeddings.as_deref()?;
                let similarity = cosine_similarity(embedding, vector)?;
                let score = similarity_to_score(similarity);
                Some((score, Self::to_result(doc, score)))
            })
            .collect();

        scored.sort_by(|a, b| b.0.partial_cmp(&a.0).unwrap_or(std::cmp::Ordering::Equal));
        scored.into_iter().take(limit).map(|(_, r)| r).collect()
    }

    /// Build a search result for a document with an explicit relevance score.
    fn to_result(doc: &Document, score: f32) -> SearchResult {
        let snippet = if doc.content.len() > 200 {
            format!("{}...", &doc.content[..200])
        } else {
            doc.content.clone()
        };

        SearchResult {
            id: doc.id.clone(),
            title: doc.content.lines().next().unwrap_or("Untitled").to_string(),
            content: snippet,
            source: doc.metadata.source.clone(),
            confidence: score,
            trust_score: doc.metadata.trust_score,
            metadata: serde_json::json!({
                "tags": doc.metadata.tags,
                "created_at": doc.metadata.created_at.to_rfc3339(),
            }),
        }
    }
}

impl Default for MemoryIndex {
    fn default() -> Self {
        Self::new()
    }
}

#[async_trait]
impl IndexStore for MemoryIndex {
    async fn insert(&mut self, doc: Document) -> Result<String, IndexError> {
        let id = doc.id.clone();
        self.documents.write().await.insert(id.clone(), doc);
        Ok(id)
    }

    async fn search(&self, query: SearchQuery) -> Result<Vec<SearchResult>, IndexError> {
        // A vector query is semantic; text-only queries stay keyword-based.
        let results = match query.vector.as_deref() {
            Some(vector) => self.vector_search(vector, query.limit * 2).await,
            None => self.keyword_search(&query.text, query.limit * 2).await,
        };

        let filtered: Vec<SearchResult> = results
            .into_iter()
            .filter(|r| {
                if let Some(min_trust) = query.min_trust_score {
                    r.trust_score >= min_trust
                } else {
                    true
                }
            })
            .take(query.limit)
            .collect();

        Ok(filtered)
    }

    async fn get(&self, id: &str) -> Result<Option<Document>, IndexError> {
        Ok(self.documents.read().await.get(id).cloned())
    }

    async fn delete(&mut self, id: &str) -> Result<bool, IndexError> {
        Ok(self.documents.write().await.remove(id).is_some())
    }
}
