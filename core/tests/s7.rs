mod support;
use serde_json::json;
use support::Lab;
#[test]
fn s7() {
    let mut h = Lab::demo();
    h.call(
        "timer.start",
        json!({"id":"E","at":"2026-12-21T23:50:00+08:00"}),
    );
    let t = h.call("timer.stop", json!({"at":"2026-12-22T00:10:00+08:00"}));
    assert_eq!(t["minutes"], json!([10, 10]));
    let row = h.call("get", json!({"id":"E"}));
    let parts = &row["actual"];
    assert_eq!(parts[0]["start"], "2026-12-21T23:50:00+08:00");
    assert_eq!(parts[0]["end"], "2026-12-22T00:00:00+08:00");
    assert_eq!(parts[1]["start"], parts[0]["end"]);
    assert_eq!(parts[1]["end"], "2026-12-22T00:10:00+08:00");
}

#[test]
fn correction_keeps_plan_and_day() {
    let mut h = Lab::demo();
    let a = h.call(
        "actual.add",
        json!({"id":"E","date":"2026-12-21","minutes":55}),
    );
    assert!(a["entryId"].is_string());
    let edit = h.call(
        "actual.correct",
        json!({"id":"E","entryId":a["entryId"],"minutes":12}),
    );
    assert_eq!(edit["minutes"], 12);
    h.call("shift", json!({"ids":["E"],"days":3}));
    let e = h.call("get", json!({"id":"E"}));
    assert_eq!(e["actual"][0]["date"], "2026-12-21");
    assert_eq!(e["actual"][0]["minutes"], 12);
    assert_eq!(e["minutes"], 240);
    assert_eq!(e["progress"], 0);
    assert_eq!(
        h.call(
            "actual.add",
            json!({"id":"E","date":"2026-12-32","minutes":2})
        )["code"],
        "INVALID"
    );
}
#[test]
fn restart_requires_explicit_end() {
    let mut h = Lab::demo();
    h.call("timer.start", json!({"id":"E"}));
    assert_eq!(h.call("timer.resumeCheck", json!({}))["state"], "running");
    h.reopen();
    let pending = h.call("timer.resumeCheck", json!({}));
    assert_eq!(pending["state"], "pending");
    assert_eq!(pending["start"], h.context.now);
    assert_eq!(h.call("timer.stop", json!({}))["code"], "CONFIRM_REQUIRED");
    assert_eq!(
        h.call("timer.start", json!({"id":"K"}))["code"],
        "CONFIRM_REQUIRED"
    );
    let t = h.call(
        "timer.stop",
        json!({"at":"2026-12-21T08:17:00+08:00","confirm":true}),
    );
    assert_eq!(t["minutes"], json!([17]));
    h.reopen();
    assert_eq!(h.call("timer.resumeCheck", json!({}))["state"], "idle");
}
#[test]
fn switch_is_atomic_and_scoped() {
    let mut h = Lab::demo();
    h.call("timer.start", json!({"id":"B-task"}));
    h.context.projects = vec!["A".into()];
    for op in ["timer.resumeCheck", "timer.stop", "timer.start"] {
        assert_eq!(h.call(op, json!({"id":"E"}))["code"], "FORBIDDEN");
    }
    h.context.projects = vec!["*".into()];
    h.context.actor = "other".into();
    h.context.scopes = vec!["read".into()];
    assert_eq!(h.call("timer.stop", json!({}))["code"], "FORBIDDEN");
    h.context.actor = "local".into();
    h.context.scopes = vec!["*".into()];
    h.context.now = "2026-12-21T08:21:00+08:00".into();
    h.fail_next("receipt");
    let args = json!({"id":"E","key":"switch"});
    assert_eq!(h.call("timer.start", args.clone())["code"], "WRITE_FAILED");
    assert_eq!(h.call("timer.resumeCheck", json!({}))["id"], "B-task");
    let t = h.call("timer.start", args.clone());
    assert_eq!(t["minutes"], json!([21]));
    assert_eq!(h.call("timer.start", args), t);
    assert_eq!(
        h.call("get", json!({"id":"B-task"}))["actual"]
            .as_array()
            .unwrap()
            .len(),
        1
    );
    assert_eq!(
        h.call("timer.stop", json!({"at":"2026-12-20T08:00:00Z"}))["code"],
        "INVALID"
    );
    assert_eq!(
        h.call("timer.stop", json!({"at":"2026-12-21T00:22:00Z"}))["minutes"],
        json!([1])
    );
}
#[test]
fn timer_undo_and_trash_guard() {
    let mut h = Lab::demo();
    let t = h.call("timer.start", json!({"id":"E"}));
    assert_eq!(h.call("trash", json!({"id":"E"}))["code"], "TIMER_ACTIVE");
    h.call("undo", json!({"opId":t["opId"]}));
    assert_eq!(h.call("timer.resumeCheck", json!({}))["state"], "idle");
}

#[test]
fn workspace_midnight_and_timer_correction() {
    let mut h = Lab::demo();
    h.call("timer.start", json!({"id":"E","at":"2026-12-21T15:59:30Z"}));
    let t = h.call("timer.stop", json!({"at":"2026-12-21T16:01:00Z"}));
    assert_eq!(t["minutes"], json!([0, 1]));
    let row = h.call("get", json!({"id":"E"}));
    let last = &row["actual"][1];
    assert_eq!(last["date"], "2026-12-22");
    assert_eq!(row["actual"][0]["end"], "2026-12-22T00:00:00+08:00");
    assert_eq!(last["start"], row["actual"][0]["end"]);
    let edit = h.call(
        "actual.correct",
        json!({"id":"E","entryId":last["entryId"],"minutes":5}),
    );
    assert_eq!(edit["minutes"], 5);
    let row = h.call("get", json!({"id":"E"}));
    assert_eq!(row["actual"][1]["start"], last["start"]);
    assert_eq!(row["actual"][0]["end"], last["start"]);
    assert_eq!(row["actual"][1]["end"], "2026-12-21T16:01:00Z");
    assert_eq!(row["actual"][1]["minutes"], 5);
}
#[test]
fn desktop_settles_authorized_mcp_timer() {
    let mut h = Lab::demo();
    h.context.actor = "agent".into();
    h.context.origin = "mcp".into();
    h.context.projects = vec!["A".into()];
    h.context.scopes = vec!["timer.start".into()];
    let a = h.call("timer.start", json!({"id":"E"}));
    assert!(a["opId"].is_string());
    h.context.actor = "local".into();
    h.context.origin = "ui".into();
    h.context.scopes = vec!["*".into()];
    h.context.projects = vec!["*".into()];
    assert_eq!(h.call("timer.resumeCheck", json!({}))["id"], "E");
    h.context.now = "2026-12-21T08:30:00+08:00".into();
    assert_eq!(h.call("timer.stop", json!({}))["minutes"], json!([30]));
}
