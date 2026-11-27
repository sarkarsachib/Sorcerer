//! HTTP request handlers for the VOID SEARCH API.
//!
//! The layer is framework-agnostic: a minimal [`Request`] is translated into
//! calls on [`SearchApi`] and produces a [`Response`]. Authentication is
//! enforced by [`AuthContext`], which requires the `x-user-id` header and
//! rejects requests without it with `401 Unauthorized`.

use std::collections::HashMap;
use std::sync::Arc;

use serde::Deserialize;
use serde_json::{json, Value};
use sorcerer_core::{QueryMode, SearchQuery};
use tokio::sync::Mutex;

use crate::api::SearchApi;

/// Header carrying the authenticated caller identity.
pub const USER_ID_HEADER: &str = "x-user-id";

/// Minimal HTTP request representation.
#[derive(Debug, Clone, Default)]
pub struct Request {
    /// HTTP method (e.g. `GET`, `POST`)
    pub method: String,
    /// Request path, e.g. `/documents/abc`
    pub path: String,
    /// Request headers, stored lowercased
    pub headers: HashMap<String, String>,
    /// Raw request body
    pub body: String,
}

impl Request {
    /// Build a request with a method and path
    pub fn new(method: impl Into<String>, path: impl Into<String>) -> Self {
        Self {
            method: method.into(),
            path: path.into(),
            headers: HashMap::new(),
            body: String::new(),
        }
    }

    /// Attach a header (name is lowercased)
    pub fn with_header(mut self, name: &str, value: impl Into<String>) -> Self {
        self.headers.insert(name.to_ascii_lowercase(), value.into());
        self
    }

    /// Attach a raw body
    pub fn with_body(mut self, body: impl Into<String>) -> Self {
        self.body = body.into();
        self
    }

    /// Read a header case-insensitively
    pub fn header(&self, name: &str) -> Option<&str> {
        self.headers
            .get(&name.to_ascii_lowercase())
            .map(String::as_str)
    }
}

/// Minimal HTTP response representation.
#[derive(Debug, Clone)]
pub struct Response {
    /// HTTP status code
    pub status: u16,
    /// JSON response body
    pub body: Value,
}

impl Response {
    /// A `200 OK` response
    pub fn ok(body: Value) -> Self {
        Self { status: 200, body }
    }

    /// An error response with the given status and message
    pub fn error(status: u16, message: impl Into<String>) -> Self {
        Self {
            status,
            body: json!({ "error": message.into() }),
        }
    }

    /// Whether the response indicates success
    pub fn is_success(&self) -> bool {
        (200..300).contains(&self.status)
    }
}

/// The authenticated caller derived from request headers.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AuthContext {
    /// Identity of the calling user
    pub user_id: String,
}

impl AuthContext {
    /// Authenticate a request, returning `401` when `x-user-id` is absent or blank.
    pub fn from_request(req: &Request) -> Result<Self, Response> {
        match req.header(USER_ID_HEADER) {
            Some(id) if !id.trim().is_empty() => Ok(Self {
                user_id: id.trim().to_string(),
            }),
            _ => Err(Response::error(
                401,
                format!("missing required header: {USER_ID_HEADER}"),
            )),
        }
    }
}

/// Request body for `POST /search`.
#[derive(Debug, Deserialize)]
struct SearchBody {
    text: String,
    #[serde(default)]
    mode: Option<String>,
    #[serde(default)]
    max_results: Option<usize>,
    #[serde(default)]
    min_trust_score: Option<f32>,
}

/// Request body for `POST /crawl`.
#[derive(Debug, Deserialize)]
struct CrawlBody {
    url: String,
}

fn parse_mode(mode: Option<&str>) -> Result<QueryMode, Response> {
    match mode.unwrap_or("keyword").to_ascii_lowercase().as_str() {
        "keyword" => Ok(QueryMode::Keyword),
        "semantic" => Ok(QueryMode::Semantic),
        "graph" => Ok(QueryMode::Graph),
        "time_based" | "timebased" | "time" => Ok(QueryMode::TimeBased),
        "filesystem" | "file_system" => Ok(QueryMode::FileSystem),
        "api" => Ok(QueryMode::API),
        other => Err(Response::error(400, format!("unknown query mode: {other}"))),
    }
}

