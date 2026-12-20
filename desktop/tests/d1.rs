mod support;

use axis_desktop::Host;
use serde_json::json;
use support::Rig;

#[test]
fn d1() {
    let mut r = Rig::demo();
    let a = r.call("host.launch", json!({}));
    let b = r.call("host.launch", json!({}));
    assert_eq!(a["workspace"], b["workspace"]);
    assert_eq!(b["writers"], 1);
    assert_eq!(r.call("get", json!({"id":"T2"}))["name"], "设备选型");
    let alias = r.path().join(".");
    assert!(matches!(Host::open(&alias),Err(e) if e.code=="ALREADY_OPEN"));
    let other = tempfile::tempdir().unwrap();
    let mut host = Host::open(other.path()).unwrap();
    assert_eq!(
        host.dispatch(json!({"op":"tree.list","args":{}}))["projects"],
        json!([])
    );
    let project = host.dispatch(json!({"op":"project.create","args":{"name":"新项目"}}));
    assert_eq!(project["revision"], 2, "{project}");
    drop(host);
    let mut reopened = Host::open(other.path()).unwrap();
    assert_eq!(
        reopened.dispatch(json!({"op":"get","args":{"id":project["id"]}}))["name"],
        "新项目"
    );
}

#[test]
fn local_identity_and_notifications_follow_commit_not_request() {
    let mut r = Rig::demo();
    let changes = std::sync::Arc::new(std::sync::Mutex::new(vec![]));
    let seen = changes.clone();
    r.host()
        .on_change(move |change| seen.lock().unwrap().push(change));
    let request = json!({"op":"project.create","args":{"name":"测试"},"revision":1,"key":"once","actor":"spoof","origin":"mcp","workspace":"remote","scopes":[],"projects":[],"now":"2100"});
    let committed = r.host().dispatch(request.clone());
    assert_eq!(committed["revision"], 2, "{committed}");
    assert_eq!(r.host().dispatch(request), committed);
    assert_eq!(
        r.call("project.create", json!({"name":"旧页面","revision":1}))["code"],
        "CONFLICT"
    );
    r.fail("receipt");
    assert_eq!(
        r.call("project.create", json!({"name":"回滚"}))["code"],
        "WRITE_FAILED"
    );
    let history = r.call("history", json!({}));
    let event = &history["events"][0];
    assert_eq!(event["actor"], "local", "{history}");
    assert_eq!(event["origin"], "ui");
    assert_ne!(event["workspace"], "remote");
    assert_eq!(event["now"], "2026-12-21T08:00:00+08:00");
    assert_eq!(
        *changes.lock().unwrap(),
        vec![json!({"opId":committed["opId"],"revision":2,"ids":[committed["id"]]})]
    );
}
