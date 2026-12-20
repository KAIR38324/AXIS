mod support;
use serde_json::{Value, json};
use support::Client;
fn lab() -> Client {
    let mut c = Client::demo();
    c.grant(json!(["A"]), json!(["read", "maintenance"]));
    c
}
fn request(c: &mut Client) -> Value {
    let p = c.ask("purge", json!({"id":"TRASH","key":"once","revision":1}));
    assert_eq!(p["code"], "CONFIRM_REQUIRED", "{p}");
    assert!(p["token"].is_null());
    p
}
#[test]
fn stale_preview() {
    let mut c = lab();
    let p = request(&mut c);
    c.local("restore", json!({"id":"TRASH"}));
    assert_eq!(
        c.local("approve", json!({"ticket":p["ticket"]}))["code"],
        "CONFLICT"
    );
    assert_eq!(c.local("get", json!({"id":"TRASH"}))["id"], "TRASH");
}
#[test]
fn expired_ticket() {
    let mut c = lab();
    let p = request(&mut c);
    assert!(p["expiresAt"].is_string());
    c.context.now = "2026-12-21T08:06:00+08:00".into();
    assert_eq!(
        c.local("approve", json!({"ticket":p["ticket"]}))["code"],
        "EXPIRED"
    );
    assert_eq!(c.store.revision().unwrap(), 1);
}
#[test]
fn revocation_denial_and_forgery_never_commit() {
    for mode in ["reject", "revoke"] {
        let mut c = lab();
        let p = request(&mut c);
        let a = json!({"ticket":p["ticket"]});
        assert_eq!(c.ask("approve", a.clone())["code"], "UNKNOWN_TOOL");
        assert_eq!(
            c.ask(
                "purge",
                json!({"id":"TRASH","confirm":"fake","key":"fake","revision":1})
            )["code"],
            "INVALID"
        );
        if mode == "revoke" {
            c.local("revoke", json!({"client":"test"}));
        } else {
            assert_eq!(c.local("reject", a.clone())["code"], "REJECTED");
        }
        assert!(c.local("approve", a)["code"].is_string());
        assert_eq!(c.store.revision().unwrap(), 1);
    }
}
#[test]
fn same_key_same_ticket_user_approves_once() {
    let mut c = lab();
    let p = request(&mut c);
    assert_eq!(request(&mut c), p);
    assert_eq!(
        c.ask("purge", json!({"id":"P","key":"once","revision":1}))["code"],
        "KEY_REUSE"
    );
    let pending = c.local("pending", json!({}));
    assert_eq!(pending["items"][0]["count"], 1, "{pending}");
    let a = json!({"ticket":p["ticket"]});
    let result = c.local("approve", a.clone());
    assert_eq!(result["revision"], 2, "{result}");
    assert!(c.local("approve", a)["code"].is_string());
    c.host = axis_mcp::Service::open(&c.home).unwrap();
    assert_eq!(
        c.ask("purge", json!({"id":"TRASH","key":"once","revision":1}))["opId"],
        result["opId"]
    );
    assert_eq!(c.store.revision().unwrap(), 2);
}
#[test]
fn clear_history_requires_full_scope_and_local_approval() {
    let mut c = lab();
    assert_eq!(c.ask("history_clear", json!({}))["code"], "FORBIDDEN");
    c.local("rename", json!({"id":"T2","name":"设备"}));
    c.grant(json!(["*"]), json!(["read", "maintenance"]));
    let p = c.ask("history_clear", json!({"key":"clear","revision":2}));
    assert_eq!(p["code"], "CONFIRM_REQUIRED");
    let confirmed = c.local("approve", json!({"ticket":p["ticket"]}));
    assert_eq!(confirmed["revision"], 3, "{confirmed}");
    assert_eq!(c.local("history", json!({}))["count"], 0);
}
#[test]
fn high_risk_calls_require_client_identity_and_revision() {
    let mut c = lab();
    for args in [
        json!({"id":"TRASH","key":"missing"}),
        json!({"id":"TRASH","revision":1}),
    ] {
        assert_eq!(c.ask("purge", args)["code"], "INVALID");
    }
    assert_eq!(c.local("pending", json!({}))["items"], json!([]));
    let list = c.wire(json!({"jsonrpc":"2.0","method":"tools/list","id":2}));
    let purge = list["result"]["tools"]
        .as_array()
        .unwrap()
        .iter()
        .find(|e| e["name"] == "purge")
        .unwrap();
    assert_eq!(
        purge["inputSchema"]["required"],
        json!(["id", "key", "revision"])
    );
}
