mod support;
use serde_json::json;
use support::Lab;

#[test]
fn reorder_preserves_bound_milestone_and_hidden_siblings() {
    let mut h = Lab::demo();
    let original = h.call("get", json!({"id":"MB"}));
    let args = json!({"id":"MB","parent":"P","afterId":"DONE"});
    let moved = h.call("tree.move", args);
    assert_eq!(moved["id"], "MB", "{moved}");
    h.reopen();
    let snapshot = h.call("tree.list", json!({"projects":["A"]}));
    let rows = snapshot["rows"].as_array().unwrap();
    let pos = |id: &str| rows.iter().position(|r| r["id"] == id).unwrap();
    assert_eq!(pos("MB"), pos("DONE") + 1);
    assert!(pos("T2") < pos("DONE"));
    let node = h.call("get", json!({"id":"MB"}));
    for key in ["bind", "name", "start", "end", "baseline", "project"] {
        assert_eq!(node[key], original[key]);
    }
    for invalid in [
        json!({"id":"T2","parent":"P","beforeId":"B-task"}),
        json!({"id":"T2","parent":"P","afterId":"DONE","index":0}),
        json!({"id":"T2","parent":"P","afterId":"T2"}),
    ] {
        assert_eq!(h.call("tree.move", invalid)["code"], "INVALID");
    }
    assert!(h.call("undo", json!({"opId":moved["opId"]}))["code"].is_null());
    assert_eq!(
        h.call("get", json!({"id":"MB"}))["parent"],
        original["parent"]
    );
}
#[test]
fn quick_create_with_dates_is_one_reversible_edit() {
    let mut h = Lab::demo();
    let op = "task.create";
    for (start, end) in [("2026-12-07", "2026-12-04"), ("2026-02-29", "2026-03-01")] {
        let invalid = json!({"parent":"A","name":"test","start":start,"end":end});
        assert_eq!(h.call(op, invalid)["code"], "INVALID");
    }
    let q = json!({"parent":"A","name":"test","start":"2026-12-04","end":"2026-12-07"});
    let v = h.call(op, q.clone());
    assert_eq!(v["end"], q["end"]);
    assert_eq!(v["revision"], 2);
    assert_eq!(h.call("undo", json!({"opId":v["opId"]}))["revision"], 3);
    assert_eq!(h.call("get", json!({"id":v["id"]}))["code"], "NOT_FOUND");
}
#[test]
fn c2() {
    let mut h = Lab::demo();
    assert_eq!(
        h.call("tree.list", json!({"sets":["G1","G2"]}))["projects"],
        json!(["A", "B"])
    );
    assert_eq!(
        h.call("tree.move", json!({"id":"P","parent":"D4"}))["code"],
        "CYCLE"
    );
    assert_eq!(h.call("get", json!({"id":"D4"}))["depth"], 4);
}
#[test]
fn memberships() {
    let mut h = Lab::demo();
    let p = h.call("project.create", json!({"name":"p"}));
    let g = h.call(
        "set.create",
        json!({"name":"g","projects":[p["id"],"A","A"]}),
    );
    assert_eq!(g["projects"], json!([p["id"], "A"]));
    assert_eq!(
        h.call("set.edit", json!({"id":g["id"],"projects":["A"]}))["projects"],
        json!(["A"])
    );
    assert_eq!(
        h.call("project.edit", json!({"id":p["id"],"name":"q"}))["name"],
        "q"
    );
    assert!(h.call("set.edit", json!({"id":"G1","projects":["P"]}))["code"].is_string());
    assert_eq!(
        h.call("tree.list", json!({"projects":["B"],"sets":["G1",g["id"]]}))["projects"],
        json!(["B", "A"])
    );
}
#[test]
fn subtree_order_and_depth() {
    let mut h = Lab::demo();
    let p = h.call("project.create", json!({"name":"p"}));
    let a = h.call("stage.create", json!({"name":"a","project":p["id"]}));
    let b = h.call("stage.create", json!({"name":"b","parent":a["id"]}));
    assert_eq!(
        h.call("stage.edit", json!({"name":"bb","id":b["id"]}))["name"],
        "bb"
    );
    assert_eq!(
        h.call("tree.move", json!({"id":a["id"],"parent":b["id"]}))["code"],
        "CYCLE"
    );
    let t = h.call("task.create", json!({"name":"t","parent":b["id"]}));
    let u = h.call("task.create", json!({"name":"u","parent":t["id"]}));
    assert_eq!(h.call("get", json!({"id":u["id"]}))["depth"], 2);
    assert!(h.call("tree.move", json!({"id":t["id"],"parent":"A"}))["code"].is_string());
    assert!(h.call("task.edit", json!({"id":t["id"],"parent":"A"}))["code"].is_string());
    assert_eq!(
        h.call(
            "tree.move",
            json!({"id":t["id"],"parent":p["id"],"index":0})
        )["id"],
        t["id"]
    );
    assert_eq!(
        h.call("rename", json!({"id":u["id"],"name":"uu"}))["name"],
        "uu"
    );
    h.reopen();
    let list = h.call("tree.list", json!({"projects":[p["id"]]}));
    let rows = list["rows"].as_array().unwrap();
    assert_eq!(
        rows.iter().map(|r| &r["id"]).collect::<Vec<_>>(),
        vec![&t["id"], &u["id"], &a["id"], &b["id"]]
    );
    assert_eq!(rows[1]["depth"], 2);
    assert_eq!(
        h.call("tree.move", json!({"id":"D2","parent":"A"}))["id"],
        "D2"
    );
    assert_eq!(h.call("get", json!({"id":"D4"}))["depth"], 3);
}
#[test]
fn reorder_then_append_and_reject_invalid_moves() {
    let mut h = Lab::demo();
    let p = h.call("project.create", json!({"name":"p"}));
    let a = h.call("task.create", json!({"project":p["id"],"name":"a"}));
    let b = h.call("task.create", json!({"project":p["id"],"name":"b"}));
    assert_eq!(
        h.call(
            "tree.move",
            json!({"id":b["id"],"parent":p["id"],"index":0})
        )["order"],
        0
    );
    let c = h.call("task.create", json!({"project":p["id"],"name":"c"}));
    assert_eq!(
        h.call("tree.move", json!({"id":a["id"],"parent":a["id"]}))["code"],
        "CYCLE"
    );
    assert_eq!(
        h.call(
            "tree.move",
            json!({"id":b["id"],"parent":p["id"],"index":3})
        )["code"],
        "INVALID"
    );
    h.reopen();
    let rows = h.call("tree.list", json!({"projects":[p["id"]]}));
    let ids: Vec<_> = rows["rows"]
        .as_array()
        .unwrap()
        .iter()
        .map(|r| &r["id"])
        .collect();
    assert_eq!(ids, vec![&b["id"], &a["id"], &c["id"]]);
}
#[test]
fn deep_tasks() {
    let mut h = Lab::demo();
    let mut id = json!("D4");
    for i in 5..=64 {
        id = h.call("task.create", json!({"parent":id,"name":format!("d{i}")}))["id"].clone();
    }
    assert_eq!(h.call("get", json!({"id":id}))["depth"], 64);
    assert_eq!(
        h.call("tree.move", json!({"id":"P","parent":id}))["code"],
        "CYCLE"
    );
}

#[test]
fn review_sets() {
    let mut h = Lab::demo();
    let rows = h.call("tree.list", json!({"sets":["G1","G2"]}));
    assert_eq!(
        rows["rows"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|r| r["id"] == "D4")
            .count(),
        1
    );
    for op in ["archive", "trash"] {
        let mut h = Lab::demo();
        assert!(h.call(op, json!({"id":"G1"}))["revision"].is_number());
        assert_eq!(
            h.call("tree.list", json!({"sets":["G1","G2"]}))["projects"],
            json!(["A"])
        );
    }
}
