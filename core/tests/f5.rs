mod support;
use serde_json::{Value, json};
use std::fs;
use support::Lab;

fn ok(h: &mut Lab, op: &str, a: Value) -> Value {
    let r = h.call(op, a);
    assert!(r.get("code").is_none(), "{op} {r}");
    r
}

fn purge(h: &mut Lab, id: &str) {
    ok(h, "trash", json!({"id":id}));
    let p = h.call("purge", json!({"id":id}));
    assert_eq!(p["code"], "CONFIRM_REQUIRED", "{p}");
    ok(h, "purge", json!({"id":id,"confirm":p["token"]}));
}

#[test]
fn f5() {
    let mut h = Lab::demo();
    let p = h.file("样机 01.png");
    let a = ok(
        &mut h,
        "attachment.add",
        json!({"id":"E","mode":"link","path":p}),
    );
    assert!(a["ref"].is_string());
    ok(
        &mut h,
        "attachment.remove",
        json!({"id":"E","ref":a["ref"]}),
    );
    assert!(p.is_file());
    ok(
        &mut h,
        "attachment.remove",
        json!({"id":"K","ref":"SHARED"}),
    );
    assert_eq!(h.call("attachment.list", json!({"id":"E"}))["available"], 1);
    purge(&mut h, "E");
    assert!(p.is_file());
}

#[test]
fn relink_missing_undo_and_private_paths() {
    let mut h = Lab::demo();
    let p = h.file("original");
    let q = h.file("moved");
    let a = ok(
        &mut h,
        "attachment.add",
        json!({"id":"E","mode":"link","path":p}),
    );
    fs::remove_file(&p).unwrap();
    h.reopen();
    assert_eq!(h.call("attachment.list", json!({"id":"E"}))["missing"], 1);
    let r = ok(
        &mut h,
        "attachment.relink",
        json!({"id":"E","ref":a["ref"],"path":q}),
    );
    assert_eq!(r["ref"], a["ref"]);
    assert_eq!(h.call("attachment.list", json!({"id":"E"}))["available"], 2);
    ok(&mut h, "undo", json!({"opId":r["opId"]}));
    assert_eq!(h.call("attachment.list", json!({"id":"E"}))["missing"], 1);
    ok(&mut h, "redo", json!({"opId":r["opId"]}));
    h.context.origin = "mcp".into();
    for data in [
        a.clone(),
        r,
        h.call("get", json!({"id":a["ref"]})),
        h.call("get", json!({"id":"SHARED"})),
        h.call("history", json!({})),
        h.call("attachment.list", json!({"id":"E"})),
    ] {
        assert!(!data.to_string().contains("\"path\""), "{data}");
    }
    h.context.origin = "ui".into();
    purge(&mut h, "E");
    assert!(q.is_file());
}

#[test]
fn managed_copy_verified_rollback_replay_and_purge() {
    let mut h = Lab::demo();
    let p = h.file("sample");
    let dir = p.parent().unwrap();
    let args = json!({"id":"P","mode":"managed","path":p,"key":"same"});
    let n = fs::read_dir(dir).unwrap().count();
    h.fail_next("receipt");
    assert_eq!(
        h.call("attachment.add", args.clone())["code"],
        "WRITE_FAILED"
    );
    assert_eq!(fs::read_dir(dir).unwrap().count(), n);
    let a = ok(&mut h, "attachment.add", args.clone());
    let f = dir.join(a["ref"].as_str().unwrap());
    assert_eq!(fs::read(&f).unwrap(), fs::read(&p).unwrap());
    fs::write(&p, b"changed").unwrap();
    assert_eq!(a, h.call("attachment.add", args));
    assert_eq!(fs::read(&f).unwrap(), b"synthetic attachment");
    let r = ok(
        &mut h,
        "attachment.remove",
        json!({"id":"P","ref":a["ref"]}),
    );
    h.reopen();
    ok(&mut h, "undo", json!({"opId":r["opId"]}));
    assert_eq!(h.call("attachment.list", json!({"id":"P"}))["available"], 1);
    purge(&mut h, "P");
    assert!(!f.exists());
    assert_eq!(fs::read(&p).unwrap(), b"changed");
}

#[test]
fn path_authority_and_qualification() {
    let mut h = Lab::demo();
    let p = h.file("secret");
    let f = ok(
        &mut h,
        "field.define",
        json!({"name":"资料","type":"attachment","project":"A"}),
    );
    h.context.projects = vec!["A".into()];
    h.context.origin = "mcp".into();
    for op in ["attachment.add", "attachment.relink"] {
        assert_eq!(
            h.call(
                op,
                json!({"id":"E","path":p,"mode":"link","origin":"ui","ref":"SHARED"})
            )["code"],
            "FORBIDDEN"
        );
    }
    assert_eq!(
        h.call("attachment.list", json!({"id":"B-task"}))["code"],
        "FORBIDDEN"
    );
    for id in ["B-file", "nonexistent", "E"] {
        assert_eq!(
            h.call("value.set", json!({"id":"P","field":f["id"],"value":id}))["code"],
            "FORBIDDEN"
        );
        assert_eq!(h.call("document.save",json!({"id":"P","blocks":[{"type":"list","children":[{"type":"attachment","target":id}]}]}))["code"],"FORBIDDEN");
    }
    h.context.origin = "ui".into();
    assert!(
        h.call(
            "attachment.add",
            json!({"id":"E","mode":"link","path":p.parent().unwrap().join("SHARED")})
        )["code"]
            .is_string()
    );
    assert!(
        h.call(
            "attachment.relink",
            json!({"id":"E","ref":"SHARED","path":p})
        )["code"]
            .is_string()
    );
}

