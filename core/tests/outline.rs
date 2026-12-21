mod support;
use serde_json::{Value, json};
use support::Lab;

const DAY: &str = "2026-12-21";

fn notes() -> Value {
    json!([
        {"id":"1","kind":"h1","text":"项目","depth":0},
        {"id":"2","kind":"todo","text":"打样","depth":1,"min":45,"actual":15,"done":true,"folded":true},
        {"id":"3","kind":"quote","text":"确认容量","depth":2},
        {"id":"4","kind":"bullet","text":"回访","depth":1}
    ])
}
fn save(h: &mut Lab, project: &str, rows: Value) -> Value {
    h.call(
        "outline.save",
        json!({"date":DAY,"project":project,"rows":rows}),
    )
}
fn rows(h: &mut Lab, project: &str) -> Value {
    let data = h.call("outline.get", json!({"date":DAY,"project":project}));
    assert!(data["groups"].is_array(), "{data}");
    data["groups"][0]["rows"].clone()
}
fn promote(h: &mut Lab, project: &str, target: &str) -> Value {
    h.call(
        "outline.promote",
        json!({"date":DAY,"project":project,"rowId":"2","target":target}),
    )
}

#[test]
fn by_date_and_project_reopens_and_rejects_stale_replacements() {
    let mut h = Lab::demo();
    let args = json!({"date":DAY,"project":"","rows":notes(),"revision":1,"key":"write"});
    let out = h.call("outline.save", args.clone());
    assert_eq!(out["revision"], 2, "{out}");
    h.reopen();
    assert_eq!(h.call("outline.save", args), out);
    assert_eq!(
        h.call(
            "outline.save",
            json!({"date":DAY,"project":"","rows":[],"revision":1})
        )["code"],
        "CONFLICT"
    );
    assert_eq!(
        h.call("outline.get", json!({"date":"2026-12-20","count":2})),
        json!({"groups":[{"project":"","date":DAY,"rows":notes()}],"revision":2})
    );
    assert_eq!(
        h.call("outline.get", json!({"date":"2026-12-20"}))["groups"],
        json!([])
    );
    assert_eq!(rows(&mut h, "A"), Value::Null);
    let clear = save(&mut h, "", json!([]));
    assert_eq!(rows(&mut h, ""), Value::Null);
    assert_eq!(h.call("undo", json!({"opId":clear["opId"]}))["revision"], 4);
    assert_eq!(rows(&mut h, ""), notes());
    assert_eq!(h.call("undo", json!({"opId":out["opId"]}))["revision"], 5);
    assert_eq!(rows(&mut h, ""), Value::Null);
}

#[test]
fn restricted_context_never_exposes_private_or_other_projects() {
    let mut h = Lab::demo();
    let private = save(&mut h, "", notes());
    save(&mut h, "B", notes());
    let local = save(&mut h, "A", notes());
    h.context.origin = "mcp".into();
    h.context.projects = vec!["A".into()];
    assert_eq!(
        h.call("outline.get", json!({"date":DAY}))["groups"],
        json!([{"date":DAY,"project":"A","rows":notes()}])
    );
    for p in ["", "B"] {
        assert_eq!(
            h.call("outline.get", json!({"date":DAY,"project":p})),
            json!({"code":"FORBIDDEN"})
        );
        assert_eq!(save(&mut h, p, json!([]))["code"], "FORBIDDEN");
        assert_eq!(promote(&mut h, p, "A")["code"], "FORBIDDEN");
    }
    assert_eq!(promote(&mut h, "A", "B")["code"], "FORBIDDEN");
    assert_eq!(
        save(
            &mut h,
            "A",
            json!([{"id":"x","kind":"todo","task":"B-task","text":"","depth":0}])
        )["code"],
        "FORBIDDEN"
    );
    assert_eq!(
        h.call("undo", json!({"opId":private["opId"]}))["code"],
        "FORBIDDEN"
    );
    h.context.projects = vec!["*".into()];
    h.context.scopes = vec!["read".into(), "write".into()];
    for op in ["outline.get", "history"] {
        assert_eq!(h.call(op, json!({"date":DAY}))["code"], "FORBIDDEN");
    }
    assert_eq!(
        h.call("undo", json!({"opId":local["opId"]}))["code"],
        "FORBIDDEN"
    );
    assert_eq!(save(&mut h, "", json!([]))["code"], "FORBIDDEN");
}

