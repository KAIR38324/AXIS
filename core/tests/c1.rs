mod support;
use serde_json::json;
use support::Lab;

#[test]
fn c1() {
    let mut db = Lab::at("研发 甲");
    let a = db.call("project.create", json!({"name":"甲"}));
    db.reopen();
    assert_eq!(db.call("get", json!({"id":a["id"]}))["name"], "甲");
}

#[test]
fn distinct_projects_and_revision_survive_reopen() {
    let mut h = Lab::demo();
    let a = h.call("project.create", json!({"name":"甲"}));
    assert_eq!(a["revision"], 2);
    assert!(a["opId"].is_string() && a["id"].is_string());
    h.reopen();
    let b = h.call("project.create", json!({"name":"甲"}));
    assert_ne!(a["id"], b["id"]);
    assert_eq!(b["revision"], 3);
    assert_eq!(h.call("get", json!({"id":"T2"}))["name"], "设备选型");
    assert!(h.file("模拟 文件").is_file());
}
