use sorcerer_crawler::Crawler;

#[test]
fn test_validate_url_http() {
    assert!(Crawler::validate_url("http://example.com").is_ok());
}

#[test]
fn test_validate_url_https() {
    assert!(Crawler::validate_url("https://example.com").is_ok());
}

#[test]
fn test_validate_url_invalid_scheme() {
    assert!(Crawler::validate_url("ftp://example.com").is_err());
    assert!(Crawler::validate_url("file:///etc/passwd").is_err());
}

#[test]
fn test_validate_url_too_short() {
    assert!(Crawler::validate_url("http://a").is_err());
}

#[test]
fn test_extract_text_basic() {
    let html = "<html><body><p>Hello World</p></body></html>";
    let text = Crawler::extract_text(html);
    assert!(text.contains("Hello World"));
}

#[test]
fn test_extract_text_strips_tags() {
    let html = "<div><h1>Title</h1><p>Content here</p></div>";
    let text = Crawler::extract_text(html);
    assert!(!text.contains("<"));
    assert!(!text.contains(">"));
    assert!(text.contains("Title"));
    assert!(text.contains("Content here"));
}

#[test]
fn test_crawler_default() {
    let crawler = Crawler::default();
    assert_eq!(crawler.user_agent, "Sorcerer/0.1.0 (+http://sorcerer.ai)");
}

#[test]
fn test_crawler_with_config() {
    let crawler = Crawler::with_config("CustomAgent/1.0", 60);
    assert_eq!(crawler.user_agent, "CustomAgent/1.0");
    assert_eq!(crawler.timeout_secs, 60);
}
