mod support;
use serde_json::{Value, json};
use support::Lab;

fn ok(h: &mut Lab, op: &str, a: Value) -> Value {
    let v = h.call(op, a);
    assert!(v["code"].is_null(), "{op}: {v}");
    v
}
#[test]
fn f3() {
    let mut h = Lab::demo();
    ok(
        &mut h,
        "actual.add",
        json!({"id":"E","date":"2026-12-21","minutes":55}),
    );
    ok(&mut h, "daily.check", json!({"id":"E","date":"2026-12-22"}));
    ok(&mut h, "dependency.set", json!({"id":"E","target":"N"}));
    let saved = ok(&mut h, "template.save", json!({"id":"tpl","source":"E"}));
    assert_eq!(saved["attachments"], json!(["SHARED"]));
    assert_eq!(saved["external"], json!(["N"]));
    ok(&mut h, "rename", json!({"id":"E","name":"later"}));
    h.reopen();
    let menu = ok(&mut h, "template.list", json!({}));
    assert_eq!(
        menu["items"][0],
        json!({"id":"tpl","name":"E","kind":"task"})
    );
    let q = json!({"id":"tpl","target":"B"});
    let x = h.call("template.apply", q.clone());
    let y = h.call("template.apply", q);
    assert!(x["newId"].is_string() && y["newId"].is_string(), "{x} {y}");
    assert_ne!(x["newId"], y["newId"]);
    assert_eq!(x["copiedActualMin"], 0);
    ok(&mut h, "rename", json!({"id":x["newId"],"name":"only x"}));
    let copy = ok(&mut h, "get", json!({"id":y["newId"]}));
    assert_eq!(copy["name"], "E");
    assert_eq!(copy["minutes"], 240);
    assert_eq!(copy["project"], "B");
    for key in ["actual", "files", "dependencies", "checked"] {
        assert!(copy.get(key).is_none(), "{copy}");
    }
    assert_eq!(
        ok(
            &mut h,
            "daily",
            json!({"id":y["newId"],"date":"2026-12-22"})
        )["checked"],
        false
    );
    let z = ok(
        &mut h,
        "template.apply",
        json!({"id":"tpl","target":"B","includeAttachments":true,"includeExternal":true,"start":"2027-01-01"}),
    );
    let kept = ok(&mut h, "get", json!({"id":z["newId"]}));
    assert_eq!(kept["end"], "2027-01-03");
    assert_eq!(kept["files"], json!(["SHARED"]));
    assert_eq!(kept["dependencies"], json!(["N"]));
}
#[test]
fn project_stage_and_field() {
    let mut h = Lab::demo();
    let f = ok(
        &mut h,
        "field.define",
        json!({"name":"zone","project":"A","type":"single","options":[{"id":"east","name":"East"}]}),
    );
    ok(
        &mut h,
        "value.set",
        json!({"id":"P","field":f["id"],"value":"east"}),
    );
    ok(&mut h, "dependency.set", json!({"id":"T2","target":"D4"}));
    let t = ok(&mut h, "template.save", json!({"source":"A"}));
    let x = ok(
        &mut h,
        "template.apply",
        json!({"id":t["id"],"start":"2027-01-01"}),
    );
    let ids = &x["ids"];
    let field = &x["fields"][f["id"].as_str().unwrap()];
    assert!(field.is_string());
    assert_ne!(field, &f["id"]);
    assert_eq!(
        ok(&mut h, "value.get", json!({"id":ids["P"],"field":field}))["value"],
        "East"
    );
    let m = ok(&mut h, "get", json!({"id":ids["MB"]}));
    assert_eq!(m["bind"], ids["T2"]);
    assert_eq!(m["parent"], ids["P"]);
    assert_eq!(m["end"], "2027-01-03");
    assert_eq!(
        ok(&mut h, "get", json!({"id":ids["T2"]}))["dependencies"],
        json!([ids["D4"]])
    );
    assert!(ok(&mut h, "get", json!({"id":ids["DONE"]}))["actualEnd"].is_null());
    let copy = ok(&mut h, "compare", json!({"id":ids["T2"]}));
    assert_eq!(copy["baseline"]["end"], "2027-01-03");
    assert_eq!(copy["delta"], 0);
    ok(&mut h, "undo", json!({"opId":x["opId"]}));
    assert_eq!(h.call("get", json!({"id":ids["P"]}))["code"], "NOT_FOUND");
    ok(&mut h, "redo", json!({"opId":x["opId"]}));
    let stage = ok(&mut h, "stage.create", json!({"name":"s","project":"A"}));
    ok(
        &mut h,
        "template.save",
        json!({"id":"stage","source":stage["id"]}),
    );
    let copy = ok(&mut h, "template.apply", json!({"id":"stage","target":"B"}));
    assert_eq!(
        ok(&mut h, "get", json!({"id":copy["newId"]}))["kind"],
        "stage"
    );
    ok(&mut h, "template.save", json!({"id":"fld","field":f["id"]}));
    let copied = ok(&mut h, "template.apply", json!({"id":"fld","target":"B"}));
    assert_ne!(copied["newId"], f["id"]);
    ok(
        &mut h,
        "value.set",
        json!({"id":"B-task","field":copied["newId"],"value":"east"}),
    );
    assert_eq!(
        h.call("undo", json!({"opId":copied["opId"]}))["code"],
        "CONFLICT"
    );
}
#[test]
fn migration() {
    let mut h = Lab::demo();
    let f = ok(
        &mut h,
        "field.define",
        json!({"name":"src","project":"A","type":"text"}),
    );
    let g = ok(
        &mut h,
        "field.define",
        json!({"name":"dst","project":"B","type":"text"}),
    );
    let z = ok(
        &mut h,
        "field.define",
        json!({"name":"other","project":"A","type":"text"}),
    );
    for field in [&f, &z] {
        ok(
            &mut h,
            "value.set",
            json!({"id":"T2","field":field["id"],"value":"a"}),
        );
    }
    let mut q = json!({"id":"P","target":"B","mapping":{(f["id"].as_str().unwrap()):g["id"]}});
    let p = ok(&mut h, "move.preview", q.clone());
    assert_eq!(p["sourceProject"], "A");
    assert_eq!(p["targetProject"], "B");
    assert_eq!(p["baseline"]["T2"], json!(["B0", "B1"]));
    assert_eq!(p["bindings"], json!(["MB"]));
    assert_eq!(p["unmapped"], json!([z["id"]]));
    assert_eq!(ok(&mut h, "get", json!({"id":"P"}))["project"], "A");
    q["confirm"] = p["preview"].clone();
    h.fail_next("receipt");
    assert_eq!(h.call("move.commit", q.clone())["code"], "WRITE_FAILED");
    let x = ok(&mut h, "move.commit", q);
    for id in ["T2", "P", "D4", "MB"] {
        assert_eq!(ok(&mut h, "get", json!({"id":id}))["project"], "B");
    }
    let r = ok(&mut h, "get", json!({"id":"T2"}));
    assert_eq!(r["unmapped"]["A"][z["id"].as_str().unwrap()], "a");
    assert_eq!(
        ok(&mut h, "value.get", json!({"id":"T2","field":g["id"]}))["value"],
        "a"
    );
    assert!(ok(&mut h, "compare", json!({"id":"T2"}))["baseline"].is_null());
    assert_eq!(ok(&mut h, "get", json!({"id":"MB"}))["end"], "2026-12-06");
    ok(&mut h, "undo", json!({"opId":x["opId"]}));
    assert_eq!(
        ok(&mut h, "compare", json!({"id":"T2","base":"B0"}))["delta"],
        1
    );
    assert_eq!(
        ok(&mut h, "value.get", json!({"id":"T2","field":f["id"]}))["value"],
        "a"
    );
}
#[test]
fn migration_grants_and_boundaries() {
    let mut h = Lab::demo();
    ok(&mut h, "template.save", json!({"id":"tpl","source":"T2"}));
    let mut q = json!({"id":"T2","target":"B-task"});
    let p = ok(&mut h, "move.preview", q.clone());
    q["confirm"] = p["preview"].clone();
    for project in ["A", "B"] {
        h.context.projects = vec![project.into()];
        assert_eq!(
            h.call("move.preview", json!({"id":"T2","target":"B-task"}))["code"],
            "FORBIDDEN"
        );
        assert_eq!(h.call("move.commit", q.clone())["code"], "FORBIDDEN");
        assert_eq!(
            h.call("template.apply", json!({"id":"tpl","target":"B"}))["code"],
            "FORBIDDEN"
        );
    }
    h.context.projects = vec!["A".into(), "B".into()];
    ok(&mut h, "rename", json!({"id":"T2","name":"changed"}));
    assert_eq!(h.call("move.commit", q.clone())["code"], "CONFLICT");
    assert_eq!(
        h.call("tree.move", json!({"id":"T2","parent":"B"}))["code"],
        "CROSS_PROJECT"
    );
    let p = ok(&mut h, "move.preview", json!({"id":"T2","target":"B-task"}));
    assert_eq!(p["bindings"], json!(["MB"]));
    q["confirm"] = p["preview"].clone();
    assert_eq!(
        h.call(
            "move.commit",
            json!({"id":"T2","target":"B","confirm":q["confirm"]})
        )["code"],
        "CONFLICT"
    );
    ok(&mut h, "move.commit", q);
    let m = ok(&mut h, "get", json!({"id":"MB"}));
    assert_eq!(m["bind"], "T2");
    assert_ne!(m["invalid"], true);
    assert_eq!(m["end"], "2026-12-06");
}