/// Search API handlers, sharing a single [`SearchApi`] instance.
pub struct SearchHandlers {
    api: Arc<Mutex<SearchApi>>,
}

impl SearchHandlers {
    /// Wrap an existing API instance
    pub fn new(api: Arc<Mutex<SearchApi>>) -> Self {
        Self { api }
    }

    /// Create handlers backed by a fresh in-memory API
    pub fn shared() -> Self {
        Self::new(Arc::new(Mutex::new(SearchApi::new())))
    }

    /// Route an authenticated request to its handler.
    pub async fn handle(&self, req: Request) -> Response {
        let _auth = match AuthContext::from_request(&req) {
            Ok(auth) => auth,
            Err(response) => return response,
        };

        let method = req.method.to_ascii_uppercase();
        let path = req.path.trim_end_matches('/').to_string();

        match (method.as_str(), path.as_str()) {
            ("POST", "/search") | ("GET", "/search") => self.search(&req.body).await,
            ("POST", "/crawl") => self.crawl(&req.body).await,
            ("GET", "/documents/count") => self.document_count().await,
            ("GET", p) if p.starts_with("/documents/") => {
                let id = &p["/documents/".len()..];
                self.get_document(id).await
            }
            ("DELETE", p) if p.starts_with("/documents/") => {
                let id = &p["/documents/".len()..];
                self.delete_document(id).await
            }
            _ => Response::error(404, format!("no route for {method} {}", req.path)),
        }
    }

    /// `POST /search`
    pub async fn search(&self, body: &str) -> Response {
        let parsed: SearchBody = match serde_json::from_str(body) {
            Ok(parsed) => parsed,
            Err(e) => return Response::error(400, format!("invalid request body: {e}")),
        };

        if parsed.text.trim().is_empty() {
            return Response::error(400, "search text must not be empty");
        }

        let mode = match parse_mode(parsed.mode.as_deref()) {
            Ok(mode) => mode,
            Err(response) => return response,
        };

        let mut query = SearchQuery::new(parsed.text, mode);
        query.constraints.max_results = parsed.max_results.unwrap_or(10);
        query.constraints.min_trust_score = parsed.min_trust_score;

        let api = self.api.lock().await;
        match api.search(query).await {
            Ok(result) => Response::ok(json!(result)),
            Err(e) => Response::error(500, e.to_string()),
        }
    }

    /// `POST /crawl`
    pub async fn crawl(&self, body: &str) -> Response {
        let parsed: CrawlBody = match serde_json::from_str(body) {
            Ok(parsed) => parsed,
            Err(e) => return Response::error(400, format!("invalid request body: {e}")),
        };

        let mut api = self.api.lock().await;
        match api.crawl_and_index(&parsed.url).await {
            Ok(id) => Response::ok(json!({ "id": id, "source": parsed.url })),
            Err(e) => Response::error(502, e.to_string()),
        }
    }

    /// `GET /documents/{id}`
    pub async fn get_document(&self, id: &str) -> Response {
        if id.is_empty() {
            return Response::error(400, "document id is required");
        }

        let api = self.api.lock().await;
        match api.get_document(id).await {
            Ok(Some(doc)) => Response::ok(json!(doc)),
            Ok(None) => Response::error(404, format!("document not found: {id}")),
            Err(e) => Response::error(500, e.to_string()),
        }
    }

    /// `DELETE /documents/{id}`
    pub async fn delete_document(&self, id: &str) -> Response {
        if id.is_empty() {
            return Response::error(400, "document id is required");
        }

        let mut api = self.api.lock().await;
        match api.delete_document(id).await {
            Ok(true) => Response::ok(json!({ "deleted": id })),
            Ok(false) => Response::error(404, format!("document not found: {id}")),
            Err(e) => Response::error(500, e.to_string()),
        }
    }

    /// `GET /documents/count`
    pub async fn document_count(&self) -> Response {
        let api = self.api.lock().await;
        Response::ok(json!({ "count": api.document_count().await }))
    }
}

impl Default for SearchHandlers {
    fn default() -> Self {
        Self::shared()
    }
}
