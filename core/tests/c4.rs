mod support;
use serde_json::json;
use support::Lab;

#[test]
fn c4() {
    let mut h = Lab::demo();
    let q = json!({"key":"k","ops":[{"op":"rename","id":"T2","name":"甲"}]});
    h.fail_next("receipt");
    assert_eq!(h.call("batch", q.clone())["code"], "WRITE_FAILED");
    h.reopen();
    assert_eq!(h.call("history", json!({}))["count"], 0);
    assert_eq!(h.call("get", json!({"id":"T2"}))["name"], "设备选型");
    let a = h.call("batch", q.clone());
    assert!(a["opId"].is_string());
    assert_eq!(a["revision"], 2);
    h.reopen();
    assert_eq!(h.call("batch", q), a);
    assert_eq!(
        h.call("batch", json!({"key":"k","ops":[]}))["code"],
        "KEY_REUSE"
    );
    assert_eq!(h.call("history", json!({}))["count"], 1);
}

#[test]
fn sequential_and_atomic() {
    let mut h = Lab::demo();
    let mut q = json!({"ops":[{"op":"rename","id":"T2","name":"first"},{"op":"task.edit","id":"T2","priority":"bad"}]});
    assert_eq!(h.call("batch", q.clone())["code"], "INVALID");
    assert_eq!(h.call("get", json!({"id":"T2"}))["name"], "设备选型");
    q["ops"][1]["priority"] = json!("low");
    assert_eq!(h.call("batch", q)["revision"], 2);
    let t = h.call("get", json!({"id":"T2"}));
    assert_eq!(t["name"], "first");
    assert_eq!(t["priority"], "low");
}

#[test]
fn replay_before_domain_validation_and_revision() {
    let mut h = Lab::demo();
    let q = json!({"id":"N","base":"B0","key":"k","revision":1});
    h.fail_next("receipt");
    assert_eq!(h.call("supplement", q.clone())["code"], "WRITE_FAILED");
    let r = h.call("supplement", q.clone());
    assert_eq!(r["added"], true);
    h.reopen();
    assert_eq!(h.call("supplement", q), r);
    assert_eq!(
        h.call("rename", json!({"id":"T2","name":"bad","revision":1}))["code"],
        "CONFLICT"
    );
}

#[test]
fn authorization_on_every_attempt() {
    let mut h = Lab::demo();
    let q = json!({"key":"k","ops":[{"op":"rename","id":"T2","name":"first"},{"op":"rename","id":"B-task","name":"other"}]});
    h.context.projects = vec!["A".into()];
    let denied = json!({"code":"FORBIDDEN"});
    assert_eq!(h.call("batch", q.clone()), denied);
    assert_eq!(h.call("get", json!({"id":"T2"}))["name"], "设备选型");
    h.context.projects.push("B".into());
    assert_eq!(h.call("batch", q.clone())["revision"], 2);
    h.context.projects.pop();
    assert_eq!(h.call("batch", q.clone()), denied);
    h.context.projects.push("B".into());
    h.context.scopes = vec!["read".into()];
    assert_eq!(h.call("batch", q), denied);
}

#[test]
fn independent_principals() {
    let mut h = Lab::demo();
    let q = json!({"key":"k","id":"T2","name":"one"});
    h.context.workspace = "a:b".into();
    h.context.actor = "c".into();
    assert_eq!(h.call("rename", q.clone())["revision"], 2);
    h.context.actor = "b:c".into();
    assert_eq!(h.call("rename", q.clone())["revision"], 3);
    h.context.workspace = "a".into();
    assert_eq!(h.call("rename", q)["revision"], 4);
}

#[test]
fn mixed_batch() {
    let mut h = Lab::demo();
    let q = json!({"key":"mix","ops":[{"op":"rename","id":"N","name":"new"},{"op":"supplement","id":"N","base":"B0"}]});
    h.fail_next("receipt");
    assert_eq!(h.call("batch", q.clone())["code"], "WRITE_FAILED");
    h.reopen();
    assert_eq!(h.call("get", json!({"id":"N"}))["name"], "N");
    let r = h.call("batch", q.clone());
    assert_eq!(r["results"][1]["added"], true);
    h.reopen();
    assert_eq!(h.call("batch", q), r);
    assert_eq!(h.call("history", json!({}))["count"], 1);
}

#[test]
fn batch_scope_alone_cannot_authorize_nested_commands() {
    let mut h = Lab::demo();
    let q = json!({"key":"mix","ops":[{"op":"rename","id":"N","name":"new"}]});
    assert_eq!(h.call("batch", q.clone())["revision"], 2);
    h.context.scopes = vec!["batch".into()];
    assert_eq!(h.call("batch", q), json!({"code":"FORBIDDEN"}));
}
