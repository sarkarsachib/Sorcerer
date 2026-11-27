use sorcerer_browser_runtime::accessibility::{AccessibilityTree, Role};
use sorcerer_browser_runtime::actions::{
    resolve, Action, ActionExecutor, ActionOutcome, PageState, Target,
};
use sorcerer_browser_runtime::dom::{DomTree, NodeType};
use sorcerer_core::permissions::{Permission, PermissionManager};

const PAGE: &str = r#"
<!DOCTYPE html>
<html>
<head><title>Example Domain</title><style>.x { color: red; }</style></head>
<body>
  <h1>Welcome</h1>
  <p>Some visible text here.</p>
  <nav>
    <a href="https://example.com/about">About us</a>
    <a href="https://example.com/contact">Contact</a>
  </nav>
  <form>
    <label>Email</label>
    <input type="text" id="email" placeholder="you@example.com" value="" />
    <input type="checkbox" id="tos" checked />
    <button id="submit">Sign in</button>
  </form>
  <div hidden><p>Secret text</p></div>
  <script>console.log("noise")</script>
</body>
</html>
"#;

#[test]
fn parses_structure_and_text() {
    let dom = DomTree::parse(PAGE);
    assert!(dom.len() > 10);
    assert_eq!(dom.title().as_deref(), Some("Example Domain"));

    let text = dom.visible_text();
    assert!(text.contains("Welcome"));
    assert!(text.contains("Some visible text here."));
    // Script and style content must not leak into visible text
    assert!(!text.contains("console.log"));
    assert!(!text.contains("color: red"));
}

#[test]
fn finds_elements_and_links() {
    let dom = DomTree::parse(PAGE);
    assert!(dom.find_by_id("email").is_some());
    assert_eq!(dom.find_by_tag("a").len(), 2);

    let links = dom.links();
    assert_eq!(links.len(), 2);
    assert_eq!(links[0].0, "About us");
    assert_eq!(links[0].1, "https://example.com/about");
}

#[test]
fn hidden_subtrees_are_detected() {
    let dom = DomTree::parse(PAGE);
    let paragraphs = dom.find_by_tag("p");
    assert_eq!(paragraphs.len(), 2);
    assert!(!dom.is_hidden(paragraphs[0]));
    assert!(dom.is_hidden(paragraphs[1]));
}

