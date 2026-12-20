mod support;
use serde_json::json;
use support::Lab;

#[test]
fn s4() {
    let mut h = Lab::demo();
    let moved = h.call("tree.move", json!({"id":"K","parent":"A"}));
    let a = h.call("rollup", json!({"id":"R"}));
    assert_eq!(a["range"], json!(["2026-12-21", "2026-12-21"]));
    assert_eq!(a["direct"], 60);
    assert_eq!(h.call("rollup", json!({"id":"P"}))["progress"], 50);
    h.call("undo", json!({"opId":moved["opId"]}));
    assert_eq!(
        h.call("rollup", json!({"id":"R"}))["range"],
        json!(["2026-12-21", "2026-12-23"])
    );
}

#[test]
fn independent_overrides_and_leaf_weights() {
    let mut h = Lab::demo();
    let span = json!(["2026-12-24", "2026-12-25"]);
    h.call(
        "override.parent",
        json!({"id":"D2","range":span,"progress":100}),
    );
    for id in ["D2", "D3", "D4"] {
        h.call("allocate", json!({"id":id,"min":30}));
    }
    let p = h.call("rollup", json!({"id":"P"}));
    assert_eq!(p["total"], 90);
    assert_eq!(p["progress"], 50);
    assert_eq!(p["range"], json!(["2026-12-04", "2026-12-25"]));
    let q = json!({"id":"D2"});
    assert_eq!(h.call("rollup", q.clone())["progress"], 100);
    h.call("clear.parent", json!({"id":"D2","field":"progress"}));
    let d = h.call("rollup", q.clone());
    assert_eq!(d["progress"], 50);
    assert_eq!(d["range"], span);
    h.call("clear.parent", json!({"id":"D2","field":"range"}));
    assert_eq!(h.call("rollup", q)["range"], json!(null));
}
#[test]
fn positive_work_only() {
    let mut h = Lab::demo();
    h.call("lock", json!({"id":"D2","date":"2026-12-20","min":0}));
    h.call("allocate", json!({"id":"D2","min":90}));
    assert_eq!(h.call("rollup", json!({"id":"D2"}))["range"], json!(null));
    h.call(
        "block.set",
        json!({"id":"D2","date":"2026-12-23","slots":[["09:00","10:00"]]}),
    );
    let d = h.call("rollup", json!({"id":"D2"}));
    assert_eq!(d["range"], json!(["2026-12-23", "2026-12-23"]));
    assert_eq!(d["direct"], 90);
    h.call("lock", json!({"id":"R","date":"2026-12-22","min":15}));
    assert_eq!(h.call("rollup", json!({"id":"R"}))["direct"], 75);
    h.context.projects = vec!["B".into()];
    assert_eq!(h.call("rollup", json!({"id":"R"}))["code"], "FORBIDDEN");
}

#[test]
fn old_automatic_dates_do_not_reappear_after_last_child_leaves() {
    let mut h = Lab::demo();
    h.call("allocate", json!({"id":"E","min":240}));
    h.call("tree.move", json!({"id":"K","parent":"E"}));
    assert_eq!(
        h.call("rollup", json!({"id":"E"}))["range"],
        json!(["2026-12-22", "2026-12-23"])
    );
    h.call("tree.move", json!({"id":"K","parent":"A"}));
    assert_eq!(h.call("rollup", json!({"id":"E"}))["range"], json!(null));
    assert_eq!(h.call("allocation", json!({"id":"E"}))["unassigned"], 240);
}
#[test]
fn automatic_past_share_does_not_extend_manual_parent() {
    let mut h = Lab::demo();
    h.call("task.create", json!({"parent":"Y","name":"child"}));
    h.call("lock", json!({"id":"Y","date":"2026-12-23","min":60}));
    assert_eq!(
        h.call("get", json!({"id":"Y"}))["reserved"]["2026-12-20"],
        120
    );
    assert_eq!(
        h.call("rollup", json!({"id":"Y"}))["range"],
        json!(["2026-12-23", "2026-12-23"])
    );
}

#[test]
fn scheduled_leaf_defaults_to_zero() {
    let mut h = Lab::demo();
    let stage = h.call("stage.create", json!({"project":"A","name":"装配"}))["id"].clone();
    for name in ["已完成", "已排期", "未排期"] {
        let id = h.call("task.create", json!({"parent":stage,"name":name}))["id"].clone();
        if name != "未排期" {
            h.call(
                "resize",
                json!({"id":id,"start":"2026-12-10","end":"2026-12-10"}),
            );
        }
        if name == "已完成" {
            h.call("complete", json!({"id":id}));
        }
    }
    h.call(
        "node.create",
        json!({"parent":stage,"name":"交付","date":"2026-12-12"}),
    );
    assert_eq!(h.call("rollup", json!({"id":stage}))["progress"], 50);
}
