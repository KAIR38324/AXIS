mod support;
use serde_json::json;
use support::Lab;

#[test]
fn s2() {
    let mut h = Lab::demo();
    assert_eq!(
        h.call("allocate", json!({"id":"E","min":5}))["days"],
        json!([2, 2, 1])
    );
    h.call("allocate", json!({"id":"E","min":240}));
    assert_eq!(
        h.call("lock", json!({"id":"E","date":"2026-12-21","min":120}))["days"],
        json!([120, 60, 60])
    );
    assert_eq!(
        h.call("allocate", json!({"id":"OFF","min":90}))["unassigned"],
        90
    );
    assert_eq!(
        h.call("lock", json!({"id":"E","date":"2026-12-23","min":0}))["days"],
        json!([120, 120, 0])
    );
    assert_eq!(
        h.call("lock", json!({"id":"E","date":"2026-12-22","min":180}))["total"],
        300
    );
    assert_eq!(
        h.call("allocate", json!({"id":"E","min":360}))["unassigned"],
        60
    );
    assert_eq!(
        h.call("unlock", json!({"id":"E","date":"2026-12-23"}))["days"],
        json!([120, 180, 60])
    );
    assert_eq!(
        h.call("lock", json!({"id":"OFF","date":"2026-12-27","min":30}))["unassigned"],
        60
    );
}
#[test]
fn yesterday() {
    let mut h = Lab::demo();
    assert_eq!(
        h.call("lock", json!({"id":"Y","date":"2026-12-21","min":180}))["total"],
        300
    );
    h.context.now = "2026-12-22T00:00:00+08:00".into();
    assert_eq!(h.call("allocate", json!({"id":"Y","min":10}))["total"], 300);
}
#[test]
fn calendar_undo() {
    let mut h = Lab::demo();
    h.call("allocate", json!({"id":"E","min":5}));
    h.context.now = "2026-12-22T00:00:00+08:00".into();
    let event = h.call("override", json!({"date":"2026-12-22","work":false}));
    h.reopen();
    assert_eq!(
        h.call("get", json!({"id":"E"}))["reserved"]["2026-12-23"],
        3
    );
    assert_eq!(
        h.call("allocation", json!({"id":"E"}))["days"],
        json!([2, 0, 3])
    );
    h.call("undo", json!({"opId":event["opId"]}));
    assert_eq!(
        h.call("allocation", json!({"id":"E"}))["days"],
        json!([2, 2, 1])
    );
}
#[test]
fn indirect_calendar_permission() {
    let mut h = Lab::demo();
    h.call("allocate", json!({"id":"B-task","min":30}));
    h.call("allocate", json!({"id":"E","min":5}));
    h.context.projects = vec!["A".into()];
    assert_eq!(
        h.call("override", json!({"date":"2026-12-22","work":false}))["code"],
        "FORBIDDEN"
    );
    assert_eq!(h.call("day", json!({"date":"2026-12-22"}))["work"], true);
    assert_eq!(
        h.call("get", json!({"id":"E"}))["reserved"]["2026-12-22"],
        2
    );
}
#[test]
fn resize_reclaims_past_and_locked_minutes() {
    let mut h = Lab::demo();
    use axis_core::{
        allocation::recompute,
        calendar::{Calendar, date},
    };
    let cal = Calendar::default();
    let today = date(&json!("2026-12-21")).unwrap();
    h.call("allocate", json!({"id":"E","min":240}));
    h.call("lock", json!({"id":"E","date":"2026-12-23","min":120}));
    let mut row = h.call("get", json!({"id":"E"}));
    row["end"] = json!("2026-12-22");
    recompute(&mut row, &cal, today).unwrap();
    assert_eq!(row["reserved"], json!({"2026-12-21":120,"2026-12-22":120}));
    assert_eq!(row["locks"], json!({}));

    h.call("lock", json!({"id":"E","date":"2026-12-22","min":60}));
    let mut row = h.call("get", json!({"id":"E"}));
    row["end"] = json!("2026-12-24");
    recompute(&mut row, &cal, today).unwrap();
    assert_eq!(
        row["reserved"],
        json!({"2026-12-21":30,"2026-12-22":60,"2026-12-23":120,"2026-12-24":30})
    );
    row["start"] = json!("2026-12-22");
    recompute(&mut row, &cal, today.next_day().unwrap()).unwrap();
    assert_eq!(
        row["reserved"],
        json!({"2026-12-22":60,"2026-12-23":120,"2026-12-24":60})
    );
    assert_eq!(row["minutes"], 240);
}
