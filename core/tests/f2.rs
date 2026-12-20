mod support;
use serde_json::json;
use support::Lab;
#[test]
fn f2() {
    let mut h = Lab::demo();
    let q = json!({"id":"mix","sets":["G1","G2"],"group":["labels","project"],"where":{"id":"E"}});
    h.call("view.save", q);
    h.reopen();
    let v = h.call("view.read", json!({"id":"mix"}));
    assert_eq!(
        (v["count"].as_u64(), v["minutes"].as_u64()),
        (Some(1), Some(240))
    );
    assert_eq!(v["groups"][0]["key"], "一");
    assert_eq!(v["groups"][1]["key"], "二");
    assert_eq!(v["groups"][1]["groups"][0]["ids"], json!(["E"]));
    h.context.projects = vec!["A".into()];
    assert_eq!(
        h.call("view.read", json!({"id":"mix","overrides":{"sets":["G2"]}}))["code"],
        "FORBIDDEN"
    );
    assert_eq!(h.call("view.list", json!({}))["views"], json!([]));
}
#[test]
fn live_config() {
    let mut h = Lab::demo();
    let q = json!({"id":"w","kind":"table","projects":["A"],"range":"thisWeek","where":{"id":["ONE","E"]},"columns":[{"field":"priority","width":90,"visible":true}],"frozen":1,"density":"compact","sort":[{"field":"id","desc":true}],"color":{"field":"priority","colors":{"high":"red"}},"scale":"week","collapsed":["P"]});
    h.call("view.save", q.clone());
    h.call(
        "value.set",
        json!({"id":"E","field":"manualColor","value":"pink"}),
    );
    let r = h.call(
        "view.read",
        json!({"id":"w","overrides":{"density":"large"},"selected":"E"}),
    );
    assert_eq!(r["config"]["density"], "large");
    assert_eq!(r["selected"], "E");
    assert_eq!(r["rows"][0]["id"], "ONE");
    assert_eq!(r["rows"][1]["color"], "pink");
    h.context.now = "2026-12-28T10:00:00+08:00".into();
    assert_eq!(h.call("view.read", json!({"id":"w"}))["count"], 0);
    assert_eq!(h.call("view.list", json!({}))["views"][0], q);
}
#[test]
fn independent() {
    let mut h = Lab::demo();
    h.call("view.save", json!({"id":"a","project":"A","name":"first"}));
    h.call("view.copy", json!({"id":"a","newId":"b","name":"second"}));
    h.call("view.save", json!({"id":"a","name":"new"}));
    assert_eq!(
        h.call("view.read", json!({"id":"b"}))["config"]["name"],
        "second"
    );
    let d = h.call("view.delete", json!({"id":"a"}));
    assert_eq!(
        h.call("view.list", json!({}))["views"]
            .as_array()
            .unwrap()
            .len(),
        1
    );
    h.call("undo", json!({"opId":d["opId"]}));
    assert_eq!(
        h.call("view.read", json!({"id":"a"}))["config"]["name"],
        "new"
    );
    assert_eq!(h.call("get", json!({"id":"E"}))["minutes"], 240);
}
#[test]
fn sources() {
    let mut h = Lab::demo();
    h.call("view.save", json!({"id":"v","project":"A"}));
    assert_eq!(
        h.call("view.read", json!({"kind":"history"}))["rows"][0]["op"],
        "view.save"
    );
    assert_eq!(
        h.call(
            "view.read",
            json!({"kind":"milestones","project":"A","where":{"id":"MB"}})
        )["rows"][0]["date"],
        "2026-12-06"
    );
    let day = h.call("daily", json!({"date":"2026-12-21","project":"A"}));
    assert_eq!(
        h.call("view.read", json!({"kind":"day","project":"A"}))["minutes"],
        day["total"]
    );
    h.context.projects = vec!["A".into()];
    assert_eq!(
        h.call("view.read", json!({"id":"v","overrides":{"project":"B"}}))["code"],
        "FORBIDDEN"
    );
    assert_eq!(
        h.call("view.read", json!({"where":{"id":"B-task"}}))["count"],
        0
    );
}
#[test]
fn fields_and_direct() {
    let mut h = Lab::demo();
    let f=h.call("field.define",json!({"project":"A","name":"地点","type":"single","inherit":true,"options":[{"id":"a","name":"上海","color":"blue"}]}));
    let k = f["id"].as_str().unwrap();
    h.call("value.set", json!({"id":"P","field":k,"value":"a"}));
    h.call(
        "value.set",
        json!({"id":"B-task","field":"manualColor","value":"pink"}),
    );
    let v=h.call("view.read",json!({"projects":["A","B"],"where":{"id":["T2","B-task"]},"group":[k],"color":{"field":k}}));
    assert_eq!(v["rows"][0]["fields"][k]["source"], "P");
    assert_eq!(v["rows"][0]["color"], "blue");
    assert_eq!(v["rows"][1]["color"], "pink");
    assert_eq!(v["rows"][1]["fields"][k], json!(null));
    let d = h.call("view.read", json!({"where":{"id":["R","K","MB"]}}));
    let r = h.call("rollup", json!({"id":"R"}));
    assert_eq!(d["minutes"], r["total"]);
}
#[test]
fn scoped_and_rollback() {
    let mut h = Lab::demo();
    h.context.projects = vec!["A".into()];
    let save = json!({"id":"mine","projects":["A"]});
    h.fail_next("receipt");
    assert!(h.call("view.save", save.clone())["code"].is_string());
    assert_eq!(h.call("view.list", json!({}))["views"], json!([]));
    let op = h.call("view.save", save);
    assert!(op["opId"].is_string());
    h.call("view.save", json!({"id":"mine","name":"edited"}));
    assert_eq!(
        h.call("undo", json!({"opId":op["opId"]}))["code"],
        "CONFLICT"
    );
    h.context.projects = vec!["B".into()];
    assert_eq!(
        h.call("view.delete", json!({"id":"mine"}))["code"],
        "FORBIDDEN"
    );
}
#[test]
fn invalid_range_cannot_replace_saved_view() {
    let mut h = Lab::demo();
    let saved = h.call("view.save", json!({"id":"w","range":"today"}));
    assert_eq!(saved["range"], "today");
    for range in [
        json!("unknown"),
        json!({"start":"2026-12-22","end":"2026-12-21"}),
    ] {
        let result = h.call("view.save", json!({"id":"w","range":range}));
        assert_eq!(result["code"], "INVALID", "{result}");
    }
    h.reopen();
    assert_eq!(
        h.call("view.read", json!({"id":"w"}))["config"]["range"],
        "today"
    );
}
#[test]
fn duplicate_groups() {
    let mut h = Lab::demo();
    let invalid = json!({"id":"dup","group":["labels",{"field":"labels"}]});
    assert_eq!(h.call("view.save", invalid)["code"], "INVALID");
    assert_eq!(h.call("view.list", json!({}))["views"], json!([]));
    assert_eq!(
        h.call(
            "view.read",
            json!({"where":{"id":"E"},"group":["labels","labels"]})
        )["code"],
        "INVALID"
    );
}

