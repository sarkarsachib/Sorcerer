use sorcerer_browser_runtime::actions::{Action, ActionExecutor, ActionOutcome, PageState, Target};
use sorcerer_browser_runtime::security::{Decision, SecurityContext};
use sorcerer_core::permissions::{Permission, PermissionManager, RiskLevel, SandboxPolicy};

const PAGE: &str = r#"
<html><body>
  <h1>Hello</h1>
  <p>Readable body text.</p>
  <a href="https://example.com/next">Next</a>
  <input type="text" id="email" value="" />
  <button id="go">Go</button>
</body></html>
"#;

fn page() -> PageState {
    let mut page = PageState::new("https://example.com/");
    page.load("https://example.com/", PAGE);
    page
}

fn executor_with(perms: Vec<Permission>) -> ActionExecutor {
    let mut permissions = PermissionManager::new();
    permissions.grant_to_agent("scout", perms);
    let ctx = SecurityContext::new().with_permissions(permissions);
    ActionExecutor::new("scout").with_security(ctx)
}

#[test]
fn allowed_action_runs_and_is_audited() {
    let mut executor = executor_with(vec![Permission::ExecuteAction]);
    let mut page = page();

    let record = executor.execute(
        &mut page,
        Action::Read(Some(Target::Id("email".into()))),
        None,
    );
    assert!(
        matches!(record.outcome, ActionOutcome::Unverified(_)) || record.success(),
        "unexpected outcome: {:?}",
        record.outcome
    );

    let ctx = executor.security().expect("security attached");
    assert_eq!(ctx.audit_log().len(), 1);
    let entry = ctx.last_entry().expect("audit entry");
    assert_eq!(entry.agent, "scout");
    assert!(entry.decision.is_allowed());
    assert_eq!(entry.risk, RiskLevel::Low);
    assert_eq!(ctx.denial_count(), 0);
}

#[test]
fn missing_permission_is_denied_and_audited() {
    let mut executor = executor_with(vec![]);
    let mut page = page();
    let before = page.revision;

    let record = executor.execute(&mut page, Action::Scroll { delta_y: 100 }, None);
    assert!(matches!(record.outcome, ActionOutcome::Rejected(_)));
    assert_eq!(page.revision, before, "denied action must not mutate page");

    let ctx = executor.security().expect("security attached");
    assert_eq!(ctx.denial_count(), 1);
    let entry = ctx.last_entry().expect("audit entry");
    assert!(!entry.decision.is_allowed());
    match &entry.decision {
        Decision::Denied(reason) => assert!(reason.contains("ExecuteAction"), "{reason}"),
        Decision::Allowed => panic!("expected denial"),
    }
}

#[test]
fn navigation_requires_network_permission() {
    let mut executor = executor_with(vec![Permission::ExecuteAction]);
    let mut page = page();

    let record = executor.execute(
        &mut page,
        Action::Navigate("https://example.com/other".into()),
        None,
    );
    assert!(matches!(record.outcome, ActionOutcome::Rejected(_)));
    assert_eq!(page.url, "https://example.com/");
    assert_eq!(executor.security().unwrap().denial_count(), 1);
}

#[test]
fn navigation_allowed_with_network_permission() {
    let mut executor = executor_with(vec![Permission::NetworkAccess]);
    let mut page = page();

    let record = executor.execute(
        &mut page,
        Action::Navigate("https://example.com/other".into()),
        None,
    );
    assert!(record.success(), "{:?}", record.outcome);
    assert_eq!(page.url, "https://example.com/other");

    let ctx = executor.security().unwrap();
    assert_eq!(ctx.denial_count(), 0);
    assert_eq!(ctx.last_entry().unwrap().risk, RiskLevel::High);
}

#[test]
fn blocked_domain_is_denied_even_with_permission() {
    let mut executor = executor_with(vec![Permission::NetworkAccess]);
    let mut page = page();

    let record = executor.execute(
        &mut page,
        Action::Navigate("http://127.0.0.1:8080/admin".into()),
        None,
    );
    match &record.outcome {
        ActionOutcome::Rejected(reason) => {
            assert!(reason.contains("security policy denied"), "{reason}");
        }
        other => panic!("expected rejection, got {other:?}"),
    }
    assert_eq!(page.url, "https://example.com/");
}

#[test]
fn security_policy_overrides_executor_policy() {
    let mut permissions = PermissionManager::new();
    permissions.grant_to_agent("scout", vec![Permission::NetworkAccess]);
    let strict = SandboxPolicy {
        allowed_domains: vec!["docs.example.com".to_string()],
        ..SandboxPolicy::default()
    };
    let ctx = SecurityContext::new()
        .with_policy(strict)
        .with_permissions(permissions);
    let mut executor = ActionExecutor::new("scout").with_security(ctx);
    let mut page = page();

    let record = executor.execute(
        &mut page,
        Action::Navigate("https://example.com/other".into()),
        None,
    );
    assert!(matches!(record.outcome, ActionOutcome::Rejected(_)));
    assert_eq!(executor.security().unwrap().denial_count(), 1);
}

#[test]
fn executor_without_security_keeps_legacy_behaviour() {
    let mut executor = ActionExecutor::new("scout");
    assert!(executor.security().is_none());

    let mut page = page();
    let record = executor.execute(&mut page, Action::Scroll { delta_y: 50 }, None);
    assert!(record.success());
    assert_eq!(executor.scroll_offset(), 50);
}

#[test]
fn every_attempt_lands_in_the_audit_log() {
    let mut executor = executor_with(vec![Permission::ExecuteAction, Permission::NetworkAccess]);
    let mut page = page();

    executor.execute(&mut page, Action::Read(None), None);
    executor.execute(&mut page, Action::Click(Target::Id("go".into())), None);
    executor.execute(
        &mut page,
        Action::Type {
            target: Target::Id("email".into()),
            text: "a@b.c".into(),
        },
        None,
    );
    executor.execute(
        &mut page,
        Action::Navigate("https://example.com/x".into()),
        None,
    );

    let ctx = executor.security().unwrap();
    assert_eq!(ctx.audit_log().len(), 4);
    let risks: Vec<RiskLevel> = ctx.audit_log().iter().map(|e| e.risk).collect();
    assert_eq!(
        risks,
        vec![
            RiskLevel::Low,
            RiskLevel::Medium,
            RiskLevel::Medium,
            RiskLevel::High
        ]
    );
    assert_eq!(ctx.denial_count(), 0);
}
