mod support;
use serde_json::json;
use support::Lab;

#[test]
fn editing_percent_is_not_explicit_completion() {
    let mut h = Lab::demo();
    let id = json!({"id":"E"});
    h.call("task.edit", json!({"id":"E","progress":100}));
    let row = h.call("get", id.clone());
    assert_eq!(row["progress"], 100);
    assert!(row["actualEnd"].is_null());
    assert!(row["completed"] != true);
    for p in [json!(101), json!(-1), json!("30")] {
        assert_eq!(
            h.call("task.edit", json!({"id":"E","progress":p}))["code"],
            "INVALID"
        );
    }
    h.call(
        "task.edit",
        json!({"id":"E","status":"doing","progress":40}),
    );
    h.call("complete", id.clone());
    h.call("task.edit", json!({"id":"E","actualEnd":"2026-12-19"}));
    assert_eq!(
        h.call("task.edit", json!({"id":"E","progress":9}))["code"],
        "INVALID"
    );
    h.call("reopen", id.clone());
    let row = h.call("get", id);
    assert_eq!(row["actualEnd"], "2026-12-19");
    assert_eq!(row["progress"], 40);
    assert_eq!(row["status"], "doing");
}

#[test]
fn daily_scope_shows_unassigned_and_excludes_archived_ancestors() {
    let mut h = Lab::demo();
    let q = json!({"date":"2026-12-21","details":true});
    let before = h.call("daily", q.clone());
    let id = h.call("task.create", json!({"name":"later","parent":"B"}))["id"].clone();
    h.call("allocate", json!({"id":id,"min":45}));
    let after = h.call("daily", q.clone());
    assert_eq!(after["total"], before["total"]);
    assert!(
        after["balances"]
            .as_array()
            .is_some_and(|v| v.iter().any(|b| b["id"] == id && b["minutes"] == 45))
    );
    h.call("archive", json!({"id":"A"}));
    assert_eq!(h.call("daily", q)["total"], 0);
}

#[test]
fn s3() {
    let mut h = Lab::demo();
    let q = json!({"id":"E","date":"2026-12-22"});
    h.call(
        "block.set",
        json!({"id":"E","date":"2026-12-22","slots":[["09:00","10:00"],["13:00","14:00"]]}),
    );
    h.call("daily.check", q.clone());
    assert_eq!(h.call("daily", q.clone())["min"], 120);
    assert_eq!(h.call("daily", q.clone())["checked"], true);
    h.call("complete", json!({"id":"E"}));
    assert_eq!(h.call("daily", q.clone())["min"], 0);
    assert_eq!(h.call("daily", q.clone())["slots"], json!([]));
    assert_eq!(
        h.call("daily", json!({"id":"E","date":"2026-12-21"}))["min"],
        60
    );
    let day = json!({"date":"2026-12-22","project":"A"});
    for _ in 0..2 {
        h.call("reopen", json!({"id":"E"}));
        assert_eq!(h.call("daily", q.clone())["min"], 120);
        let aggregate = h.call("daily", day.clone());
        assert_eq!(aggregate["scheduled"], 120);
        assert_eq!(aggregate["total"], 120);
    }
    assert!(h.call("get", json!({"id":"E"}))["missed"].is_null());
}
#[test]
fn missed() {
    let mut h = Lab::demo();
    h.call("allocate", json!({"id":"E","min":240}));
    h.call("complete", json!({"id":"E"}));
    assert_eq!(h.call("get", json!({"id":"E"}))["progress"], 100);
    h.context.now = "2026-12-23T08:00:00+08:00".into();
    h.call("reopen", json!({"id":"E"}));
    for (d, n) in [(21, 80), (22, 0), (23, 80)] {
        assert_eq!(
            h.call("daily", json!({"id":"E","date":format!("2026-12-{d}")}))["min"],
            n
        );
    }
    assert_eq!(h.call("get", json!({"id":"E"}))["progress"], 0);
}
#[test]
fn totals() {
    let mut h = Lab::demo();
    let q = json!({"date":"2026-12-22","project":"A"});
    let k = json!({"date":"2026-12-22","id":"E"});
    h.call(
        "block.set",
        json!({"id":"E","date":"2026-12-22","slots":[["09:00","10:00"]]}),
    );
    assert_eq!(h.call("daily", k.clone())["min"], 80);
    let a = h.call("daily", q.clone());
    assert_eq!(a["scheduled"], 60);
    assert_eq!(a["remaining"], a["min"].as_i64().unwrap() - 60);
    h.call("block.remove", k.clone());
    assert_eq!(h.call("daily", k.clone())["min"], 80);
    assert_eq!(h.call("daily", k)["slots"], json!([]));
    h.context.projects = vec!["B".into()];
    assert_eq!(h.call("daily", json!({"date":"2026-12-22"}))["min"], 0);
}

#[test]
fn block_floor() {
    let mut h = Lab::demo();
    let q = json!({"id":"E","date":"2026-12-22","min":30});
    h.call(
        "block.set",
        json!({"id":"E","date":"2026-12-22","slots":[["09:00","11:00"]]}),
    );
    for op in ["lock", "unlock"] {
        h.call(op, q.clone());
        assert_eq!(
            h.call("allocation", json!({"id":"E"}))["locks"]["2026-12-22"],
            120
        );
    }
}
#[test]
fn optional_slots() {
    let mut h = Lab::demo();
    let q = json!({"id":"D2","date":"2026-12-22","checked":false});
    h.call("daily.check", q.clone());
    let a = h.call("daily", json!({"date":"2026-12-22"}));
    assert!(
        a["items"]
            .as_array()
            .unwrap()
            .iter()
            .any(|i| i["id"] == "D2" && i["min"].is_null())
    );
    assert!(
        h.call(
            "block.set",
            json!({"id":"D2","date":"2026-12-22","slots":[["11:00","09:00"]]})
        )["code"]
            .is_string()
    );
}