#[test]
fn attributes_and_mutation() {
    let mut dom = DomTree::parse(r#"<div id="a" class="one">x</div>"#);
    let idx = dom.find_by_id("a").unwrap();
    assert_eq!(dom.get(idx).unwrap().attr("class"), Some("one"));

    assert!(dom.set_attr(idx, "class", "two"));
    assert_eq!(dom.get(idx).unwrap().attr("class"), Some("two"));
    assert!(!dom.set_text(dom.root(), "nope"));
}

#[test]
fn accessibility_tree_derives_roles_and_names() {
    let dom = DomTree::parse(PAGE);
    let ax = AccessibilityTree::from_dom(&dom);

    let headings = ax.find_by_role(&Role::Heading { level: 1 });
    assert_eq!(headings.len(), 1);
    assert_eq!(headings[0].name, "Welcome");

    let buttons = ax.find_by_role(&Role::Button);
    assert_eq!(buttons.len(), 1);
    assert_eq!(buttons[0].name, "Sign in");

    let checkbox = ax.find_by_role(&Role::CheckBox);
    assert_eq!(checkbox.len(), 1);
    assert_eq!(checkbox[0].checked, Some(true));

    let links = ax.find_by_role(&Role::Link);
    assert_eq!(links.len(), 2);
    assert_eq!(
        links[0].target.as_deref(),
        Some("https://example.com/about")
    );

    assert!(ax.find_one("about").is_some());
    assert!(ax.find_one("nonexistent-thing").is_none());
}

#[test]
fn accessibility_snapshot_is_readable() {
    let dom = DomTree::parse(PAGE);
    let ax = AccessibilityTree::from_dom(&dom);
    let snapshot = ax.snapshot();

    assert!(snapshot.contains("heading \"Welcome\" level=1"));
    assert!(snapshot.contains("button \"Sign in\""));
    assert!(snapshot.contains("link \"About us\""));
    // Hidden content is excluded from the snapshot
    assert!(!snapshot.contains("Secret text"), "snapshot:\n{}", snapshot);
}

#[test]
fn click_follows_link_and_verifies() {
    let mut page = PageState::new("https://example.com/");
    page.load("https://example.com/", PAGE);
    let mut exec = ActionExecutor::new("scout");

    let record = exec.execute(&mut page, Action::Click(Target::Name("About".into())), None);
    assert!(record.success(), "outcome: {:?}", record.outcome);
    assert_eq!(page.url, "https://example.com/about");
}

#[test]
fn click_missing_target_is_rejected() {
    let mut page = PageState::new("https://example.com/");
    page.load("https://example.com/", PAGE);
    let mut exec = ActionExecutor::new("scout");

    let record = exec.execute(&mut page, Action::Click(Target::Id("nope".into())), None);
    match record.outcome {
        ActionOutcome::Rejected(reason) => assert!(reason.contains("no element matches")),
        other => panic!("expected rejection, got {:?}", other),
    }
    assert_eq!(exec.history().len(), 1);
}

#[test]
fn type_into_field_is_verified() {
    let mut page = PageState::new("https://example.com/");
    page.load("https://example.com/", PAGE);
    let mut exec = ActionExecutor::new("scout");

    let record = exec.execute(
        &mut page,
        Action::Type {
            target: Target::Id("email".into()),
            text: "user@example.com".into(),
        },
        None,
    );
    assert!(record.success(), "outcome: {:?}", record.outcome);
    assert_eq!(record.observed.as_deref(), Some("user@example.com"));

    let idx = page.dom.find_by_id("email").unwrap();
    assert_eq!(
        page.dom.get(idx).unwrap().attr("value"),
        Some("user@example.com")
    );
}

#[test]
fn type_into_non_editable_is_rejected() {
    let mut page = PageState::new("https://example.com/");
    page.load("https://example.com/", PAGE);
    let mut exec = ActionExecutor::new("scout");

    let record = exec.execute(
        &mut page,
        Action::Type {
            target: Target::Tag("h1".into()),
            text: "nope".into(),
        },
        None,
    );
    assert!(matches!(record.outcome, ActionOutcome::Rejected(_)));
}

#[test]
fn navigation_validates_url_and_policy() {
    let mut page = PageState::new("about:blank");
    let mut exec = ActionExecutor::new("scout");

    let bad = exec.execute(&mut page, Action::Navigate("not a url".into()), None);
    assert!(matches!(bad.outcome, ActionOutcome::Rejected(_)));

    let blocked = exec.execute(
        &mut page,
        Action::Navigate("http://127.0.0.1/x".into()),
        None,
    );
    match blocked.outcome {
        ActionOutcome::Rejected(reason) => assert!(reason.contains("sandbox policy")),
        other => panic!("expected sandbox rejection, got {:?}", other),
    }

    let ok = exec.execute(
        &mut page,
        Action::Navigate("https://example.org/a".into()),
        None,
    );
    assert!(ok.success());
    assert_eq!(page.url, "https://example.org/a");
}

#[test]
fn scroll_is_clamped_at_boundary() {
    let mut page = PageState::new("https://example.com/");
    let mut exec = ActionExecutor::new("scout");

    let down = exec.execute(&mut page, Action::Scroll { delta_y: 200 }, None);
    assert!(down.success());
    assert_eq!(exec.scroll_offset(), 200);

    let up = exec.execute(&mut page, Action::Scroll { delta_y: -200 }, None);
    assert!(up.success());
    assert_eq!(exec.scroll_offset(), 0);

    let beyond = exec.execute(&mut page, Action::Scroll { delta_y: -10 }, None);
    assert!(matches!(beyond.outcome, ActionOutcome::Rejected(_)));
}

#[test]
fn read_returns_page_or_element_text() {
    let mut page = PageState::new("https://example.com/");
    page.load("https://example.com/", PAGE);
    let mut exec = ActionExecutor::new("scout");

    let whole = exec.execute(&mut page, Action::Read(None), None);
    assert!(whole.success());
    assert!(whole.observed.unwrap().contains("Welcome"));

    let element = exec.execute(
        &mut page,
        Action::Read(Some(Target::Tag("h1".into()))),
        None,
    );
    assert!(element.success());
    assert_eq!(element.observed.as_deref(), Some("Welcome"));
}

#[test]
fn permissions_gate_actions() {
    let mut page = PageState::new("https://example.com/");
    page.load("https://example.com/", PAGE);
    let mut exec = ActionExecutor::new("locked");
    let mut perms = PermissionManager::new();

    let denied = exec.execute(&mut page, Action::Read(None), Some(&perms));
    match denied.outcome {
        ActionOutcome::Rejected(reason) => assert!(reason.contains("ExecuteAction")),
        other => panic!("expected permission rejection, got {:?}", other),
    }

    perms.grant_to_agent("locked", vec![Permission::ExecuteAction]);
    let allowed = exec.execute(&mut page, Action::Read(None), Some(&perms));
    assert!(allowed.success());
}

#[test]
fn resolve_supports_all_target_kinds() {
    let dom = DomTree::parse(PAGE);
    assert!(resolve(&dom, &Target::Id("submit".into())).is_some());
    assert!(resolve(&dom, &Target::Tag("h1".into())).is_some());
    assert!(resolve(&dom, &Target::Name("Sign in".into())).is_some());
    assert!(resolve(&dom, &Target::Link("Contact".into())).is_some());
    assert!(resolve(&dom, &Target::Id("missing".into())).is_none());
}

#[test]
fn revision_tracks_document_changes() {
    let mut page = PageState::new("https://example.com/");
    assert_eq!(page.revision, 0);
    page.load("https://example.com/", PAGE);
    assert_eq!(page.revision, 1);

    let mut exec = ActionExecutor::new("scout");
    exec.execute(&mut page, Action::Scroll { delta_y: 50 }, None);
    assert_eq!(page.revision, 2);
}

#[test]
fn text_nodes_are_typed() {
    let dom = DomTree::parse("<p>hello</p>");
    let p = dom.find_by_tag("p")[0];
    let child = dom.get(p).unwrap().children[0];
    assert_eq!(dom.get(child).unwrap().node_type, NodeType::Text);
    assert!(dom.get(child).unwrap().is_meaningful_text());
}
