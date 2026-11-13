use sorcerer_core::{Permission, PermissionManager, SandboxPolicy};

#[test]
fn test_permission_grant_and_check() {
    let mut pm = PermissionManager::new();
    pm.grant_to_agent("agent-1", vec![Permission::ReadIndex]);
    assert!(pm.has_permission("agent-1", &Permission::ReadIndex));
    assert!(!pm.has_permission("agent-1", &Permission::WriteIndex));
}

#[test]
fn test_global_permission() {
    let mut pm = PermissionManager::new();
    pm.grant_global(Permission::ReadIndex);
    assert!(pm.has_permission("any-agent", &Permission::ReadIndex));
}

#[test]
fn test_revoke() {
    let mut pm = PermissionManager::new();
    pm.grant_to_agent("agent-1", vec![Permission::ReadIndex]);
    pm.revoke_agent("agent-1");
    assert!(!pm.has_permission("agent-1", &Permission::ReadIndex));
}

#[test]
fn test_sandbox_policy() {
    let policy = SandboxPolicy::default();
    assert!(policy.is_domain_allowed("example.com"));
    assert!(!policy.is_domain_allowed("localhost"));
}
