//! VOID SEARCH API - Raw, uncensored search layer

use sorcerer_core::{
    ArcanaRanker, IndexSearchQuery, IndexStore, MemoryIndex, QueryResult, SearchQuery,
    SorcererError,
};
use sorcerer_crawler::Crawler;
use uuid::Uuid;

/// VOID SEARCH API - Provides raw access to search data
pub struct SearchApi {
    index: MemoryIndex,
    crawler: Crawler,
    ranker: ArcanaRanker,
}

impl SearchApi {
    /// Create a new Search API instance
    pub fn new() -> Self {
        Self {
            index: MemoryIndex::new(),
            crawler: Crawler::new(),
            ranker: ArcanaRanker::new(),
        }
    }

    /// Create a new Search API instance with a custom index
    pub fn with_index(index: MemoryIndex) -> Self {
        Self {
            index,
            crawler: Crawler::new(),
            ranker: ArcanaRanker::new(),
        }
    }

    /// Use a custom ARCANA ranker
    pub fn with_ranker(mut self, ranker: ArcanaRanker) -> Self {
        self.ranker = ranker;
        self
    }

    /// The ranker applied to every result set
    pub fn ranker(&self) -> &ArcanaRanker {
        &self.ranker
    }

    /// Execute a search query
    pub async fn search(&self, query: SearchQuery) -> Result<QueryResult, SorcererError> {
        let start = std::time::Instant::now();

        // Search the index
        let index_query = IndexSearchQuery {
            text: query.text.clone(),
            limit: if query.constraints.max_results > 0 {
                query.constraints.max_results
            } else {
                10
            },
            min_trust_score: query.constraints.min_trust_score,
            vector: None,
        };

        let results = self
            .index
            .search(index_query)
            .await
            .map_err(|e| SorcererError::IndexError(e.to_string()))?;

        // Convert index results to search results
        let mut query_result = QueryResult::new(Uuid::new_v4().to_string());
        for r in self.ranker.rank(results) {
            query_result.add_result(sorcerer_core::SearchResult {
                id: r.id,
                title: r.title,
                content: r.content,
                source: r.source,
                confidence: r.confidence,
                trust_score: r.trust_score,
                metadata: r.metadata,
            });
        }

        query_result.execution_time_ms = start.elapsed().as_millis() as u64;
        Ok(query_result)
    }

    /// Crawl a URL and index its content
    pub async fn crawl_and_index(&mut self, url: &str) -> Result<String, SorcererError> {
        let doc = self.crawler.crawl(url).await?;
        let id = doc.id.clone();
        self.index
            .insert(doc)
            .await
            .map_err(|e| SorcererError::IndexError(e.to_string()))?;
        Ok(id)
    }

    /// Get a document by ID
    pub async fn get_document(
        &self,
        id: &str,
    ) -> Result<Option<sorcerer_core::Document>, SorcererError> {
        self.index
            .get(id)
            .await
            .map_err(|e| SorcererError::IndexError(e.to_string()))
    }

    /// Delete a document by ID
    pub async fn delete_document(&mut self, id: &str) -> Result<bool, SorcererError> {
        self.index
            .delete(id)
            .await
            .map_err(|e| SorcererError::IndexError(e.to_string()))
    }

    /// Get the number of indexed documents
    pub async fn document_count(&self) -> usize {
        self.index.count().await
    }
}

impl Default for SearchApi {
    fn default() -> Self {
        Self::new()
    }
}