#[test]
fn promotion_moves_only_the_subtree_and_undo_restores_both_groups() {
    let mut h = Lab::demo();
    save(&mut h, "", notes());
    let prior = json!([{"id":"task:E","kind":"todo","text":"","task":"E","depth":0}]);
    save(&mut h, "A", prior.clone());
    h.fail_next("receipt");
    assert_eq!(promote(&mut h, "", "A")["code"], "WRITE_FAILED");
    assert_eq!(rows(&mut h, ""), notes());
    assert_eq!(rows(&mut h, "A"), prior);
    let created = promote(&mut h, "", "A");
    let id = &created["id"];
    assert!(id.is_string(), "{created}");
    let node = h.call("get", json!({"id":id}));
    assert_eq!(node["name"], "打样");
    assert_eq!(node["project"], "A");
    assert_eq!(node["start"], DAY);
    assert_eq!(node["end"], DAY);
    assert_eq!(node["reserved"][DAY], 45);
    assert_eq!(node["actual"][0]["minutes"], 15);
    assert_eq!(node["checks"][DAY], true);
    assert_ne!(node["completed"], true);
    assert_eq!(rows(&mut h, ""), json!([notes()[0], notes()[3]]));
    let moved = rows(&mut h, "A");
    assert_eq!(
        moved,
        json!([prior[0],{"id":"2","kind":"todo","text":"","depth":0,"task":id,"folded":true},{"id":"3","kind":"quote","text":"确认容量","depth":1}])
    );
    h.reopen();
    let undo = h.call("undo", json!({"opId":created["opId"]}));
    assert_eq!(h.call("get", json!({"id":id}))["code"], "NOT_FOUND");
    assert_eq!(rows(&mut h, ""), notes());
    assert_eq!(rows(&mut h, "A"), prior);
    h.call("redo", json!({"opId":undo["opId"]}));
    assert_eq!(rows(&mut h, "A"), moved);
    assert_eq!(h.call("get", json!({"id":id})), node);
}

#[test]
fn undo_must_not_overwrite_a_later_edit() {
    let mut h = Lab::demo();
    let original = save(&mut h, "A", notes());
    save(&mut h, "A", json!([notes()[0]]));
    assert_eq!(
        h.call("undo", json!({"opId":original["opId"]}))["code"],
        "CONFLICT"
    );
    assert_eq!(rows(&mut h, "A"), json!([notes()[0]]));
}

#[test]
fn malformed_rows_and_invalid_ranges_are_rejected() {
    let mut h = Lab::demo();
    for bad in [
        json!([notes()[0], notes()[0]]),
        json!([notes()[1]]),
        json!([{"id":"x","kind":"todo","depth":0,"text":"override","task":"E"}]),
        json!([{"id":"x","kind":"todo","depth":0,"text":"","task":"E","min":30}]),
        json!([{"id":"x","kind":"todo","depth":0,"text":"","task":"E"},{"id":"y","kind":"todo","depth":0,"text":"","task":"E"}]),
        json!([{"id":"x","kind":"todo","depth":0,"text":"","actual":-1}]),
        json!([{"id":"x","kind":"unknown","depth":0,"text":""}]),
    ] {
        assert_eq!(save(&mut h, "A", bad.clone())["code"], "INVALID", "{bad}");
    }
    for n in [json!(null), json!(0), json!(43)] {
        assert_eq!(
            h.call("outline.get", json!({"date":DAY,"count":n}))["code"],
            "INVALID"
        );
    }
    assert_eq!(
        h.call("outline.get", json!({"date":"2026-02-29"}))["code"],
        "INVALID"
    );
    assert_eq!(
        h.call("outline.get", json!({"date":DAY,"count":42}))["revision"],
        1
    );
}

#[test]
fn same_group_promotion_keeps_grandchildren_and_siblings_in_their_branches() {
    let mut h = Lab::demo();
    save(&mut h, "A", notes());
    let created = promote(&mut h, "A", "A");
    assert!(created["id"].is_string(), "{created}");
    let group = rows(&mut h, "A");
    assert_eq!(group[0], notes()[0]);
    assert_eq!(group[1], notes()[3]);
    assert_eq!(group[2]["task"], created["id"]);
    assert_eq!(group[3]["depth"], 1);
}

fn linked() -> Value {
    json!([
        {"id":"task:T2","kind":"todo","task":"T2","depth":0,"text":""},
        {"id":"n","kind":"note","text":"保留","depth":1},
        {"id":"m","kind":"note","text":"子记录","depth":2}
    ])
}
fn detached() -> Value {
    json!([
        {"id":"n","kind":"note","text":"保留","depth":0},
        {"id":"m","kind":"note","text":"子记录","depth":1}
    ])
}

#[test]
fn moved_task_id_stays_hidden_on_read_replay_and_undo() {
    let mut h = Lab::demo();
    h.context.origin = "mcp".into();
    let args = json!({"date":DAY,"project":"A","key":"save","rows":linked()});
    let saved = h.call("outline.save", args.clone());
    assert!(saved["opId"].is_string(), "{saved}");
    let preview = h.call("move.preview", json!({"id":"T2","target":"B-task"}));
    let moved = h.call(
        "move.commit",
        json!({"id":"T2","target":"B-task","confirm":preview["preview"]}),
    );
    assert!(moved["opId"].is_string(), "{moved}");
    h.context.projects = vec!["A".into()];
    assert_eq!(rows(&mut h, "A"), detached());
    assert_eq!(
        h.call("undo", json!({"opId":saved["opId"]}))["code"],
        "FORBIDDEN"
    );
    assert_eq!(h.call("outline.save", args)["code"], "FORBIDDEN");
    let updated = save(&mut h, "A", notes());
    assert_eq!(updated["affected"], json!(["A"]));
}

