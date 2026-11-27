//! ARCANA RANK ENGINE - trust-based ranking
//!
//! Ranking is not a single relevance number. ARCANA combines independent
//! signals (relevance, source authority, freshness, corroboration) and then
//! subtracts penalties for the patterns that make keyword ranking easy to game:
//! stuffed text, thin documents, and sources with a poor track record.
//!
//! Every score carries its full breakdown so a ranking decision can be
//! explained rather than guessed at.

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

use crate::index::SearchResult;

/// Weights applied to each ranking signal.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RankWeights {
    /// Weight of query relevance
    pub relevance: f32,
    /// Weight of the source's trust score
    pub source_trust: f32,
    /// Weight of the source's editorial authority
    pub authority: f32,
    /// Weight of document freshness
    pub freshness: f32,
    /// Weight of independent corroboration
    pub corroboration: f32,
    /// Weight of the spam penalties
    pub penalties: f32,
}

impl Default for RankWeights {
    fn default() -> Self {
        Self {
            relevance: 0.35,
            source_trust: 0.25,
            authority: 0.20,
            freshness: 0.10,
            corroboration: 0.10,
            penalties: 1.0,
        }
    }
}

/// Tunables for the ranker.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RankConfig {
    /// Signal weights
    pub weights: RankWeights,
    /// Age in days at which freshness has decayed by half
    pub freshness_half_life_days: f32,
    /// Documents shorter than this many characters are penalized
    pub thin_content_chars: usize,
    /// Penalty applied per spam signal
    pub spam_penalty: f32,
    /// Score assigned to sources with no known authority
    pub default_authority: f32,
    /// Maximum number of results to return
    pub max_results: usize,
}

impl Default for RankConfig {
    fn default() -> Self {
        Self {
            weights: RankWeights::default(),
            freshness_half_life_days: 180.0,
            thin_content_chars: 200,
            spam_penalty: 0.15,
            default_authority: 0.5,
            max_results: 20,
        }
    }
}

/// Independent signals for one candidate result.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RankSignals {
    /// Query relevance reported by the index (0.0 - 1.0)
    pub relevance: f32,
    /// Stored trust score of the source (0.0 - 1.0)
    pub source_trust: f32,
    /// Editorial authority of the source (0.0 - 1.0)
    pub authority: f32,
    /// When the document was last updated
    pub updated_at: DateTime<Utc>,
    /// Number of other sources that agree with this document
    pub corroborations: usize,
    /// Characters of body content
    pub content_len: usize,
    /// Fraction of the content made up of repeated terms (0.0 - 1.0)
    pub repetition_ratio: f32,
    /// Number of keyword-stuffed tags attached to the document
    pub tag_count: usize,
}

impl RankSignals {
    /// Signals for a result using only what the index already knows.
    pub fn from_result(result: &SearchResult) -> Self {
        let updated_at = result
            .metadata
            .get("created_at")
            .and_then(|v| v.as_str())
            .and_then(|s| DateTime::parse_from_rfc3339(s).ok())
            .map(|dt| dt.with_timezone(&Utc))
            .unwrap_or_else(Utc::now);

        let tag_count = result
            .metadata
            .get("tags")
            .and_then(|v| v.as_array())
            .map(|a| a.len())
            .unwrap_or(0);

        Self {
            relevance: result.confidence,
            source_trust: result.trust_score,
            authority: 0.0,
            updated_at,
            corroborations: 0,
            content_len: result.content.chars().count(),
            repetition_ratio: 0.0,
            tag_count,
        }
    }
}

/// A single penalty that reduced a document's score.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Penalty {
    /// Machine-readable name of the penalty
    pub reason: String,
    /// Amount subtracted
    pub amount: f32,
}

/// Score with its full breakdown.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ArcanaScore {
    /// Final ranking score, clamped to 0.0 - 1.0
    pub score: f32,
    /// Weighted relevance contribution
    pub relevance: f32,
    /// Weighted source-trust contribution
    pub source_trust: f32,
    /// Weighted authority contribution
    pub authority: f32,
    /// Weighted freshness contribution
    pub freshness: f32,
    /// Weighted corroboration contribution
    pub corroboration: f32,
    /// Penalties that were applied
    pub penalties: Vec<Penalty>,
}

impl ArcanaScore {
    /// Total amount subtracted by penalties.
    pub fn penalty_total(&self) -> f32 {
        self.penalties.iter().map(|p| p.amount).sum()
    }
}

/// Trust-based ranker with a source authority registry.
#[derive(Debug, Clone)]
pub struct ArcanaRanker {
    config: RankConfig,
    authority: std::collections::HashMap<String, f32>,
}

impl ArcanaRanker {
    /// Build a ranker with default configuration.
    pub fn new() -> Self {
        Self {
            config: RankConfig::default(),
            authority: std::collections::HashMap::new(),
        }
    }

    /// Build a ranker with custom configuration.
    pub fn with_config(config: RankConfig) -> Self {
        Self {
            config,
            authority: std::collections::HashMap::new(),
        }
    }

    /// Configuration in use.
    pub fn config(&self) -> &RankConfig {
        &self.config
    }

