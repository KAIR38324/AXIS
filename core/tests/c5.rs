mod support;
use serde_json::json;
use support::Lab;

#[test]
fn c5() {
    let mut h = Lab::demo();
    let a = h.call("rename", json!({"id":"T2","name":"甲"}));
    h.call("rename", json!({"id":"T2","name":"乙"}));
    assert_eq!(
        h.call("undo", json!({"opId":a["opId"]}))["code"],
        "CONFLICT"
    );
    assert_eq!(h.call("get", json!({"id":"T2"}))["name"], "乙");
    assert_eq!(h.call("history", json!({}))["count"], 2);
}

#[test]
fn whole_group() {
    let mut h = Lab::demo();
    let a=h.call("batch",json!({"ops":[{"op":"rename","id":"T2","name":"甲"},{"op":"rename","id":"T2","name":"乙"},{"op":"rename","id":"B-task","name":"丙"}]}));
    let q = json!({"opId":a["opId"]});
    h.call("task.edit", json!({"id":"T2","priority":"low"}));
    h.context.projects = vec!["A".into()];
    assert_eq!(h.call("undo", q.clone())["code"], "FORBIDDEN");
    h.context.projects = vec!["*".into()];
    let u = h.call("undo", q.clone());
    assert_eq!(u["revision"], 4);
    assert_eq!(h.call("get", json!({"id":"T2"}))["name"], "设备选型");
    assert_eq!(h.call("get", json!({"id":"T2"}))["priority"], "low");
    assert_eq!(h.call("get", json!({"id":"B-task"}))["name"], "B-task");
    h.reopen();
    assert_eq!(h.call("redo", json!({"opId":u["opId"]}))["revision"], 5);
    assert_eq!(h.call("get", json!({"id":"T2"}))["name"], "乙");
    assert_eq!(h.call("get", json!({"id":"B-task"}))["name"], "丙");
    assert_eq!(h.call("undo", q.clone())["revision"], 6);
    h.call("rename", json!({"id":"P","name":"新"}));
    assert_eq!(h.call("redo", q)["code"], "CONFLICT");
    assert_eq!(h.call("history", json!({}))["count"], 6);
}

#[test]
fn clear_history() {
    let mut h = Lab::demo();
    let a = h.call("supplement", json!({"id":"N","base":"B0"}));
    assert_eq!(
        h.call("undo", json!({"opId":a["opId"]}))["code"],
        "IRREVERSIBLE"
    );
    let baseline = h.call("compare", json!({"id":"N","base":"B0"}));
    let q = json!({"id":"T2","name":"甲","key":"old"});
    h.call("rename", q.clone());
    let p = h.call("history.clear", json!({}));
    assert_eq!(p["count"], 2);
    let confirm = json!({"confirm":p["token"]});
    h.context.origin = "mcp".into();
    assert_eq!(
        h.call("history.clear", confirm.clone())["code"],
        "FORBIDDEN"
    );
    h.context.origin = "ui".into();
    assert_eq!(h.call("history.clear", confirm)["cleared"], 2);
    assert_eq!(h.call("history", json!({}))["count"], 0);
    assert_eq!(h.call("get", json!({"id":"T2"}))["name"], "甲");
    assert_eq!(h.call("compare", json!({"id":"N","base":"B0"})), baseline);
    assert!(h.call("rename", q)["code"].is_string());
    assert_eq!(h.call("history", json!({}))["count"], 0);
}
#[test]
fn clear_confirmation_is_bound() {
    let mut h = Lab::demo();
    h.call("rename", json!({"id":"P","name":"新"}));
    let p = h.call("history.clear", json!({}));
    let q = json!({"confirm":p["token"]});
    h.context.now = "2026-12-21T08:05:00+08:00".into();
    assert_eq!(h.call("history.clear", q)["code"], "CONFLICT");
    let p = h.call("history.clear", json!({}));
    let q = json!({"confirm":p["token"]});
    h.call("rename", json!({"id":"P","name":"新2"}));
    assert_eq!(h.call("history.clear", q)["code"], "CONFLICT");
    let p = h.call("history.clear", json!({}));
    let q = json!({"confirm":p["token"]});
    h.fail_next("receipt");
    assert_eq!(h.call("history.clear", q)["code"], "WRITE_FAILED");
    assert_eq!(h.call("history", json!({}))["count"], 2);
}

