//! Concrete agent implementations for the Singularity Core
//!
//! Each agent specializes in a different aspect of research and reasoning.

use async_trait::async_trait;
use sorcerer_core::memory_index::MemoryIndex;
use sorcerer_core::{
    Agent, AgentError, AgentResult, AgentType, ExecutionStatus, IndexStore, Memory, Task,
};
use sorcerer_crawler::Crawler;
use sorcerer_model_runtime::{ModelMessage, ModelRequest, ModelRouter};
use std::sync::Arc;
use tokio::sync::Mutex;

/// Scout agent: discovers and crawls content
pub struct ScoutAgent {
    name: String,
    memory: Memory,
    crawler: Crawler,
    index: Arc<Mutex<MemoryIndex>>,
}

impl ScoutAgent {
    pub fn new(name: impl Into<String>, index: Arc<Mutex<MemoryIndex>>) -> Self {
        Self {
            name: name.into(),
            memory: Memory::new(),
            crawler: Crawler::new(),
            index,
        }
    }

    pub fn with_user_agent(mut self, ua: impl Into<String>) -> Self {
        self.crawler.user_agent = ua.into();
        self
    }
}

#[async_trait]
impl Agent for ScoutAgent {
    fn name(&self) -> &str {
        &self.name
    }

    fn agent_type(&self) -> AgentType {
        AgentType::Scout
    }

    async fn execute(&mut self, task: Task) -> Result<AgentResult, AgentError> {
        let start = std::time::Instant::now();
        // Extract URLs from query (simple heuristic: whitespace-separated tokens starting with http)
        let urls: Vec<&str> = task
            .query
            .split_whitespace()
            .filter(|t| t.starts_with("http://") || t.starts_with("https://"))
            .collect();

        let mut crawled = 0usize;
        let mut errors = Vec::new();
        for url in &urls {
            match self.crawler.crawl(url).await {
                Ok(doc) => {
                    let mut idx = self.index.lock().await;
                    if idx.insert(doc).await.is_ok() {
                        crawled += 1;
                    }
                }
                Err(e) => errors.push(format!("{}: {}", url, e)),
            }
        }

        // If no URLs, treat query as search term and record in memory
        self.memory
            .context
            .insert("last_query".to_string(), serde_json::json!(task.query));
        self.memory
            .context
            .insert("crawled_count".to_string(), serde_json::json!(crawled));

        let output = serde_json::json!({
            "crawled": crawled,
            "urls_attempted": urls.len(),
            "errors": errors,
        });

        Ok(AgentResult {
            task_id: task.id,
            status: if errors.is_empty() || crawled > 0 {
                ExecutionStatus::Success
            } else {
                ExecutionStatus::Failed(errors.join("; "))
            },
            output,
            confidence: if crawled > 0 { 0.8 } else { 0.3 },
            execution_time_ms: start.elapsed().as_millis() as u64,
        })
    }

    fn memory(&self) -> &Memory {
        &self.memory
    }
}

/// Analyst agent: analyzes search results and extracts claims/evidence
pub struct AnalystAgent {
    name: String,
    memory: Memory,
    model: Option<ModelRouter>,
}

impl AnalystAgent {
    pub fn new(name: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            memory: Memory::new(),
            model: None,
        }
    }

    pub fn with_model(mut self, router: ModelRouter) -> Self {
        self.model = Some(router);
        self
    }
}

#[async_trait]
impl Agent for AnalystAgent {
    fn name(&self) -> &str {
        &self.name
    }

    fn agent_type(&self) -> AgentType {
        AgentType::Analyst
    }

    async fn execute(&mut self, task: Task) -> Result<AgentResult, AgentError> {
        let start = std::time::Instant::now();

        // Use model if available to analyze; otherwise produce heuristic analysis
        let analysis = if let Some(router) = &self.model {
            let req = ModelRequest::new(
                vec![
                    ModelMessage::system(
                        "You are an analyst. Analyze the query and provide insights.",
                    ),
                    ModelMessage::user(&task.query),
                ],
                router.default_model().to_string(),
            );
            match router.route(req).await {
                Ok(resp) => resp.content,
                Err(e) => format!("Model error: {}; falling back to heuristic", e),
            }
        } else {
            format!("Heuristic analysis of: {}", task.query)
        };

        self.memory
            .context
            .insert("last_analysis".to_string(), serde_json::json!(analysis));

        let output = serde_json::json!({
            "analysis": analysis,
            "query": task.query,
        });

        Ok(AgentResult {
            task_id: task.id,
            status: ExecutionStatus::Success,
            output,
            confidence: 0.7,
            execution_time_ms: start.elapsed().as_millis() as u64,
        })
    }

