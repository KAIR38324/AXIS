mod support;
use serde_json::json;
use support::Lab;
#[test]
fn s5() {
    let mut h = Lab::demo();
    assert_eq!(
        h.call("node.move", json!({"id":"MB","date":"2026-12-10"}))["code"],
        "DETACH_REQUIRED"
    );
    assert_eq!(
        h.call("node.detach", json!({"id":"MB"}))["date"],
        "2026-12-06"
    );
}
#[test]
fn lifecycle() {
    let mut h = Lab::demo();
    let node = h.call(
        "node.create",
        json!({"parent":"T2","name":"start","date":"2026-12-14","actualEnd":"2026-12-13"}),
    );
    assert_eq!(node["minutes"], 0);
    let id = &node["id"];
    assert_eq!(
        h.call("node.bind", json!({"id":id,"target":"T2","edge":"start"}))["date"],
        "2026-12-04"
    );
    assert_eq!(
        h.call("node.bind", json!({"id":id,"target":"D4","edge":"end"}))["pending"],
        true
    );
    let pending = h.call("get", json!({"id":id}));
    assert!(pending["end"].is_null());
    assert_eq!(pending["actualEnd"], "2026-12-13");
    assert_eq!(
        h.call(
            "node.move",
            json!({"id":id,"detach":true,"date":"2026-12-12"})
        )["date"],
        "2026-12-12"
    );
    assert_eq!(
        h.call("node.list", json!({"parent":"P"}))["nodes"]
            .as_array()
            .unwrap()
            .len(),
        2
    );
    h.call("trash", json!({"id":"T2"}));
    let invalid = h.call("get", json!({"id":"MB"}));
    assert_eq!(invalid["invalid"], true);
    assert_eq!(invalid["end"], "2026-12-06");
    h.call("restore", json!({"id":"T2"}));
    let restored = h.call("get", json!({"id":"MB"}));
    assert_ne!(restored["invalid"], true);
    assert_eq!(restored["bind"], "T2");
    assert_eq!(h.call("get", json!({"id":"MF"}))["end"], "2026-12-10");
}
#[test]
fn cross_project() {
    let mut h = Lab::demo();
    let other = h.call("task.create", json!({"parent":"B","name":"other"}));
    let a = json!({"id":"T2","target":other["id"]});
    let before = h.call("get", json!({"id":"T2"}));
    let result = h.call("dependency.set", a.clone());
    assert_eq!(result["enabled"], true);
    assert_eq!(h.call("get", json!({"id":"T2"}))["end"], before["end"]);
    assert!(h.call("get", json!({"id":other["id"]}))["end"].is_null());
    h.context.projects = vec!["A".into()];
    assert_eq!(
        h.call("undo", json!({"opId":result["opId"]}))["code"],
        "FORBIDDEN"
    );
    assert_eq!(h.call("dependency.set", a)["code"], "FORBIDDEN");
    assert_eq!(
        h.call(
            "node.bind",
            json!({"id":"MB","target":other["id"],"edge":"start"})
        )["code"],
        "FORBIDDEN"
    );
}
#[test]
fn restore_bound_node_rechecks_target_and_undo() {
    let mut h = Lab::demo();
    h.call("node.bind", json!({"id":"MB","target":"D2","edge":"end"}));
    h.call("trash", json!({"id":"MB"}));
    h.call(
        "override.parent",
        json!({"id":"D2","range":["2026-12-24","2026-12-25"]}),
    );
    h.call("restore", json!({"id":"MB"}));
    assert_eq!(h.call("get", json!({"id":"MB"}))["end"], "2026-12-25");
    let clear = h.call("clear.parent", json!({"id":"D2","field":"range"}));
    assert_eq!(h.call("get", json!({"id":"MB"}))["pending"], true);
    h.call("undo", json!({"opId":clear["opId"]}));
    assert_eq!(h.call("get", json!({"id":"MB"}))["end"], "2026-12-25");
}
#[test]
fn dependency_persisted_and_removed() {
    let mut h = Lab::demo();
    for enabled in [true, false] {
        assert_eq!(
            h.call(
                "dependency.set",
                json!({"id":"T2","target":"B-task","enabled":enabled})
            )["enabled"],
            enabled
        );
        h.reopen();
        assert_eq!(
            h.call("get", json!({"id":"T2"}))["dependencies"],
            if enabled {
                json!(["B-task"])
            } else {
                json!([])
            }
        );
    }
}
