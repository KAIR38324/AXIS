mod support;
use serde_json::json;
use support::Client;
#[test]
fn revoke_live_client() {
    let mut c = Client::demo();
    assert_eq!(c.ask("get_project", json!({"id":"A"}))["id"], "A");
    c.local("revoke", json!({"client":"test"}));
    assert_eq!(
        c.ask("get_project", json!({"id":"A"}))["code"],
        "UNAUTHORIZED"
    );
}
#[test]
fn credentials_rotate_persist_and_are_bound_to_workspace() {
    let mut c = Client::demo();
    let old = c.token.clone();
    c.grant(json!(["B"]), json!(["read"]));
    let current = c.token.clone();
    let clients = c.local("clients", json!({})).to_string();
    assert!(!clients.contains(&current));
    c.host = axis_mcp::Service::open(&c.home).unwrap();
    c.token = old;
    assert_eq!(
        c.ask("get_project", json!({"id":"A"}))["code"],
        "UNAUTHORIZED"
    );
    c.token = current;
    assert_eq!(c.ask("get_project", json!({"id":"B"}))["id"], "B");
    assert_eq!(
        c.ask("get_project", json!({"id":"A"})),
        json!({"code":"FORBIDDEN"})
    );
    c.context.workspace = "restored".into();
    assert_eq!(
        c.ask("get_project", json!({"id":"B"}))["code"],
        "UNAUTHORIZED"
    );
}