    fn memory(&self) -> &Memory {
        &self.memory
    }
}

/// Verifier agent: verifies claims and facts
pub struct VerifierAgent {
    name: String,
    memory: Memory,
}

impl VerifierAgent {
    pub fn new(name: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            memory: Memory::new(),
        }
    }
}

#[async_trait]
impl Agent for VerifierAgent {
    fn name(&self) -> &str {
        &self.name
    }

    fn agent_type(&self) -> AgentType {
        AgentType::Verifier
    }

    async fn execute(&mut self, task: Task) -> Result<AgentResult, AgentError> {
        let start = std::time::Instant::now();

        // Parse claim from query
        let claim = task.query.clone();
        // Heuristic verification: claims with sources are more likely verified
        let has_source = claim.contains("http://") || claim.contains("https://");
        let verified = has_source;
        let confidence = if verified { 0.75 } else { 0.4 };

        self.memory.context.insert(
            "last_verification".to_string(),
            serde_json::json!({"claim": claim, "verified": verified}),
        );

        let output = serde_json::json!({
            "claim": claim,
            "verified": verified,
            "confidence": confidence,
            "issues": if verified { Vec::<String>::new() } else { vec!["No source provided".to_string()] },
        });

        Ok(AgentResult {
            task_id: task.id,
            status: ExecutionStatus::Success,
            output,
            confidence,
            execution_time_ms: start.elapsed().as_millis() as u64,
        })
    }

    fn memory(&self) -> &Memory {
        &self.memory
    }
}

/// Executor agent: executes actions based on results
pub struct ExecutorAgent {
    name: String,
    memory: Memory,
}

impl ExecutorAgent {
    pub fn new(name: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            memory: Memory::new(),
        }
    }
}

#[async_trait]
impl Agent for ExecutorAgent {
    fn name(&self) -> &str {
        &self.name
    }

    fn agent_type(&self) -> AgentType {
        AgentType::Executor
    }

    async fn execute(&mut self, task: Task) -> Result<AgentResult, AgentError> {
        let start = std::time::Instant::now();

        // Record action
        self.memory
            .context
            .insert("last_action".to_string(), serde_json::json!(task.query));

        let output = serde_json::json!({
            "action": task.query,
            "executed": true,
            "result": "Action recorded",
        });

        Ok(AgentResult {
            task_id: task.id,
            status: ExecutionStatus::Success,
            output,
            confidence: 0.9,
            execution_time_ms: start.elapsed().as_millis() as u64,
        })
    }

    fn memory(&self) -> &Memory {
        &self.memory
    }
}

/// Memory agent: manages long-term context and retrieval
pub struct MemoryAgent {
    name: String,
    memory: Memory,
    store: Arc<Mutex<MemoryIndex>>,
}

impl MemoryAgent {
    pub fn new(name: impl Into<String>, store: Arc<Mutex<MemoryIndex>>) -> Self {
        Self {
            name: name.into(),
            memory: Memory::new(),
            store,
        }
    }
}

#[async_trait]
impl Agent for MemoryAgent {
    fn name(&self) -> &str {
        &self.name
    }

    fn agent_type(&self) -> AgentType {
        AgentType::Memory
    }

    async fn execute(&mut self, task: Task) -> Result<AgentResult, AgentError> {
        let start = std::time::Instant::now();

        // Store the query as a document in the index
        let doc = sorcerer_core::Document::new(&task.query, "memory-agent");
        let mut store = self.store.lock().await;
        let id = store
            .insert(doc)
            .await
            .map_err(|e| AgentError::ExecutionFailed(e.to_string()))?;

        self.memory
            .context
            .insert("last_stored".to_string(), serde_json::json!(id));

        let output = serde_json::json!({
            "stored_id": id,
            "query": task.query,
        });

        Ok(AgentResult {
            task_id: task.id,
            status: ExecutionStatus::Success,
            output,
            confidence: 1.0,
            execution_time_ms: start.elapsed().as_millis() as u64,
        })
    }

    fn memory(&self) -> &Memory {
        &self.memory
    }
}
