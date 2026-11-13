use sorcerer_model_runtime::{
    MockProvider, ModelMessage, ModelProvider, ModelRegistry, ModelRequest, ModelRouter,
};

#[tokio::test]
async fn test_mock_provider_complete() {
    let provider = MockProvider::new("mock");
    let req = ModelRequest::new(vec![ModelMessage::user("Hello")], "mock-model".to_string());
    let resp = provider.complete(&req).await.unwrap();
    assert!(resp.content.contains("Hello"));
}

#[tokio::test]
async fn test_registry_complete() {
    let registry = ModelRegistry::new();
    registry
        .register(std::sync::Arc::new(
            MockProvider::new("mock").with_models(vec!["mock-model".to_string()]),
        ))
        .await;
    let req = ModelRequest::new(vec![ModelMessage::user("test")], "mock-model");
    let resp = registry.complete(&req).await.unwrap();
    assert!(!resp.content.is_empty());
}

#[tokio::test]
async fn test_router_default_model() {
    let registry = ModelRegistry::new();
    registry
        .register(std::sync::Arc::new(
            MockProvider::new("mock").with_models(vec!["mock-model".to_string()]),
        ))
        .await;
    let router = ModelRouter::new(registry, "mock-model");
    let req = ModelRequest::new(vec![ModelMessage::user("hi")], "");
    let resp = router.route(req).await.unwrap();
    assert!(!resp.content.is_empty());
}
