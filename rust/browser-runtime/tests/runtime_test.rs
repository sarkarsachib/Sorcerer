use sorcerer_browser_runtime::{BrowserMode, NavigationController, SessionManager, TabManager};

#[test]
fn test_tab_create_and_close() {
    let mut tm = TabManager::new();
    let id = tm.create_tab("https://example.com");
    assert_eq!(tm.tab_count(), 1);

    let closed = tm.close_tab(&id);
    assert!(closed);
    assert_eq!(tm.tab_count(), 0);
}

#[test]
fn test_tab_navigation() {
    let mut tm = TabManager::new();
    let id = tm.create_tab("https://example.com");
    let tab = tm.get_tab_mut(&id).unwrap();
    tab.navigate("https://example.com/page2");
    assert_eq!(tab.url, "https://example.com/page2");
    assert_eq!(tab.history.len(), 2);

    tab.go_back();
    assert_eq!(tab.url, "https://example.com");
}

#[test]
fn test_tab_state() {
    let mut tm = TabManager::new();
    let id = tm.create_tab("https://example.com");
    let tab = tm.get_tab_mut(&id).unwrap();
    tab.set_loaded();
    assert_eq!(tab.state, sorcerer_browser_runtime::TabState::Loaded);
}

#[test]
fn test_session_create() {
    let mut sm = SessionManager::new();
    let id = sm.create_session(BrowserMode::Headless);
    assert_eq!(sm.session_count(), 1);

    let session = sm.get_session(&id).unwrap();
    assert_eq!(session.mode, BrowserMode::Headless);
}

#[test]
fn test_session_mode_switch() {
    let mut sm = SessionManager::new();
    let id = sm.create_session(BrowserMode::Headless);

    let switched = sm.switch_mode(&id, BrowserMode::Gui);
    assert!(switched);

    let session = sm.get_session(&id).unwrap();
    assert_eq!(session.mode, BrowserMode::Gui);
}

#[test]
fn test_session_tab_creation() {
    let mut sm = SessionManager::new();
    let id = sm.create_session(BrowserMode::Gui);
    let session = sm.get_session_mut(&id).unwrap();
    session.create_tab("https://example.com");
    assert_eq!(session.tab_count(), 1);
}

#[test]
fn test_navigation_controller() {
    let mut nav = NavigationController::new();
    let event = nav.navigate("https://example.com");
    match event {
        sorcerer_browser_runtime::NavigationEvent::Started { url } => {
            assert_eq!(url, "https://example.com");
        }
        _ => panic!("Expected Started event"),
    }
    assert_eq!(nav.current_url(), Some("https://example.com"));
}

#[test]
fn test_navigation_back_forward() {
    let mut nav = NavigationController::new();
    nav.navigate("https://example.com");
    nav.navigate("https://example.com/page2");

    let back = nav.back();
    assert_eq!(back, Some("https://example.com".to_string()));

    let forward = nav.forward();
    assert_eq!(forward, Some("https://example.com/page2".to_string()));
}

#[test]
fn test_parsed_url() {
    let parsed =
        sorcerer_browser_runtime::ParsedUrl::parse("https://example.com:8080/path?q=test#frag")
            .unwrap();
    assert_eq!(parsed.scheme, "https");
    assert_eq!(parsed.host, "example.com");
    assert_eq!(parsed.port, Some(8080));
    assert_eq!(parsed.path, "/path");
    assert_eq!(parsed.query, Some("q=test".to_string()));
    assert_eq!(parsed.fragment, Some("frag".to_string()));
}

#[test]
fn test_session_close() {
    let mut sm = SessionManager::new();
    let id = sm.create_session(BrowserMode::Headless);
    assert_eq!(sm.session_count(), 1);

    let closed = sm.close_session(&id);
    assert!(closed);
    assert_eq!(sm.session_count(), 0);
}

#[test]
fn test_sessions_by_mode() {
    let mut sm = SessionManager::new();
    sm.create_session(BrowserMode::Gui);
    sm.create_session(BrowserMode::Headless);
    sm.create_session(BrowserMode::Gui);

    let gui_sessions = sm.sessions_by_mode(BrowserMode::Gui);
    assert_eq!(gui_sessions.len(), 2);

    let headless_sessions = sm.sessions_by_mode(BrowserMode::Headless);
    assert_eq!(headless_sessions.len(), 1);
}
