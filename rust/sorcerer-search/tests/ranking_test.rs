use sorcerer_core::index::{Document, IndexStore};
use sorcerer_core::{ArcanaRanker, MemoryIndex, QueryConstraints, QueryMode, SearchQuery};
use sorcerer_search::SearchApi;

fn long_body(topic: &str) -> String {
    format!(
        "{} reference material. {} is documented here with enough detail to be useful to a reader. \
         The page covers background, examples, and caveats so that it is not thin content.",
        topic, topic
    )
}

#[tokio::test]
async fn search_results_are_ranked_by_arcana() {
    let mut index = MemoryIndex::new();
    let mut weak = Document::new(long_body("widgets"), "https://weak.example/widgets");
    weak.metadata.trust_score = 0.1;
    let mut strong = Document::new(long_body("widgets"), "https://strong.example/widgets");
    strong.metadata.trust_score = 0.95;
    index.insert(weak).await.unwrap();
    index.insert(strong).await.unwrap();

    let mut ranker = ArcanaRanker::new();
    ranker.set_authority("https://strong.example", 1.0);
    ranker.set_authority("https://weak.example", 0.0);
    let api = SearchApi::with_index(index).with_ranker(ranker);

    let mut query = SearchQuery::new("widgets", QueryMode::Keyword);
    query.constraints = QueryConstraints {
        max_results: 10,
        ..QueryConstraints::default()
    };
    let result = api.search(query).await.unwrap();

    assert_eq!(result.results.len(), 2);
    assert_eq!(result.results[0].source, "https://strong.example/widgets");
    assert!(result.results[0].trust_score > result.results[1].trust_score);
    assert!(result.results[0].metadata.get("arcana").is_some());
}

#[tokio::test]
async fn ranker_is_exposed_for_configuration() {
    let api = SearchApi::new();
    assert_eq!(
        api.ranker().authority_of("https://anything.example"),
        api.ranker().config().default_authority
    );
}
