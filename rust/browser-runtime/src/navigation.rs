//! Navigation and URL handling
//!
//! Handles URL resolution, redirects, history management,
//! and navigation lifecycle.

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

/// A parsed URL with components
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ParsedUrl {
    pub scheme: String,
    pub host: String,
    pub port: Option<u16>,
    pub path: String,
    pub query: Option<String>,
    pub fragment: Option<String>,
}

impl ParsedUrl {
    /// Parse a URL string into components
    pub fn parse(url: &str) -> Result<Self, String> {
        let url = url.trim();

        // Extract scheme
        let (scheme, rest) = if let Some(pos) = url.find("://") {
            (url[..pos].to_string(), &url[pos + 3..])
        } else {
            return Err("Missing scheme".to_string());
        };

        if scheme != "http" && scheme != "https" {
            return Err(format!("Unsupported scheme: {}", scheme));
        }

        // Extract fragment
        let (rest, fragment) = if let Some(pos) = rest.find('#') {
            (&rest[..pos], Some(rest[pos + 1..].to_string()))
        } else {
            (rest, None)
        };

        // Extract query
        let (rest, query) = if let Some(pos) = rest.find('?') {
            (&rest[..pos], Some(rest[pos + 1..].to_string()))
        } else {
            (rest, None)
        };

        // Extract host and port
        let (host, port, path) = if let Some(pos) = rest.find('/') {
            let host_part = &rest[..pos];
            let path = &rest[pos..];
            parse_host_port(host_part, path)
        } else {
            parse_host_port(rest, "/")
        };

        Ok(Self {
            scheme,
            host,
            port,
            path,
            query,
            fragment,
        })
    }

    /// Reconstruct URL from components
    pub fn to_url(&self) -> String {
        let mut url = format!("{}://{}", self.scheme, self.host);
        if let Some(port) = self.port {
            url.push_str(&format!(":{}", port));
        }
        url.push_str(&self.path);
        if let Some(q) = &self.query {
            url.push_str(&format!("?{}", q));
        }
        if let Some(f) = &self.fragment {
            url.push_str(&format!("#{}", f));
        }
        url
    }

    /// Get the origin (scheme + host + port)
    pub fn origin(&self) -> String {
        let mut origin = format!("{}://{}", self.scheme, self.host);
        if let Some(port) = self.port {
            origin.push_str(&format!(":{}", port));
        }
        origin
    }
}

fn parse_host_port(host_part: &str, path: &str) -> (String, Option<u16>, String) {
    if let Some(pos) = host_part.find(':') {
        let host = host_part[..pos].to_string();
        let port = host_part[pos + 1..].parse().ok();
        (host, port, path.to_string())
    } else {
        (host_part.to_string(), None, path.to_string())
    }
}

/// Navigation request
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NavigationRequest {
    pub url: String,
    pub method: String,
    pub headers: HashMap<String, String>,
    pub body: Option<Vec<u8>>,
    pub timestamp: DateTime<Utc>,
}

impl NavigationRequest {
    pub fn get(url: &str) -> Self {
        Self {
            url: url.to_string(),
            method: "GET".to_string(),
            headers: HashMap::new(),
            body: None,
            timestamp: Utc::now(),
        }
    }

    pub fn post(url: &str, body: Vec<u8>) -> Self {
        Self {
            url: url.to_string(),
            method: "POST".to_string(),
            headers: HashMap::new(),
            body: Some(body),
            timestamp: Utc::now(),
        }
    }
}

/// Navigation response
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NavigationResponse {
    pub url: String,
    pub status_code: u16,
    pub headers: HashMap<String, String>,
    pub body: Vec<u8>,
    pub redirect_url: Option<String>,
    pub timestamp: DateTime<Utc>,
}

/// Navigation lifecycle event
#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum NavigationEvent {
    Started { url: String },
    Redirect { from: String, to: String },
    ResponseReceived { status: u16 },
    ContentReceived { bytes: usize },
    Completed { url: String },
    Failed { url: String, error: String },
}

/// Navigation controller
pub struct NavigationController {
    history: Vec<String>,
    current_index: usize,
}

impl NavigationController {
    pub fn new() -> Self {
        Self {
            history: Vec::new(),
            current_index: 0,
        }
    }

    /// Navigate to a URL
    pub fn navigate(&mut self, url: &str) -> NavigationEvent {
        // Validate URL
        if let Err(e) = ParsedUrl::parse(url) {
            return NavigationEvent::Failed {
                url: url.to_string(),
                error: e,
            };
        }

        // Truncate forward history
        self.history.truncate(self.current_index);
        self.history.push(url.to_string());
        self.current_index = self.history.len();

        NavigationEvent::Started {
            url: url.to_string(),
        }
    }

    /// Go back
    pub fn back(&mut self) -> Option<String> {
        if self.current_index > 1 {
            self.current_index -= 1;
            Some(self.history[self.current_index - 1].clone())
        } else {
            None
        }
    }

    /// Go forward
    pub fn forward(&mut self) -> Option<String> {
        if self.current_index < self.history.len() {
            self.current_index += 1;
            Some(self.history[self.current_index - 1].clone())
        } else {
            None
        }
    }

    /// Reload current page
    pub fn reload(&mut self) -> Option<String> {
        if self.current_index > 0 && self.current_index <= self.history.len() {
            Some(self.history[self.current_index - 1].clone())
        } else {
            None
        }
    }

    /// Get current URL
    pub fn current_url(&self) -> Option<&str> {
        if self.current_index > 0 {
            Some(&self.history[self.current_index - 1])
        } else {
            None
        }
    }

    /// Get history
    pub fn history(&self) -> &[String] {
        &self.history
    }
}

impl Default for NavigationController {
    fn default() -> Self {
        Self::new()
    }
}