fn purge(h: &mut Lab, key: &str) {
    let trash = h.call("trash", json!({"id":key}));
    assert!(trash["opId"].is_string(), "{trash}");
    let token = h.call("purge", json!({"id":key}))["token"].clone();
    let purged = h.call("purge", json!({"id":key,"confirm":token}));
    assert!(purged["opId"].is_string(), "{purged}");
}

#[test]
fn purge_detaches_only_the_marker_and_erases_a_retired_project_group() {
    let mut h = Lab::demo();
    save(&mut h, "A", linked());
    save(&mut h, "", notes());
    purge(&mut h, "T2");
    assert_eq!(rows(&mut h, "A"), detached());
    let stored: String = h
        .fixture_db()
        .query_row("SELECT data FROM outlines WHERE project='A'", [], |r| {
            r.get(0)
        })
        .unwrap();
    assert_eq!(serde_json::from_str::<Value>(&stored).unwrap(), detached());
    purge(&mut h, "A");
    assert_eq!(
        h.fixture_db()
            .query_row("SELECT count(*) FROM outlines WHERE project='A'", [], |r| r
                .get::<_, i64>(0))
            .unwrap(),
        0
    );
    assert_eq!(rows(&mut h, ""), notes());
}

#[test]
fn compensating_a_clear_cannot_restore_a_deleted_owner() {
    let mut h = Lab::demo();
    let created = h.call("project.create", json!({"name":"临时"}));
    let project = created["id"].as_str().unwrap();
    save(&mut h, project, notes());
    assert_eq!(
        h.call("undo", json!({"opId":created["opId"]}))["code"],
        "CONFLICT"
    );
    let clear = save(&mut h, project, json!([]));
    assert!(h.call("undo", json!({"opId":created["opId"]}))["opId"].is_string());
    assert_eq!(
        h.call("undo", json!({"opId":clear["opId"]}))["code"],
        "CONFLICT"
    );
}

#[test]
fn editing_after_task_relocation_undoes_to_the_visible_forest() {
    for moved in [false, true] {
        for convert in [false, true] {
            let mut h = Lab::demo();
            save(&mut h, "A", linked());
            let action = if moved {
                let preview = h.call("move.preview", json!({"id":"T2","target":"B-task"}));
                h.call(
                    "move.commit",
                    json!({"id":"T2","target":"B-task","confirm":preview["preview"]}),
                )
            } else {
                h.call("trash", json!({"id":"T2"}))
            };
            assert!(action["opId"].is_string(), "{action}");
            assert_eq!(rows(&mut h, "A"), detached());
            let edit = if convert {
                h.call(
                    "outline.promote",
                    json!({"date":DAY,"project":"A","rowId":"n","target":"A"}),
                )
            } else {
                save(&mut h, "A", json!([]))
            };
            assert!(edit["opId"].is_string(), "{edit}");
            let edited = rows(&mut h, "A");
            let undo = h.call("undo", json!({"opId":edit["opId"]}));
            assert!(
                undo["opId"].is_string(),
                "moved={moved}, convert={convert}: {undo}"
            );
            assert_eq!(rows(&mut h, "A"), detached());
            let redo = h.call("redo", json!({"opId":undo["opId"]}));
            assert!(redo["opId"].is_string(), "{redo}");
            assert_eq!(rows(&mut h, "A"), edited);
        }
    }
}

#[test]
fn a_later_deletion_cannot_make_an_old_marker_restorable() {
    let mut h = Lab::demo();
    save(&mut h, "A", linked());
    let clear = save(&mut h, "A", json!([]));
    h.call("trash", json!({"id":"T2"}));
    assert_eq!(
        h.call("undo", json!({"opId":clear["opId"]}))["code"],
        "CONFLICT"
    );
}

#[test]
fn a_cached_outline_write_still_requires_calendar() {
    let mut h = Lab::demo();
    h.context.origin = "mcp".into();
    let args = json!({"date":DAY,"project":"A","key":"same-client","rows":notes()});
    let saved = h.call("outline.save", args.clone());
    let reverse = json!({"opId":saved["opId"],"key":"reverse"});
    let undo = h.call("undo", reverse.clone());
    assert!(undo["opId"].is_string(), "{undo}");
    h.context.scopes = vec!["read".into(), "write".into(), "history".into()];
    for (op, arg) in [
        ("outline.save", args),
        ("undo", reverse),
        ("redo", json!({"opId":undo["opId"]})),
    ] {
        assert_eq!(h.call(op, arg)["code"], "FORBIDDEN", "{op}");
    }
}