#[test]
fn nested_fields_and_template_own_independent_references() {
    let mut h = Lab::demo();
    let f = ok(
        &mut h,
        "field.define",
        json!({"name":"图纸","type":"attachment"}),
    );
    let path = h.file("SHARED");
    ok(
        &mut h,
        "value.set",
        json!({"id":"P","field":f["id"],"value":"SHARED"}),
    );
    ok(
        &mut h,
        "document.save",
        json!({"id":"DONE","blocks":[{"type":"paragraph","children":[{"type":"attachment","target":"SHARED"}]}]}),
    );
    purge(&mut h, "R");
    purge(&mut h, "E");
    assert!(path.exists());
    assert_eq!(h.call("attachment.list", json!({"id":"P"}))["available"], 1);
    assert_eq!(
        h.call("attachment.list", json!({"id":"DONE"}))["available"],
        1
    );
    let tpl = ok(&mut h, "template.save", json!({"source":"P"}));
    purge(&mut h, "P");
    assert!(path.exists());
    let copy = ok(
        &mut h,
        "template.apply",
        json!({"id":tpl["id"],"target":"B","includeAttachments":true}),
    );
    assert_eq!(
        h.call("attachment.list", json!({"id":copy["newId"]}))["available"],
        1
    );
}

#[test]
fn replacement_before_preview_is_not_owned() {
    let mut h = Lab::demo();
    let p = h.file("external");
    let a = ok(
        &mut h,
        "attachment.add",
        json!({"id":"P","mode":"managed","path":p}),
    );
    let f = p.parent().unwrap().join(a["ref"].as_str().unwrap());
    fs::rename(&f, f.with_extension("old")).unwrap();
    fs::write(&f, b"user file").unwrap();
    ok(&mut h, "trash", json!({"id":"P"}));
    assert_eq!(
        h.call("purge", json!({"id":"P"}))["code"],
        "ASSET_UNVERIFIED"
    );
    assert_eq!(fs::read(&f).unwrap(), b"user file");
}

#[test]
fn clear_undo_payloads_and_index() {
    let mut h = Lab::demo();
    let p = h.file("reference");
    let root = p.parent().unwrap().parent().unwrap();
    let a = ok(
        &mut h,
        "attachment.add",
        json!({"id":"P","mode":"managed","path":p}),
    );
    let f = p.parent().unwrap().join(a["ref"].as_str().unwrap());
    ok(
        &mut h,
        "attachment.add",
        json!({"id":"P","mode":"link","path":p}),
    );
    let index =
        || axis_core::attachments::managed_index(&axis_core::Store::open(root).unwrap()).unwrap();
    assert_eq!(index().len(), 3);
    ok(
        &mut h,
        "attachment.remove",
        json!({"id":"P","ref":a["ref"]}),
    );
    assert!(f.is_file());
    let token = h.call("history.clear", json!({}))["token"].clone();
    h.fail_next("receipt");
    assert_eq!(
        h.call("history.clear", json!({"confirm":token}))["code"],
        "WRITE_FAILED"
    );
    assert!(f.is_file());
    ok(&mut h, "history.clear", json!({"confirm":token}));
    assert!(!f.exists());
    assert_eq!(index().len(), 2);
    assert_eq!(h.call("attachment.list", json!({"id":"P"}))["available"], 1);
    assert!(p.is_file());
}

#[test]
fn shared_relink_requires_every_affected_project() {
    let mut h = Lab::demo();
    let p = h.file("one");
    let q = h.file("two");
    let a = ok(
        &mut h,
        "attachment.add",
        json!({"id":"P","mode":"link","path":p}),
    );
    let tpl = ok(&mut h, "template.save", json!({"source":"P"}));
    let copy = ok(
        &mut h,
        "template.apply",
        json!({"id":tpl["id"],"target":"B","includeAttachments":true}),
    );
    h.context.projects = vec!["A".into()];
    assert_eq!(
        h.call(
            "attachment.relink",
            json!({"id":"P","ref":a["ref"],"path":q})
        )["code"],
        "FORBIDDEN"
    );
    h.context.projects = vec!["B".into()];
    assert_eq!(
        h.call("attachment.list", json!({"id":copy["newId"]}))["items"][0]["name"],
        "one"
    );
    h.context.projects = vec!["A".into(), "B".into()];
    let u = ok(
        &mut h,
        "attachment.relink",
        json!({"id":"P","ref":a["ref"],"path":q}),
    );
    h.context.projects = vec!["A".into()];
    assert_eq!(
        h.call("undo", json!({"opId":u["opId"]}))["code"],
        "FORBIDDEN"
    );
}

#[test]
fn conversion_undo_keeps_the_original_attachment() {
    let mut h = Lab::demo();
    let f = ok(
        &mut h,
        "field.define",
        json!({"name":"图纸","type":"attachment"}),
    );
    ok(
        &mut h,
        "value.set",
        json!({"id":"P","field":f["id"],"value":"SHARED"}),
    );
    let q = json!({"field":f["id"],"type":"text"});
    let p = h.call("field.convert", q);
    let c = ok(
        &mut h,
        "field.convert",
        json!({"field":f["id"],"type":"text","confirm":p["preview"]}),
    );
    purge(&mut h, "R");
    purge(&mut h, "E");
    ok(&mut h, "undo", json!({"opId":c["opId"]}));
    assert_eq!(h.call("attachment.list", json!({"id":"P"}))["available"], 1);
}
