//! GRIMOIRE CRAWLER - Decentralized, adaptive web crawling

use sorcerer_core::{Document, SorcererError};
use std::process::Command;
use std::time::{SystemTime, UNIX_EPOCH};

/// GRIMOIRE CRAWLER - Main crawler orchestrator
pub struct Crawler {
    pub user_agent: String,
    pub timeout_secs: u64,
}

impl Crawler {
    /// Create a new crawler instance with default settings
    pub fn new() -> Self {
        Self {
            user_agent: "Sorcerer/0.1.0 (+http://sorcerer.ai)".to_string(),
            timeout_secs: 30,
        }
    }

    /// Create a new crawler with custom settings
    pub fn with_config(user_agent: impl Into<String>, timeout_secs: u64) -> Self {
        Self {
            user_agent: user_agent.into(),
            timeout_secs,
        }
    }

    /// Validate that a URL is safe to crawl (only http/https)
    pub fn validate_url(url: &str) -> Result<(), SorcererError> {
        if !url.starts_with("http://") && !url.starts_with("https://") {
            return Err(SorcererError::CrawlerError(
                "Only http:// and https:// URLs are supported".to_string(),
            ));
        }
        // Basic URL validation
        if url.len() < 10 {
            return Err(SorcererError::CrawlerError("URL too short".to_string()));
        }
        Ok(())
    }

    /// Fetch raw HTML content from a URL using curl
    fn fetch_url(&self, url: &str) -> Result<String, SorcererError> {
        let output = Command::new("curl")
            .arg("-s")
            .arg("-L")
            .arg("--max-time")
            .arg(self.timeout_secs.to_string())
            .arg("-A")
            .arg(&self.user_agent)
            .arg(url)
            .output()
            .map_err(|e| SorcererError::CrawlerError(format!("Failed to execute curl: {}", e)))?;

        if !output.status.success() {
            return Err(SorcererError::CrawlerError(format!(
                "curl failed with status: {}",
                output.status
            )));
        }

        String::from_utf8(output.stdout)
            .map_err(|e| SorcererError::CrawlerError(format!("Invalid UTF-8: {}", e)))
    }

    /// Extract text content from HTML (simple tag stripping)
    pub fn extract_text(html: &str) -> String {
        let mut result = String::new();
        let mut tag_name = String::new();
        let mut skip_content = false;

        let chars: Vec<char> = html.chars().collect();
        let mut i = 0;
        while i < chars.len() {
            let c = chars[i];
            if c == '<' {
                // Parse tag name
                tag_name.clear();
                i += 1;
                // Skip '/' for closing tags
                if i < chars.len() && chars[i] == '/' {
                    i += 1;
                }
                // Read tag name
                while i < chars.len() && (chars[i].is_alphanumeric() || chars[i] == '-') {
                    tag_name.push(chars[i].to_ascii_lowercase());
                    i += 1;
                }
                // Check if entering/exiting script or style
                if tag_name == "script" || tag_name == "style" {
                    // Determine if this is opening or closing based on original
                    // Simple heuristic: if previous char was '<' directly followed by tag name (no '/'), it's opening
                    skip_content = true;
                }
                // Skip to end of tag
                while i < chars.len() && chars[i] != '>' {
                    i += 1;
                }
                if i < chars.len() {
                    i += 1; // skip '>'
                }
                // If we just closed a script/style tag, stop skipping
                // (This is simplified; a proper parser would track open/close)
                if skip_content && i < chars.len() {
                    // Check if next is closing tag
                    let rest: String = chars[i..].iter().collect();
                    if rest.starts_with("</script") || rest.starts_with("</style") {
                        skip_content = false;
                    }
                }
                result.push(' ');
            } else if !skip_content {
                result.push(c);
                i += 1;
            } else {
                i += 1;
            }
        }

        // Clean up whitespace
        result.split_whitespace().collect::<Vec<&str>>().join(" ")
    }

    /// Crawl a URL and extract content into a Document
    pub async fn crawl(&self, url: &str) -> Result<Document, SorcererError> {
        Self::validate_url(url)?;

        let html = self.fetch_url(url)?;
        let text = Self::extract_text(&html);

        let now = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default();
        let timestamp = chrono::DateTime::from_timestamp(now.as_secs() as i64, 0)
            .unwrap_or_else(chrono::Utc::now);

        let title = Self::extract_title(&html);

        let content = if title.is_empty() {
            text
        } else {
            format!("{}\n\n{}", title, text)
        };

        let mut doc = Document::new(content, url.to_string());
        doc.metadata.created_at = timestamp;
        doc.metadata.updated_at = timestamp;
        doc.metadata.trust_score = 0.5;

        // Extract basic entities (URLs, emails)
        doc.entities = Self::extract_entities(&doc.content);

        Ok(doc)
    }

    /// Extract title from HTML
    fn extract_title(html: &str) -> String {
        if let Some(start) = html.find("<title>") {
            if let Some(end) = html[start..].find("</title>") {
                let title_start = start + 7;
                let title_end = start + end;
                if title_end > title_start {
                    return html[title_start..title_end].trim().to_string();
                }
            }
        }
        String::new()
    }

    /// Extract basic entities from text
    fn extract_entities(text: &str) -> Vec<sorcerer_core::Entity> {
        let mut entities = Vec::new();

        // Extract email-like patterns
        for word in text.split_whitespace() {
            if word.contains('@') && word.contains('.') {
                entities.push(sorcerer_core::Entity {
                    name: word.to_string(),
                    entity_type: "email".to_string(),
                    confidence: 0.8,
                });
            }
        }

        entities
    }
}

impl Default for Crawler {
    fn default() -> Self {
        Self::new()
    }
}