#[test]
fn legacy_and_scoped_undo() {
    let mut h = Lab::demo();
    let headers = |h: &Lab| {
        h.fixture_db()
            .query_row(
                "SELECT count(*) FROM snapshots WHERE object_id=''",
                [],
                |r| r.get::<_, i64>(0),
            )
            .unwrap()
    };
    let mut q = json!({"id":"T2","target":"B"});
    q["confirm"] = ok(&mut h, "move.preview", q.clone())["preview"].clone();
    assert_eq!(headers(&h), 0);
    h.fail_next("receipt");
    assert_eq!(h.call("move.commit", q.clone())["code"], "WRITE_FAILED");
    assert_eq!(headers(&h), 0);
    let x = ok(&mut h, "move.commit", q);
    assert_eq!(headers(&h), 2);
    for base in ["B0", "B1"] {
        assert_eq!(
            h.call("compare", json!({"id":"T2","base":base}))["code"],
            "PROJECT_MISMATCH"
        );
        ok(&mut h, "compare", json!({"id":"DONE","base":base}));
    }
    h.context.projects = vec!["B".into()];
    assert_eq!(
        h.call("undo", json!({"opId":x["opId"]}))["code"],
        "FORBIDDEN"
    );
    h.context.projects.push("A".into());
    ok(&mut h, "undo", json!({"opId":x["opId"]}));
    assert_eq!(ok(&mut h, "compare", json!({"id":"T2"}))["base"], "B0");
    ok(&mut h, "redo", json!({"opId":x["opId"]}));
    assert!(ok(&mut h, "compare", json!({"id":"T2"}))["base"].is_null());
}
#[test]
fn document_and_template_inventory() {
    let mut h = Lab::demo();
    // Until F4 supplies document.save, seed the future stored document shape.
    let doc = json!({"version":1,"blocks":[{"type":"mention","target":"T2"},{"type":"checkbox","checked":true},{"type":"link","url":"https://example.org"},{"type":"mention","target":"N"},{"type":"attachment","target":"SHARED"}]});
    h.fixture_db().execute("UPDATE objects SET data=json_set(data,'$.document',json(?),'$.log','old','$.credential','secret') WHERE id='P'",[doc.to_string()]).unwrap();
    let t = ok(&mut h, "template.save", json!({"source":"P"}));
    let preview = ok(
        &mut h,
        "template.apply",
        json!({"id":t["id"],"target":"B","preview":true}),
    );
    assert_eq!(preview["external"], json!(["N", "https://example.org"]));
    assert_eq!(preview["attachments"], json!(["SHARED"]));
    assert!(preview.get("opId").is_none());
    let x = ok(&mut h, "template.apply", json!({"id":t["id"],"target":"B"}));
    let row = ok(&mut h, "get", json!({"id":x["newId"]}));
    assert_eq!(
        row["document"]["blocks"],
        json!([{"type":"mention","target":x["ids"]["T2"]},{"type":"checkbox","checked":false}])
    );
    assert!(row["log"].is_null() && row["credential"].is_null());
}
#[test]
fn external_binding_uses_live_target() {
    let mut h = Lab::demo();
    ok(
        &mut h,
        "node.bind",
        json!({"id":"MB","target":"E","edge":"end"}),
    );
    let t = ok(&mut h, "template.save", json!({"source":"P"}));
    let x = ok(
        &mut h,
        "template.apply",
        json!({"id":t["id"],"target":"B","start":"2027-01-01","includeExternal":true}),
    );
    let m = ok(&mut h, "get", json!({"id":x["ids"]["MB"]}));
    assert_eq!(m["bind"], "E");
    assert_eq!(m["end"], "2026-12-23");
}

