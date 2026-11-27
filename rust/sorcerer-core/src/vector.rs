//! Vector utilities for semantic search
//!
//! Embeddings are stored as plain `Vec<f32>` on each document, so similarity is
//! computed here rather than delegated to a database extension. Cosine
//! similarity is the metric: it is scale-invariant, which matters because
//! different embedding providers produce vectors of very different magnitudes.

/// Cosine similarity of two vectors, in -1.0 - 1.0.
///
/// Returns `None` when the vectors are empty, have different lengths, or when
/// either has zero magnitude (similarity is undefined in that case).
pub fn cosine_similarity(a: &[f32], b: &[f32]) -> Option<f32> {
    if a.is_empty() || a.len() != b.len() {
        return None;
    }

    let mut dot = 0.0f64;
    let mut norm_a = 0.0f64;
    let mut norm_b = 0.0f64;

    for (x, y) in a.iter().zip(b.iter()) {
        let x = f64::from(*x);
        let y = f64::from(*y);
        dot += x * y;
        norm_a += x * x;
        norm_b += y * y;
    }

    if norm_a == 0.0 || norm_b == 0.0 {
        return None;
    }

    let similarity = dot / (norm_a.sqrt() * norm_b.sqrt());
    Some(similarity.clamp(-1.0, 1.0) as f32)
}

/// Map a cosine similarity to a 0.0 - 1.0 relevance score.
///
/// Cosine similarity is symmetric around zero, but relevance is not: an
/// orthogonal or opposed vector is no match at all, not half a match.
pub fn similarity_to_score(similarity: f32) -> f32 {
    similarity.clamp(0.0, 1.0)
}
