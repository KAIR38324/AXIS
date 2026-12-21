mod support;
use serde_json::{Value, json};
use support::Lab;

fn ok(h: &mut Lab, op: &str, args: Value) -> Value {
    let result = h.call(op, args);
    assert!(result["code"].is_null(), "{op}: {result}");
    result
}

fn dated(parent: &str) -> Value {
    json!({"name":"出样","parent":parent,"start":"2026-12-08","end":"2026-12-10"})
}

#[test]
fn create_and_reschedule_preserve_first_dates_and_named_snapshots() {
    let mut h = Lab::demo();
    let first = ok(&mut h, "task.create", dated("B"));
    let id = &first["id"];
    let q = json!({"id":id});
    let initial = ok(&mut h, "compare", q.clone());
    assert_eq!(initial["delta"], 0);
    assert_eq!(initial["baseline"]["start"], "2026-12-08");
    assert_eq!(initial["baseline"]["end"], "2026-12-10");
    assert_eq!(initial["baseline"]["origin"], "ui");
    assert_eq!(initial["baseline"]["automatic"], true);
    ok(&mut h, "shift", json!({"ids":[id],"days":3}));
    let shot = ok(&mut h, "snapshot", json!({"project":"B","name":"试制复盘"}));
    let second = ok(&mut h, "task.create", dated("B"));
    let later = ok(&mut h, "compare", json!({"id":second["id"]}));
    assert_eq!(later["base"], initial["base"]);
    assert_eq!(later["delta"], 0);
    assert!(
        ok(
            &mut h,
            "compare",
            json!({"id":second["id"],"base":shot["base"]})
        )["baseline"]
            .is_null()
    );
    ok(&mut h, "unschedule", q.clone());
    ok(
        &mut h,
        "resize",
        json!({"id":id,"start":"2026-12-18","end":"2026-12-20"}),
    );
    h.reopen();
    let after = ok(&mut h, "compare", q);
    assert_eq!(after["baseline"], initial["baseline"]);
    assert_eq!(after["delta"], 10);
    assert_eq!(
        ok(&mut h, "compare", json!({"id":id,"base":shot["base"]}))["delta"],
        7
    );
    assert_eq!(
        h.call("freeze", json!({"project":"B"}))["code"],
        "ALREADY_FROZEN"
    );
}

#[test]
fn preview_failed_commit_and_retries_cannot_leave_a_partial_baseline() {
    let mut h = Lab::demo();
    let id = ok(&mut h, "task.create", json!({"parent":"B","name":"待排期"}))["id"].clone();
    let q = json!({"id":id});
    let mut resize = json!({"id":id,"start":"2026-12-12","end":"2026-12-14","action":"resize"});
    ok(&mut h, "preview", resize.clone());
    resize.as_object_mut().unwrap().remove("action");
    resize["key"] = json!("first-date");
    h.fail_next("receipt");
    assert_eq!(h.call("resize", resize.clone())["code"], "WRITE_FAILED");
    assert!(ok(&mut h, "compare", q.clone())["base"].is_null());
    let first = ok(&mut h, "resize", resize.clone());
    h.reopen();
    assert_eq!(ok(&mut h, "resize", resize), first);
    let saved = ok(&mut h, "compare", q.clone());
    assert_eq!(saved["delta"], 0);
    ok(&mut h, "undo", json!({"opId":first["opId"]}));
    let undone = ok(&mut h, "compare", q.clone());
    assert_eq!(undone["baseline"], saved["baseline"]);
    assert!(undone["current"]["end"].is_null());
    ok(&mut h, "redo", json!({"opId":first["opId"]}));
    assert_eq!(ok(&mut h, "compare", q), saved);
}

#[test]
fn batch_create_undo_redo_and_legacy_ownership() {
    let mut h = Lab::demo();
    let mut op = dated("A");
    op["op"] = json!("task.create");
    let mut second = op.clone();
    second["parent"] = json!("B");
    let batch = json!({"ops":[op,second]});
    h.fail_next("receipt");
    assert_eq!(h.call("batch", batch.clone())["code"], "WRITE_FAILED");
    assert!(ok(&mut h, "compare", json!({"id":"B-task"}))["base"].is_null());
    let made = ok(&mut h, "batch", batch);
    let qa = json!({"id":made["results"][0]["id"]});
    let qb = json!({"id":made["results"][1]["id"]});
    let a = ok(&mut h, "compare", qa.clone());
    let b = ok(&mut h, "compare", qb.clone());
    assert_eq!(a["base"], "B0");
    assert_eq!(a["delta"], 0);
    assert_ne!(b["base"], a["base"]);
    assert_eq!(b["delta"], 0);
    assert!(ok(&mut h, "compare", json!({"id":"B-task"}))["baseline"].is_null());
    ok(&mut h, "undo", json!({"opId":made["opId"]}));
    assert_eq!(h.call("get", qa.clone())["code"], "NOT_FOUND");
    assert_eq!(h.call("get", qb.clone())["code"], "NOT_FOUND");
    ok(&mut h, "redo", json!({"opId":made["opId"]}));
    assert_eq!(ok(&mut h, "compare", qa), a);
    assert_eq!(ok(&mut h, "compare", qb), b);
    assert_eq!(ok(&mut h, "compare", json!({"id":"T2"}))["delta"], 1);
}

