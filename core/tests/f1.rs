mod support;
use serde_json::json;
use support::Lab;
#[test]
fn f1() {
    let mut h = Lab::demo();
    let q = json!({"id":"T2","field":"priority"});
    h.call(
        "value.set",
        json!({"id":"T2","field":"priority","value":null}),
    );
    assert!(h.call("value.get", q.clone())["value"].is_null());
    h.call(
        "value.set",
        json!({"id":"T2","field":"priority","inherit":true}),
    );
    assert_eq!(h.call("value.get", q.clone())["value"], "高");
    h.call("project.edit", json!({"id":"A","priority":"low"}));
    let v = h.call("value.get", q.clone());
    assert_eq!(v["source"], "P");
    assert_eq!(v["raw"], "high");
    assert_eq!(
        h.call(
            "color.resolve",
            json!({"id":"T2","field":"projectPriority","colors":{"low":"blue"}})
        )["color"],
        "blue"
    );
    h.call(
        "value.set",
        json!({"id":"P","field":"priority","inherit":true}),
    );
    assert_eq!(h.call("value.get", q)["source"], "A");
}
#[test]
fn palette() {
    let mut h = Lab::demo();
    let f=h.call("field.define",json!({"project":"A","name":"地点","type":"single","inherit":true,"options":[{"id":"a","name":"上海","color":"blue"}]}));
    let k = &f["id"];
    let q = json!({"id":"T2","field":k});
    assert_eq!(
        h.call("value.set", json!({"id":"P","field":k,"value":"a"}))["raw"],
        "a"
    );
    assert_eq!(h.call("color.resolve", q.clone())["color"], "blue");
    let e = h.call(
        "field.edit",
        json!({"field":k,"options":[{"id":"a","name":"北京","color":"red"}]}),
    );
    assert_eq!(h.call("value.get", q.clone())["value"], "北京");
    h.call("undo", json!({"opId":e["opId"]}));
    assert_eq!(h.call("color.resolve", q.clone())["color"], "blue");
    h.call("redo", json!({"opId":e["opId"]}));
    h.call(
        "value.set",
        json!({"id":"T2","field":"manualColor","value":"yellow"}),
    );
    h.reopen();
    assert_eq!(h.call("color.resolve", q.clone())["color"], "yellow");
    h.call(
        "value.set",
        json!({"id":"T2","field":"manualColor","value":null}),
    );
    assert_eq!(h.call("color.resolve", q.clone())["color"], "red");
    h.call("complete", json!({"id":"T2"}));
    assert_eq!(
        h.call(
            "color.resolve",
            json!({"id":"T2","field":"status","colors":{"done":"green"}})
        )["color"],
        "green"
    );
    assert!(h.call("value.get", json!({"id":"B","field":k}))["code"].is_string());
    h.call("field.edit", json!({"field":k,"options":[]}));
    assert_eq!(h.call("value.get", q.clone())["value"], "北京");
    h.call("field.archive", json!({"field":k}));
    assert_eq!(h.call("value.get", q)["archived"], true);
    assert!(h.call("value.set", json!({"id":"P","field":k,"value":null}))["code"].is_string());
}
#[test]
fn conversion() {
    let mut h = Lab::demo();
    let f = h.call("field.define", json!({"name":"估价","type":"text"}));
    let k = &f["id"];
    let q = json!({"id":"B","field":k});
    h.call("value.set", json!({"id":"B","field":k,"value":"foo"}));
    let c = json!({"field":k,"type":"number"});
    let p = h.call("field.convert", c.clone());
    assert_eq!(p["invalid"], json!(["B"]));
    assert_eq!(h.call("value.get", q.clone())["value"], "foo");
    h.call("value.set", json!({"id":"B","field":k,"value":"0"}));
    let p = h.call("field.convert", c.clone());
    let r = h.call(
        "field.convert",
        json!({"field":k,"type":"number","confirm":p["preview"]}),
    );
    assert_eq!(h.call("value.get", q.clone())["value"], 0);
    h.call("undo", json!({"opId":r["opId"]}));
    assert_eq!(h.call("value.get", q)["value"], "0");
    for field in [
        "parent",
        "project",
        "progress",
        "dependencies",
        "bind",
        "references",
        "start",
        "actual",
    ] {
        assert!(
            h.call("value.set", json!({"id":"T2","field":field,"value":"B"}))["code"].is_string()
        );
    }
}
#[test]
fn limited_scope_and_undo() {
    let mut h = Lab::demo();
    let d = h.call(
        "field.define",
        json!({"project":"A","name":"选中","type":"checkbox"}),
    );
    let k = &d["id"];
    h.context.projects = vec!["B".into()];
    assert_eq!(
        h.call("field.edit", json!({"field":k,"name":"串改"}))["code"],
        "FORBIDDEN"
    );
    assert_eq!(
        h.call("field.list", json!({"project":"B"}))["fields"],
        json!([])
    );
    assert_eq!(
        h.call("field.define", json!({"name":"全局","type":"text"}))["code"],
        "FORBIDDEN"
    );
    h.context.projects = vec!["A".into()];
    assert_eq!(
        h.call("value.set", json!({"field":k,"id":"P","value":false}))["value"],
        false
    );
    assert_eq!(
        h.call("undo", json!({"opId":d["opId"]}))["code"],
        "CONFLICT"
    );
}
#[test]
fn cancel_and_rollback() {
    let mut h = Lab::demo();
    let d = h.call("field.define", json!({"name":"日期","type":"date"}));
    let k = &d["id"];
    let q = json!({"field":k,"id":"T2"});
    assert!(
        h.call(
            "value.set",
            json!({"field":k,"id":"T2","value":"2026-02-29"})
        )["code"]
            .is_string()
    );
    h.call(
        "value.set",
        json!({"field":k,"id":"T2","value":"2026-02-28"}),
    );
    assert_eq!(h.call("get", json!({"id":"T2"}))["start"], "2026-12-04");
    let p = h.call("field.convert", json!({"field":k,"type":"text"}));
    assert_eq!(
        h.call(
            "field.convert",
            json!({"field":k,"type":"text","cancel":p["preview"]})
        )["cancelled"],
        true
    );
    assert!(
        h.call(
            "field.convert",
            json!({"field":k,"type":"text","confirm":p["preview"]})
        )["code"]
            .is_string()
    );
    h.fail_next("receipt");
    assert!(h.call("field.archive", json!({"field":k}))["code"].is_string());
    assert_eq!(h.call("value.get", q)["archived"], false);
}
#[test]
fn types_and_stage() {
    let mut h = Lab::demo();
    for (ty, v, bad) in [
        ("member", json!("u1"), json!("")),
        ("attachment", json!("SHARED"), json!(1)),
        (
            "link",
            json!({"url":"https://example.org","text":"网址"}),
            json!({"url":""}),
        ),
        ("percent", json!(0), json!(101)),
        ("multi", json!(["a", "b"]), json!(["a", "a"])),
    ] {
        let mut d = json!({"name":ty,"type":ty});
        if ty == "multi" {
            d["options"] = json!([{"id":"a","name":"甲","color":"red"},{"id":"b","name":"乙"}]);
        }
        let f = h.call("field.define", d);
        let k = &f["id"];
        assert_eq!(
            h.call("value.set", json!({"id":"E","field":k,"value":v}))["raw"],
            v
        );
        assert!(h.call("value.set", json!({"id":"E","field":k,"value":bad}))["code"].is_string());
        assert_eq!(h.call("value.get", json!({"id":"E","field":k}))["raw"], v);
    }
    let stage = h.call("stage.create", json!({"project":"A","name":"阶段"}));
    let child = h.call(
        "task.create",
        json!({"project":"A","parent":stage["id"],"name":"任务"}),
    );
    let id = stage["id"].as_str().unwrap();
    assert_eq!(
        h.call(
            "color.resolve",
            json!({"id":child["id"],"field":"stage","colors":{(id):"red"}})
        )["color"],
        "red"
    );
}

#[test]
fn multi_color_order_and_fallback() {
    let mut h = Lab::demo();
    let d=h.call("field.define",json!({"name":"组","type":"multi","options":[
 {"id":"a","name":"甲"},{"id":"b","name":"乙","color":"blue"},{"id":"c","name":"丙","color":"red"}
 ]}));
    let k = &d["id"];
    h.call(
        "value.set",
        json!({"id":"T2","field":k,"value":["c","b","a"]}),
    );
    let q = json!({"id":"T2","field":k,"colors":{"c":"purple","b":"green"}});
    h.call(
        "value.set",
        json!({"id":"T2","field":"manualColor","value":"orange"}),
    );
    assert_eq!(h.call("color.resolve", q.clone())["color"], "orange");
    h.call(
        "value.set",
        json!({"id":"T2","field":"manualColor","value":null}),
    );
    assert_eq!(h.call("color.resolve", q)["color"], "green");
    assert_eq!(
        h.call(
            "color.resolve",
            json!({"id":"T2","field":k,"colors":{"c":"purple"}})
        )["color"],
        "purple"
    );
    assert_eq!(
        h.call("color.resolve", json!({"id":"T2","field":k}))["color"],
        "blue"
    );
}