#[test]
fn scoped_receipts_and_field_compatibility() {
    let mut h = Lab::demo();
    h.context.projects = vec!["A".into(), "B".into()];
    let q = json!({"id":"my-template","source":"N","key":"once"});
    let t = ok(&mut h, "template.save", q.clone());
    assert_eq!(ok(&mut h, "template.save", q), t);
    let a = ok(
        &mut h,
        "field.define",
        json!({"name":"code","project":"A","type":"text"}),
    );
    let b = ok(
        &mut h,
        "field.define",
        json!({"name":"code","project":"B","type":"text"}),
    );
    let n = ok(
        &mut h,
        "field.define",
        json!({"name":"num","project":"B","type":"number"}),
    );
    ok(
        &mut h,
        "value.set",
        json!({"id":"N","field":a["id"],"value":"V"}),
    );
    let key = a["id"].as_str().unwrap();
    assert_eq!(
        h.call(
            "move.preview",
            json!({"id":"N","target":"B","mapping":{(key):n["id"]}})
        )["code"],
        "INVALID"
    );
    let p = ok(&mut h, "move.preview", json!({"id":"N","target":"B"}));
    assert_eq!(p["mapping"][key], b["id"]);
    h.context.scopes = vec!["read".into()];
    let commit = json!({"id":"N","target":"B","confirm":p["preview"]});
    assert_eq!(h.call("move.commit", commit.clone())["code"], "FORBIDDEN");
    h.context.scopes = vec!["write".into()];
    ok(&mut h, "move.commit", commit);
}