#[test]
fn portfolio_scope() {
    let mut h = Lab::demo();
    let catalog = h.call("tree.list", json!({"catalog":true}));
    assert_eq!(catalog["sets"][0]["id"], "G1");
    assert_eq!(catalog["projects"][1]["name"], "B独有");
    h.context.projects = vec!["A".into()];
    assert_eq!(
        h.call("tree.list", json!({"catalog":true}))["code"],
        "FORBIDDEN"
    );
    let view = h.call("view.read", json!({"compare":true,"portfolio":true}));
    assert_eq!(view["projects"], json!(["A"]));
    assert!(view["totals"]["A"]["range"].is_array());
    assert!(view["totals"]["B"].is_null());
    for id in ["DONE", "T2"] {
        let row = view["rows"]
            .as_array()
            .unwrap()
            .iter()
            .find(|r| r["id"] == id)
            .unwrap();
        let compare = h.call("compare", json!({"id":id}));
        assert_eq!(row["delta"], compare["delta"]);
        assert_eq!(row["actualDelta"], compare["actualDelta"]);
    }
}

#[test]
fn version_scope() {
    let mut h = Lab::demo();
    h.call("freeze", json!({"project":"B","base":"B-first"}));
    for p in ["A", "B"] {
        h.call("snapshot", json!({"project":p,"base":p,"name":"同名"}));
    }
    let v = h.call(
        "view.read",
        json!({"compare":true,"bases":{"A":"B1","B":"B-first"}}),
    );
    assert_eq!(v["versions"]["A"][0]["base"], "B0", "{v}");
    assert_eq!(v["versions"]["A"][0]["original"], true);
    assert_eq!(v["versions"]["A"][2]["name"], "同名");
    assert_eq!(v["versions"]["B"][1]["name"], "同名");
    for id in ["T2", "B-task"] {
        let row = v["rows"]
            .as_array()
            .unwrap()
            .iter()
            .find(|r| r["id"] == id)
            .unwrap();
        assert_eq!(row["delta"], 0);
    }
    let other = json!({"compare":true, "bases":{"A":"B"}});
    assert_eq!(
        h.call("view.read", other.clone())["code"],
        "PROJECT_MISMATCH"
    );
    h.context.projects = vec!["A".into()];
    let v = h.call("view.read", json!({"compare":true}));
    assert!(v["versions"]["B"].is_null());
    assert_eq!(v["versions"]["A"].as_array().unwrap().len(), 3);
    for base in ["B", "unknown"] {
        assert_eq!(
            h.call("view.read", json!({"compare":true,"bases":{"A":base}}))["code"],
            "PROJECT_MISMATCH"
        );
    }
}

#[test]
fn supplemental_member_does_not_hide_legacy_catalog() {
    let mut h = Lab::demo();
    h.call(
        "resize",
        json!({"id":"D4","start":"2026-12-09","end":"2026-12-09"}),
    );
    assert_eq!(h.call("supplement", json!({"id":"D4"}))["added"], true);
    let result = h.call("view.read", json!({"compare":true,"project":"A"}));
    assert_eq!(
        result["versions"]["A"][0]["base"], "B0",
        "{}",
        result["code"]
    );
}
