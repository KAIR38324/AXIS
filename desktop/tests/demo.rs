use axis_desktop::Host;
use serde_json::json;

#[test]
fn demo_is_explicit_atomic_and_persistent() {
    let temp = tempfile::tempdir().unwrap();
    let dir = temp.path().join("empty");
    let mut host = Host::open_installation(&dir, None).unwrap();
    let tree = json!({"op":"tree.list","args":{"catalog":true}});
    assert_eq!(host.dispatch(tree.clone())["projects"], json!([]));
    let request = json!({"op":"demo.import","args":{},"key":"demo-once","revision":1});
    let reply = host.dispatch(request.clone());
    assert!(reply["id"].is_string(), "{reply}");
    assert_eq!(reply, host.dispatch(request));
    drop(host);
    let mut host = Host::open_installation(&dir, None).unwrap();
    assert_eq!(host.dispatch(tree)["projects"].as_array().unwrap().len(), 1);
    let v = host.dispatch(
        json!({"op":"view.read","args":{"kind":"gantt","project":reply["id"],"compare":true}}),
    );
    let rows = v["rows"].as_array().unwrap();
    assert_eq!(rows.len(), 23);
    let row = |name: &str| rows.iter().find(|r| r["name"] == name).unwrap();
    assert_eq!(row("设备选型")["baseline"]["end"], "2026-12-05");
    assert_eq!(row("样机装配")["progress"], 90);
    assert_eq!(row("通电验证")["dependencies"][0], row("样机装配")["id"]);
}