#[test]
fn first_milestone_and_explicit_parent_dates_keep_their_initial_range() {
    let mut h = Lab::demo();
    let m = ok(
        &mut h,
        "node.create",
        json!({"parent":"B","name":"评审","date":"2026-12-14"}),
    );
    let mid = &m["id"];
    ok(&mut h, "node.move", json!({"id":mid,"date":"2026-12-16"}));
    assert_eq!(ok(&mut h, "compare", json!({"id":mid}))["delta"], 2);
    let p = ok(&mut h, "task.create", json!({"parent":"B","name":"父任务"}));
    let pid = &p["id"];
    ok(&mut h, "task.create", json!({"parent":pid,"name":"子任务"}));
    for end in ["2026-12-10", "2026-12-13"] {
        ok(
            &mut h,
            "override.parent",
            json!({"id":pid,"range":["2026-12-06",end]}),
        );
    }
    assert_eq!(ok(&mut h, "compare", json!({"id":pid}))["delta"], 3);
}

#[test]
fn first_scheduled_child_sets_the_original_parent_span_once() {
    let mut h = Lab::demo();
    let parent = ok(&mut h, "task.create", json!({"parent":"A","name":"组装"}));
    let pid = parent["id"].as_str().unwrap();
    let child = ok(&mut h, "task.create", json!({"parent":pid,"name":"对齐"}));
    let cid = child["id"].as_str().unwrap();
    ok(&mut h, "task.create", dated(cid));
    for id in [pid, cid] {
        let baseline = ok(&mut h, "compare", json!({"id":id}));
        assert_eq!(baseline["baseline"]["end"], "2026-12-10");
        assert_eq!(baseline["delta"], 0);
    }
    ok(
        &mut h,
        "task.create",
        json!({"parent":pid,"name":"复测","start":"2026-12-11","end":"2026-12-12"}),
    );
    assert_eq!(ok(&mut h, "compare", json!({"id":pid}))["delta"], 2);
    ok(&mut h, "task.create", dated("P"));
    assert!(ok(&mut h, "compare", json!({"id":"P"}))["baseline"].is_null());
}

#[test]
fn moving_a_dated_child_or_subtree_creates_only_the_new_parents_first_plan() {
    for nested in [false, true] {
        let mut h = Lab::demo();
        let parent = ok(
            &mut h,
            "task.create",
            json!({"parent":"B","name":"新父任务"}),
        )["id"]
            .clone();
        let group = if nested {
            ok(&mut h, "task.create", json!({"parent":"B","name":"任务组"}))["id"].clone()
        } else {
            json!("B")
        };
        let child = ok(&mut h, "task.create", dated(group.as_str().unwrap()))["id"].clone();
        let target = if nested { &group } else { &child };
        ok(&mut h, "tree.move", json!({"id":target,"parent":parent}));
        let summary = ok(&mut h, "compare", json!({"id":parent}));
        assert_eq!(summary["baseline"]["end"], "2026-12-10", "{summary}");
        ok(&mut h, "shift", json!({"ids":[child],"days":2}));
        assert_eq!(ok(&mut h, "compare", json!({"id":parent}))["delta"], 2);
    }
}

#[test]
fn moving_an_undated_child_does_not_create_an_empty_original() {
    let mut h = Lab::demo();
    let parent = ok(
        &mut h,
        "task.create",
        json!({"parent":"B","name":"新父任务"}),
    )["id"]
        .clone();
    let child = ok(&mut h, "task.create", json!({"parent":"B","name":"无日期"}))["id"].clone();
    ok(&mut h, "tree.move", json!({"id":child,"parent":parent}));
    assert!(ok(&mut h, "compare", json!({"id":parent}))["base"].is_null());
}

#[test]
fn manual_snapshot_still_protects_a_task_and_legacy_edits_do_not_backfill() {
    let mut h = Lab::demo();
    ok(&mut h, "rename", json!({"id":"B-task","name":"旧任务"}));
    ok(&mut h, "shift", json!({"ids":["B-task"],"days":1}));
    assert!(ok(&mut h, "compare", json!({"id":"B-task"}))["base"].is_null());
    let made = ok(&mut h, "task.create", dated("B"));
    let shot = ok(&mut h, "snapshot", json!({"project":"B","name":"封存"}));
    assert_eq!(
        h.call("undo", json!({"opId":made["opId"]}))["code"],
        "CONFLICT"
    );
    assert_eq!(
        ok(
            &mut h,
            "compare",
            json!({"id":made["id"],"base":shot["base"]})
        )["delta"],
        0
    );
    assert_eq!(
        ok(&mut h, "supplement", json!({"id":"B-task"}))["added"],
        true
    );
}
