//! Tests for the VOID SEARCH API HTTP handler layer.

use sorcerer_core::{Document, IndexStore, MemoryIndex};
use sorcerer_search::handlers::{AuthContext, Request, SearchHandlers, USER_ID_HEADER};
use sorcerer_search::SearchApi;
use std::sync::Arc;
use tokio::sync::Mutex;

fn authed(method: &str, path: &str) -> Request {
    Request::new(method, path).with_header(USER_ID_HEADER, "user-1")
}

#[tokio::test]
async fn rejects_missing_user_id_header() {
    let handlers = SearchHandlers::shared();
    let response = handlers
        .handle(Request::new("GET", "/documents/count"))
        .await;

    assert_eq!(response.status, 401);
    assert!(response
        .body
        .get("error")
        .and_then(|v| v.as_str())
        .unwrap()
        .contains(USER_ID_HEADER));
}

#[tokio::test]
async fn rejects_blank_user_id_header() {
    let handlers = SearchHandlers::shared();
    let response = handlers
        .handle(Request::new("GET", "/documents/count").with_header(USER_ID_HEADER, "   "))
        .await;

    assert_eq!(response.status, 401);
}

#[tokio::test]
async fn auth_context_is_case_insensitive_and_trims() {
    let req = Request::new("GET", "/x").with_header("X-User-Id", "  alice  ");
    let auth = AuthContext::from_request(&req).expect("should authenticate");
    assert_eq!(auth.user_id, "alice");
}

#[tokio::test]
async fn document_count_requires_auth_then_succeeds() {
    let handlers = SearchHandlers::shared();

    let unauthorized = handlers
        .handle(Request::new("GET", "/documents/count"))
        .await;
    assert_eq!(unauthorized.status, 401);

    let response = handlers.handle(authed("GET", "/documents/count")).await;
    assert_eq!(response.status, 200);
    assert_eq!(response.body["count"], 0);
}

#[tokio::test]
async fn search_finds_indexed_documents() {
    let mut index = MemoryIndex::new();
    let mut doc = Document::new("Rust ownership and borrowing", "https://example.com/rust");
    doc.metadata.trust_score = 0.9;
    index.insert(doc).await.expect("insert should succeed");

    let handlers = SearchHandlers::new(Arc::new(Mutex::new(SearchApi::with_index(index))));
    let body = r#"{"text":"ownership","max_results":5,"min_trust_score":0.5}"#;
    let response = handlers
        .handle(authed("POST", "/search").with_body(body))
        .await;

    assert_eq!(response.status, 200);
    assert_eq!(response.body["total_count"], 1);
    // The stored trust score is an ARCANA input signal; the returned score is
    // the final ARCANA rank score and carries its own breakdown.
    let trust = response.body["results"][0]["trust_score"]
        .as_f64()
        .expect("trust score should be numeric");
    assert!((0.0..=1.0).contains(&trust), "score out of range: {trust}");
    assert!(trust > 0.0, "score should be positive: {trust}");
    assert!(
        response.body["results"][0]["metadata"]["arcana"]["score"].is_number(),
        "ranking breakdown should be attached"
    );
}

#[tokio::test]
async fn search_rejects_empty_text_and_bad_mode() {
    let handlers = SearchHandlers::shared();

    let empty = handlers
        .handle(authed("POST", "/search").with_body(r#"{"text":"  "}"#))
        .await;
    assert_eq!(empty.status, 400);

    let bad_mode = handlers
        .handle(authed("POST", "/search").with_body(r#"{"text":"x","mode":"telepathy"}"#))
        .await;
    assert_eq!(bad_mode.status, 400);

    let bad_json = handlers
        .handle(authed("POST", "/search").with_body("not json"))
        .await;
    assert_eq!(bad_json.status, 400);
}

#[tokio::test]
async fn get_and_delete_document_round_trip() {
    let mut index = MemoryIndex::new();
    let doc = Document::new("ephemeral note", "https://example.com/note");
    let id = doc.id.clone();
    index.insert(doc).await.expect("insert");

    let handlers = SearchHandlers::new(Arc::new(Mutex::new(SearchApi::with_index(index))));

    let fetched = handlers
        .handle(authed("GET", &format!("/documents/{id}")))
        .await;
    assert_eq!(fetched.status, 200);
    assert_eq!(fetched.body["id"], id);

    let deleted = handlers
        .handle(authed("DELETE", &format!("/documents/{id}")))
        .await;
    assert_eq!(deleted.status, 200);

    let missing = handlers
        .handle(authed("GET", &format!("/documents/{id}")))
        .await;
    assert_eq!(missing.status, 404);
}

#[tokio::test]
async fn unknown_route_returns_404_for_authenticated_caller() {
    let handlers = SearchHandlers::shared();
    let response = handlers.handle(authed("GET", "/nope")).await;
    assert_eq!(response.status, 404);
    assert!(!response.is_success());
}

#[tokio::test]
async fn crawl_rejects_invalid_url() {
    let handlers = SearchHandlers::shared();
    let response = handlers
        .handle(authed("POST", "/crawl").with_body(r#"{"url":"not a url"}"#))
        .await;
    assert_eq!(response.status, 502);
    assert!(!response.body["error"].as_str().unwrap().is_empty());
}