    /// Record the editorial authority of a source host.
    ///
    /// Values are clamped to 0.0 - 1.0; a source with no entry scores
    /// [`RankConfig::default_authority`].
    pub fn set_authority(&mut self, source: impl Into<String>, authority: f32) {
        self.authority
            .insert(source.into(), authority.clamp(0.0, 1.0));
    }

    /// Authority of a source, or the configured default.
    pub fn authority_of(&self, source: &str) -> f32 {
        self.authority
            .get(source)
            .copied()
            .unwrap_or(self.config.default_authority)
    }

    /// Freshness in 0.0 - 1.0, halving every `freshness_half_life_days`.
    pub fn freshness(&self, updated_at: DateTime<Utc>, now: DateTime<Utc>) -> f32 {
        let age_days = (now - updated_at).num_seconds() as f32 / 86_400.0;
        if age_days <= 0.0 {
            return 1.0;
        }
        let half_life = self.config.freshness_half_life_days.max(1.0);
        let ratio = age_days / half_life;
        0.5f32.powf(ratio).clamp(0.0, 1.0)
    }

    /// Score a candidate with an explicit "now", which keeps tests deterministic.
    pub fn score_at(&self, signals: &RankSignals, now: DateTime<Utc>) -> ArcanaScore {
        let w = &self.config.weights;
        let relevance = signals.relevance.clamp(0.0, 1.0) * w.relevance;
        let source_trust = signals.source_trust.clamp(0.0, 1.0) * w.source_trust;
        let authority = signals.authority.clamp(0.0, 1.0) * w.authority;
        let freshness = self.freshness(signals.updated_at, now) * w.freshness;
        let corroboration = (signals.corroborations as f32 / 3.0).min(1.0) * w.corroboration;

        let mut penalties = Vec::new();

        if signals.content_len < self.config.thin_content_chars {
            penalties.push(Penalty {
                reason: "thin_content".to_string(),
                amount: self.config.spam_penalty,
            });
        }
        if signals.repetition_ratio > 0.5 {
            penalties.push(Penalty {
                reason: "keyword_stuffing".to_string(),
                amount: self.config.spam_penalty * 2.0,
            });
        }
        if signals.tag_count > 12 {
            penalties.push(Penalty {
                reason: "tag_stuffing".to_string(),
                amount: self.config.spam_penalty,
            });
        }

        let subtotal = relevance + source_trust + authority + freshness + corroboration;
        let penalty_total: f32 = penalties.iter().map(|p| p.amount).sum();
        let score = (subtotal - penalty_total * w.penalties).clamp(0.0, 1.0);

        ArcanaScore {
            score,
            relevance,
            source_trust,
            authority,
            freshness,
            corroboration,
            penalties,
        }
    }

    /// Score a candidate using the current time.
    pub fn score(&self, signals: &RankSignals) -> ArcanaScore {
        self.score_at(signals, Utc::now())
    }

    /// Rank results in place, filling each result's trust score with its
    /// ARCANA score and sorting best-first.
    pub fn rank(&self, results: Vec<SearchResult>) -> Vec<SearchResult> {
        self.rank_at(results, Utc::now())
    }

    /// Rank results as of `now`.
    pub fn rank_at(&self, results: Vec<SearchResult>, now: DateTime<Utc>) -> Vec<SearchResult> {
        let mut scored: Vec<(f32, SearchResult)> = results
            .into_iter()
            .map(|mut result| {
                let mut signals = RankSignals::from_result(&result);
                signals.authority = self.authority_of(&result.source);
                let score = self.score_at(&signals, now);
                result.trust_score = score.score;
                result.metadata = merge_score(&result.metadata, &score);
                (score.score, result)
            })
            .collect();

        scored.sort_by(|a, b| b.0.partial_cmp(&a.0).unwrap_or(std::cmp::Ordering::Equal));
        scored
            .into_iter()
            .take(self.config.max_results)
            .map(|(_, r)| r)
            .collect()
    }
}

impl Default for ArcanaRanker {
    fn default() -> Self {
        Self::new()
    }
}

/// Attach the score breakdown to a result's metadata.
fn merge_score(metadata: &serde_json::Value, score: &ArcanaScore) -> serde_json::Value {
    let mut map = match metadata {
        serde_json::Value::Object(map) => map.clone(),
        _ => serde_json::Map::new(),
    };
    map.insert(
        "arcana".to_string(),
        serde_json::json!({
            "score": score.score,
            "penalties": score.penalties,
        }),
    );
    serde_json::Value::Object(map)
}

/// Estimate how repetitive a piece of text is, in 0.0 - 1.0.
///
/// Returns the fraction of terms that appear more than once, which rises
/// quickly for keyword-stuffed documents and stays low for natural prose.
pub fn repetition_ratio(text: &str) -> f32 {
    let terms: Vec<String> = text
        .split_whitespace()
        .map(|t| {
            t.trim_matches(|c: char| !c.is_alphanumeric())
                .to_ascii_lowercase()
        })
        .filter(|t| !t.is_empty())
        .collect();

    if terms.is_empty() {
        return 0.0;
    }

    let mut counts: std::collections::HashMap<&str, usize> = std::collections::HashMap::new();
    for term in &terms {
        *counts.entry(term.as_str()).or_insert(0) += 1;
    }
    let repeated: usize = counts.values().filter(|&&c| c > 1).sum();
    repeated as f32 / terms.len() as f32
}
