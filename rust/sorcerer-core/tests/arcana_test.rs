use chrono::{Duration, Utc};
use sorcerer_core::arcana::{repetition_ratio, ArcanaRanker, RankConfig, RankSignals};
use sorcerer_core::index::SearchResult;

fn result(id: &str, source: &str, content: &str, confidence: f32, trust: f32) -> SearchResult {
    SearchResult {
        id: id.to_string(),
        title: "Title".to_string(),
        content: content.to_string(),
        source: source.to_string(),
        confidence,
        trust_score: trust,
        metadata: serde_json::json!({
            "tags": [],
            "created_at": Utc::now().to_rfc3339(),
        }),
    }
}

fn signals() -> RankSignals {
    RankSignals {
        relevance: 1.0,
        source_trust: 1.0,
        authority: 1.0,
        updated_at: Utc::now(),
        corroborations: 3,
        content_len: 5_000,
        repetition_ratio: 0.0,
        tag_count: 3,
    }
}

#[test]
fn perfect_signals_score_one() {
    let ranker = ArcanaRanker::new();
    let score = ranker.score_at(&signals(), Utc::now());
    assert!((score.score - 1.0).abs() < 1e-6, "{}", score.score);
    assert!(score.penalties.is_empty());
}

#[test]
fn score_breakdown_matches_weights() {
    let ranker = ArcanaRanker::new();
    let now = Utc::now();
    let score = ranker.score_at(&signals(), now);
    let w = &ranker.config().weights;
    assert!((score.relevance - w.relevance).abs() < 1e-6);
    assert!((score.source_trust - w.source_trust).abs() < 1e-6);
    assert!((score.authority - w.authority).abs() < 1e-6);
    assert!((score.freshness - w.freshness).abs() < 1e-6);
    assert!((score.corroboration - w.corroboration).abs() < 1e-6);
    let sum = score.relevance
        + score.source_trust
        + score.authority
        + score.freshness
        + score.corroboration;
    assert!((sum - score.score).abs() < 1e-6);
}

#[test]
fn freshness_halves_at_half_life() {
    let ranker = ArcanaRanker::new();
    let now = Utc::now();
    let half_life = ranker.config().freshness_half_life_days as i64;
    let aged = now - Duration::days(half_life);

    let fresh = ranker.freshness(now, now);
    let old = ranker.freshness(aged, now);
    assert!((fresh - 1.0).abs() < 1e-6);
    assert!((old - 0.5).abs() < 1e-3, "{old}");
}

#[test]
fn stale_documents_rank_below_fresh_ones() {
    let ranker = ArcanaRanker::new();
    let now = Utc::now();

    let mut old = signals();
    old.updated_at = now - Duration::days(1_000);
    let mut new = signals();
    new.updated_at = now;

    let old_score = ranker.score_at(&old, now).score;
    let new_score = ranker.score_at(&new, now).score;
    assert!(new_score > old_score, "{new_score} !> {old_score}");
}

#[test]
fn thin_content_is_penalized() {
    let ranker = ArcanaRanker::new();
    let now = Utc::now();

    let full = ranker.score_at(&signals(), now);
    let mut thin = signals();
    thin.content_len = 20;
    let thin = ranker.score_at(&thin, now);

    assert_eq!(thin.penalties.len(), 1);
    assert_eq!(thin.penalties[0].reason, "thin_content");
    assert!(thin.score < full.score);
}

#[test]
fn keyword_stuffing_is_penalized_harder_than_thin_content() {
    let ranker = ArcanaRanker::new();
    let now = Utc::now();

    let mut stuffed = signals();
    stuffed.repetition_ratio = 0.9;
    let stuffed = ranker.score_at(&stuffed, now);
    assert_eq!(stuffed.penalties[0].reason, "keyword_stuffing");

    let mut thin = signals();
    thin.content_len = 10;
    let thin = ranker.score_at(&thin, now);

    assert!(stuffed.penalty_total() > thin.penalty_total());
}

#[test]
fn penalties_stack_and_never_go_below_zero() {
    let ranker = ArcanaRanker::new();
    let now = Utc::now();

    let mut bad = signals();
    bad.relevance = 0.0;
    bad.source_trust = 0.0;
    bad.authority = 0.0;
    bad.corroborations = 0;
    bad.updated_at = now - Duration::days(10_000);
    bad.content_len = 1;
    bad.repetition_ratio = 0.99;
    bad.tag_count = 100;

    let score = ranker.score_at(&bad, now);
    assert_eq!(score.penalties.len(), 3);
    assert_eq!(score.score, 0.0);
}

#[test]
fn ranker_sorts_by_score_and_stamps_trust() {
    let ranker = ArcanaRanker::new();
    let now = Utc::now();
    let long = "x".repeat(2_000);

    let strong = result("a", "https://strong.example", &long, 1.0, 1.0);
    let weak = result("b", "https://weak.example", &long, 0.1, 0.1);

    let ranked = ranker.rank_at(vec![weak, strong], now);
    assert_eq!(ranked.len(), 2);
    assert_eq!(ranked[0].id, "a");
    assert!(ranked[0].trust_score > ranked[1].trust_score);
    assert!(ranked[0].metadata.get("arcana").is_some());
}

#[test]
fn authority_registry_lifts_known_sources() {
    let mut ranker = ArcanaRanker::new();
    ranker.set_authority("https://trusted.example", 1.0);
    assert_eq!(ranker.authority_of("https://trusted.example"), 1.0);
    assert_eq!(
        ranker.authority_of("https://unknown.example"),
        ranker.config().default_authority
    );

    // Values are clamped
    ranker.set_authority("https://over.example", 5.0);
    assert_eq!(ranker.authority_of("https://over.example"), 1.0);

    let now = Utc::now();
    let long = "y".repeat(2_000);
    let trusted = result("t", "https://trusted.example", &long, 0.6, 0.6);
    let unknown = result("u", "https://unknown.example", &long, 0.6, 0.6);

    let ranked = ranker.rank_at(vec![unknown, trusted], now);
    assert_eq!(ranked[0].id, "t");
}

#[test]
fn max_results_is_respected() {
    let config = RankConfig {
        max_results: 2,
        ..RankConfig::default()
    };
    let ranker = ArcanaRanker::with_config(config);
    let long = "z".repeat(2_000);
    let results = (0..5)
        .map(|i| result(&format!("r{i}"), "https://x.example", &long, 0.5, 0.5))
        .collect();
    assert_eq!(ranker.rank(results).len(), 2);
}

#[test]
fn repetition_ratio_detects_stuffing() {
    assert_eq!(repetition_ratio(""), 0.0);
    let natural = "the quick brown fox jumps over a lazy dog while birds sing";
    assert!(
        repetition_ratio(natural) < 0.3,
        "{}",
        repetition_ratio(natural)
    );

    let stuffed = "cheap flights cheap flights cheap flights cheap flights";
    assert!(repetition_ratio(stuffed) > 0.5);
}
