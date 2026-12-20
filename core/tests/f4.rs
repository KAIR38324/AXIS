mod support;
use serde_json::{Value, json};
use support::Lab;
fn ok(h: &mut Lab, op: &str, args: Value) -> Value {
    let v = h.call(op, args);
    assert!(v["code"].is_null(), "{op} {v}");
    v
}
#[test]
fn browse_only_roots_in_archive_and_bin() {
    let mut h = Lab::demo();
    ok(&mut h, "archive", json!({"id":"P"}));
    let q = json!({"browse":true,"scope":"archived"});
    let items = ok(&mut h, "search", q.clone());
    assert!(
        items["hits"]
            .as_array()
            .unwrap()
            .iter()
            .any(|v| v["id"] == "P")
    );
    assert!(
        !items["hits"]
            .as_array()
            .unwrap()
            .iter()
            .any(|v| v["id"] == "D2")
    );
    ok(&mut h, "unarchive", json!({"id":"P"}));
    ok(&mut h, "trash", json!({"id":"P"}));
    let hits = ok(&mut h, "search", json!({"scope":"trash","text":"设备选型"}));
    assert_eq!(hits["hits"][0]["root"], "P");
    h.context.projects = vec!["B".into()];
    assert!(
        ok(&mut h, "search", json!({"browse":true,"scope":"trash"}))["hits"]
            .as_array()
            .unwrap()
            .is_empty()
    );
}
#[test]
fn f4() {
    let mut h = Lab::demo();
    ok(
        &mut h,
        "document.save",
        json!({"id":"P","blocks":[{"type":"mention","target":"T2"}]}),
    );
    ok(&mut h, "rename", json!({"id":"T2","name":"新选型"}));
    let doc = ok(&mut h, "document.get", json!({"id":"P"}));
    assert_eq!(doc["blocks"][0]["target"], "T2");
    assert_eq!(doc["references"][0]["target"], "T2");
    assert_eq!(doc["references"][0]["name"], "新选型");
    assert_eq!(doc["references"][0]["reconnect"], false);
    assert_eq!(
        h.call("reference.list", json!({"id":"T2"}))["from"],
        json!(["P"])
    );
    assert_eq!(h.call("search", json!({"text":"新选型"}))["first"], "T2");
    ok(&mut h, "trash", json!({"id":"T2"}));
    let new = ok(
        &mut h,
        "task.create",
        json!({"project":"A","name":"新选型"}),
    );
    h.reopen();
    let doc = ok(&mut h, "document.get", json!({"id":"P"}));
    assert_eq!(doc["blocks"][0]["target"], "T2");
    assert_eq!(doc["references"][0]["reconnect"], true);
    assert_eq!(
        h.call("reference.list", json!({"id":new["id"]}))["from"],
        json!([])
    );
    assert_eq!(
        h.call("search", json!({"text":"新选型","scope":"trash"}))["first"],
        "T2"
    );
    assert_eq!(
        h.call("search", json!({"text":"新选型"}))["first"],
        new["id"]
    );
}
#[test]
fn template_round_trip() {
    let mut h = Lab::demo();
    let blocks = json!([{"type":"heading","text":"工作计划"},{"type":"paragraph","children":[{"type":"mention","target":"E"},{"type":"checkbox","checked":true},{"type":"attachment","target":"SHARED"},{"type":"link","url":"https://example.org"}]},{"type":"table","rows":[["查表"]]},{"type":"list"},{"type":"image"},{"type":"quote"},{"type":"code"},{"type":"divider"}]);
    ok(
        &mut h,
        "document.save",
        json!({"id":"E","version":1,"blocks":blocks}),
    );
    ok(
        &mut h,
        "log.append",
        json!({"id":"E","kind":"note","text":"实测备注"}),
    );
    let t = ok(&mut h, "template.save", json!({"source":"E"}));
    let copy = ok(
        &mut h,
        "template.apply",
        json!({"id":t["id"],"target":"A","includeAttachments":true,"includeExternal":true}),
    );
    let id = &copy["newId"];
    let doc = ok(&mut h, "document.get", json!({"id":id}));
    assert_eq!(h.call("document.get", json!({"id":"E"}))["blocks"], blocks);
    let mut expected = blocks;
    expected[1]["children"][1]["checked"] = json!(false);
    expected[1]["children"][0]["target"] = id.clone();
    assert_eq!(doc["blocks"], expected);
    assert_eq!(doc["logs"], json!([]));
    ok(
        &mut h,
        "document.save",
        json!({"id":id,"version":doc["version"],"blocks":doc["blocks"]}),
    );
    h.reopen();
    assert_eq!(h.call("document.get", json!({"id":id}))["blocks"], expected);
    assert_eq!(h.call("search", json!({"text":"实测备注"}))["first"], "E");
    assert_eq!(
        h.call("search", json!({"text":"查表"}))["hits"]
            .as_array()
            .unwrap()
            .len(),
        2
    );
}
#[test]
fn scopes() {
    let mut h = Lab::demo();
    ok(
        &mut h,
        "document.save",
        json!({"id":"B-task","blocks":[{"type":"mention","target":"P"}]}),
    );
    ok(&mut h, "archive", json!({"id":"P"}));
    assert_eq!(
        h.call("search", json!({"text":"设备选型"}))["first"],
        Value::Null
    );
    assert_eq!(
        h.call("search", json!({"text":"设备选型","scope":"archived"}))["first"],
        "T2"
    );
    h.context.projects = vec!["A".into()];
    assert_eq!(
        h.call("document.get", json!({"id":"B-task"}))["code"],
        "FORBIDDEN"
    );
    assert_eq!(
        h.call("reference.list", json!({"id":"P"}))["from"],
        json!([])
    );
    assert_eq!(h.call("search", json!({"text":"B独有"}))["hits"], json!([]));
    assert_eq!(
        h.call(
            "document.save",
            json!({"id":"E","blocks":[{"type":"mention","target":"B-task"}]})
        )["code"],
        "FORBIDDEN"
    );
}
#[test]
fn field_hits() {
    let mut h = Lab::demo();
    let f = ok(
        &mut h,
        "field.define",
        json!({"project":"A","name":"地点","type":"single","inherit":true,"options":[{"id":"shid","name":"上海","color":"blue"}]}),
    );
    ok(
        &mut h,
        "value.set",
        json!({"id":"P","field":f["id"],"value":"shid"}),
    );
    for text in ["上海", "shid"] {
        let result = ok(&mut h, "search", json!({"text":text}));
        assert!(
            result["hits"]
                .as_array()
                .unwrap()
                .iter()
                .any(|v| v["project"] == "A"
                    && v["id"] == "T2"
                    && v["locations"][0]["field"] == f["id"])
        );
    }
    assert_eq!(h.call("search", json!({"text":"T2"}))["first"], "T2");
}

#[test]
fn logs_and_undo() {
    let mut h = Lab::demo();
    for kind in ["work", "progress", "note"] {
        ok(
            &mut h,
            "log.append",
            json!({"id":"E","kind":kind,"text":"记录"}),
        );
    }
    let change = ok(
        &mut h,
        "document.save",
        json!({"id":"E","blocks":[{"type":"mention","target":"M3"}]}),
    );
    ok(&mut h, "undo", json!({"opId":change["opId"]}));
    let doc = ok(&mut h, "document.get", json!({"id":"E"}));
    assert_eq!(doc["blocks"], json!([]));
    assert_eq!(doc["logs"][2]["kind"], "note");
    assert!(doc["logs"][0]["at"].is_string());
    assert_eq!(
        h.call("reference.list", json!({"id":"M3"}))["from"],
        json!([])
    );
    for blocks in [
        json!([{"type":"mention"}]),
        json!([{"type":"bad"}]),
        json!([{"type":"paragraph","children":[{"type":"checkbox","checked":"yes"}]}]),
    ] {
        assert!(h.call("document.save", json!({"id":"E","blocks":blocks}))["code"].is_string());
    }
}