#[test]
fn create_and_structure() {
    let mut h = Lab::demo();
    let a = h.call("task.create", json!({"project":"A","name":"test"}));
    let q = json!({"opId":a["opId"]});
    assert_eq!(h.call("undo", q.clone())["revision"], 3);
    assert_eq!(h.call("redo", q.clone())["revision"], 4);
    h.call("task.create", json!({"parent":a["id"],"name":"child"}));
    assert_eq!(h.call("undo", q)["code"], "CONFLICT");
    let b = h.call("tree.move", json!({"id":"D3","parent":"P"}));
    h.call("tree.move", json!({"id":"D2","parent":"D3"}));
    assert_eq!(
        h.call("undo", json!({"opId":b["opId"]}))["code"],
        "CONFLICT"
    );
    assert_eq!(h.call("get", json!({"id":"D3"}))["parent"], "P");
}

#[test]
fn audit_and_batch_refusal() {
    let mut h = Lab::demo();
    h.context.origin = "mcp".into();
    let a=h.call("batch",json!({"reason":"修改标题","ops":[{"op":"rename","id":"T2","name":"甲"},{"op":"rename","id":"P","name":"乙"}]}));
    let event = h.call("history", json!({}))["events"][0].clone();
    assert_eq!(event["reason"], "修改标题");
    assert_eq!(event["origin"], "mcp");
    assert_eq!(event["now"], h.context.now);
    assert_eq!(event["draft"]["before"][0]["name"], "设备选型");
    h.call("rename", json!({"id":"T2","name":"后写"}));
    assert_eq!(
        h.call("undo", json!({"opId":a["opId"]}))["code"],
        "CONFLICT"
    );
    assert_eq!(h.call("get", json!({"id":"P"}))["name"], "乙");
}
#[test]
fn refusal_consumes_preview() {
    let mut h = Lab::demo();
    let p = h.call("history.clear", json!({}));
    assert_eq!(
        h.call("history.clear", json!({"cancel":p["token"]}))["cancelled"],
        true
    );
    assert_eq!(
        h.call("history.clear", json!({"confirm":p["token"]}))["code"],
        "CONFLICT"
    );
}

#[test]
fn review_restore_children() {
    for (root, parent) in [("P", "P"), ("P", "D4"), ("A", "A")] {
        let mut h = Lab::demo();
        assert!(h.call("trash", json!({"id":root}))["revision"].is_number());
        let restore = h.call("restore", json!({"id":root}));
        assert!(restore["opId"].is_string());
        let child = h.call("task.create", json!({"name":"new","parent":parent}));
        assert!(child["id"].is_string());
        assert_eq!(
            h.call("undo", json!({"opId":restore["opId"]}))["code"],
            "CONFLICT"
        );
        h.reopen();
        assert!(
            h.call("tree.list", json!({}))["rows"]
                .as_array()
                .unwrap()
                .iter()
                .any(|row| row["id"] == child["id"])
        );
    }
}
#[test]
fn review_step_reason() {
    let mut h = Lab::demo();
    h.call(
        "batch",
        json!({"reason":"group","ops":[{"op":"rename","id":"T2","name":"new","reason":"step"}]}),
    );
    h.reopen();
    let history = h.call("history", json!({}));
    assert_eq!(history["events"][0]["draft"]["steps"][0]["reason"], "step");
    assert_eq!(
        h.call(
            "batch",
            json!({"ops":[{"op":"rename","id":"T2","name":"bad","reason":" "}]})
        )["code"],
        "INVALID"
    );
}