#[test]
fn nested_reference_options_and_rewiring() {
    let mut h = Lab::demo();
    let doc = json!({"version":1,"blocks":[{"type":"mention","target":"T2","children":[
        {"type":"attachment","target":"SHARED","children":[{"type":"mention","target":"D4"}]},
        {"type":"link","url":"https://example.org","children":[{"type":"mention","target":"D2"}]},
        {"type":"mention","target":"D3"}
    ]}]});
    h.fixture_db()
        .execute(
            "UPDATE objects SET data=json_set(data,'$.document',json(?)) WHERE id='P'",
            [doc.to_string()],
        )
        .unwrap();
    let t = ok(&mut h, "template.save", json!({"source":"P"}));
    assert_eq!(t["attachments"], json!(["SHARED"]));
    assert_eq!(t["external"], json!(["https://example.org"]));
    for (files, links) in [(false, false), (true, false), (false, true), (true, true)] {
        let copy = ok(
            &mut h,
            "template.apply",
            json!({"id":t["id"],"target":"B","includeAttachments":files,"includeExternal":links}),
        );
        let row = ok(&mut h, "get", json!({"id":copy["newId"]}));
        let parent = &row["document"]["blocks"][0];
        assert_eq!(parent["target"], copy["ids"]["T2"]);
        let mut expected = vec![];
        if files {
            expected.push(json!({"type":"attachment","target":"SHARED","children":[{"type":"mention","target":copy["ids"]["D4"]}]}));
        }
        if links {
            expected.push(json!({"type":"link","url":"https://example.org","children":[{"type":"mention","target":copy["ids"]["D2"]}]}));
        }
        expected.push(json!({"type":"mention","target":copy["ids"]["D3"]}));
        assert_eq!(parent["children"], json!(expected));
    }
}

#[test]
fn unmapped_round_trips_preserve_explicit_null() {
    let mut h = Lab::demo();
    let f = ok(
        &mut h,
        "field.define",
        json!({"name":"地点","project":"A","type":"text"}),
    );
    let key = f["id"].as_str().unwrap();
    let transfer = |h: &mut Lab, target: &str| {
        let mut q = json!({"id":"T2","target":target});
        q["confirm"] = ok(h, "move.preview", q.clone())["preview"].clone();
        ok(h, "move.commit", q)
    };
    let mut previous = vec![];
    for value in [json!("first"), Value::Null, json!("last")] {
        ok(
            &mut h,
            "value.set",
            json!({"id":"T2","field":key,"value":value}),
        );
        let change = transfer(&mut h, "B");
        let row = ok(&mut h, "get", json!({"id":"T2"}));
        assert_eq!(row["unmapped"]["A"].get(key), Some(&value));
        if !previous.is_empty() {
            assert_eq!(row["unmappedHistory"]["A"][key], json!(previous));
        }
        if value == "last" {
            ok(&mut h, "undo", json!({"opId":change["opId"]}));
            let original = ok(&mut h, "get", json!({"id":"T2"}));
            assert_eq!(original["unmapped"]["A"].get(key), Some(&Value::Null));
            assert_eq!(original["unmappedHistory"]["A"][key], json!(["first"]));
            ok(&mut h, "redo", json!({"opId":change["opId"]}));
            assert_eq!(ok(&mut h, "get", json!({"id":"T2"})), row);
        }
        previous.push(value);
        transfer(&mut h, "A");
    }
}
