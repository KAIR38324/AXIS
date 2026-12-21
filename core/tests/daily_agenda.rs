mod support;
use serde_json::{Value, json};
use support::Lab;

fn item(h: &mut Lab, date: &str, id: &str) -> Option<Value> {
    let day = h.call("daily", json!({"date":date,"details":true}));
    day["items"]
        .as_array()
        .unwrap()
        .iter()
        .find(|i| i["id"] == id)
        .cloned()
}

#[test]
fn unestimated_tasks_cover_inclusive_dates_including_past_and_days_off() {
    let mut h = Lab::demo();
    for (id, date) in [
        ("N", "2026-12-22"),
        ("N", "2026-12-23"),
        ("OFF", "2026-12-27"),
        ("T2", "2026-12-05"),
    ] {
        let row = item(&mut h, date, id).unwrap();
        assert_eq!(row["min"], Value::Null);
        assert_eq!(row["remaining"], 0);
    }
    for id in ["N", "X", "P", "D2"] {
        assert!(item(&mut h, "2026-12-21", id).is_none());
    }
    assert!(item(&mut h, "2026-12-24", "N").is_none());
    assert_eq!(h.call("daily", json!({"date":"2026-12-22"}))["total"], 80);
}

#[test]
fn moving_and_resizing_keep_empty_estimates() {
    let mut h = Lab::demo();
    h.call("shift", json!({"ids":["N"],"days":1}));
    let n = h.call("get", json!({"id":"N"}));
    assert_eq!(n["start"], "2026-12-23");
    assert!(n["minutes"].is_null());
    h.call("resize", json!({"id":"N","edge":"end","date":"2026-12-25"}));
    let n = h.call("get", json!({"id":"N"}));
    assert_eq!(n["end"], "2026-12-25");
    assert!(n["minutes"].is_null());
    assert!(item(&mut h, "2026-12-25", "N").is_some());
}

#[test]
fn legacy_automatic_zero_is_visible_but_locked_zero_is_hidden() {
    let mut h = Lab::demo();
    h.fixture_db().execute("UPDATE objects SET data=json_patch(data, ?) WHERE id='N'",
        [json!({"minutes":0,"reserved":{"2026-12-22":0,"2026-12-23":0},"locks":{},"unassigned":0}).to_string()]).unwrap();
    let q = json!({"id":"N","date":"2026-12-22","min":0});
    h.call("daily.check", q.clone());
    h.call("lock", q.clone());
    assert!(item(&mut h, "2026-12-22", "N").is_none());
    assert!(item(&mut h, "2026-12-23", "N").unwrap()["min"].is_null());
    h.call("unlock", q);
    assert_eq!(item(&mut h, "2026-12-22", "N").unwrap()["checked"], true);
}

#[test]
fn closed_intervals_and_archived_parents_hide_unestimated_tasks() {
    let mut h = Lab::demo();
    h.call("complete", json!({"id":"N"}));
    assert!(item(&mut h, "2026-12-22", "N").is_none());
    h.context.now = "2026-12-23T09:00:00+08:00".into();
    h.call("reopen", json!({"id":"N"}));
    assert!(item(&mut h, "2026-12-22", "N").is_none());
    assert!(item(&mut h, "2026-12-23", "N").is_some());
    h.call("archive", json!({"id":"A"}));
    assert!(item(&mut h, "2026-12-23", "N").is_none());
}

#[test]
fn agenda_is_scoped_and_matches_detailed_daily_across_years() {
    let mut h = Lab::demo();
    h.context.projects = vec!["A".into()];
    let one = h.call("agenda", json!({"date":"2026-12-22"}));
    assert_eq!(one["days"].as_array().map(Vec::len), Some(1));
    let range = h.call("agenda", json!({"date":"2026-12-22","count":42}));
    assert_eq!(range["revision"], 1);
    assert_eq!(range["days"][0], one["days"][0]);
    assert_eq!(range["days"][41]["date"], "2027-02-01");
    assert_eq!(range["days"].as_array().unwrap().len(), 42);
    for day in range["days"].as_array().unwrap() {
        assert_eq!(
            *day,
            h.call("daily", json!({"date":day["date"],"details":true}))
        );
        for key in ["items", "balances"] {
            assert!(
                day[key]
                    .as_array()
                    .unwrap()
                    .iter()
                    .all(|i| i["project"] == "A")
            );
        }
    }
}

#[test]
fn agenda_rejects_bad_intervals() {
    let mut h = Lab::demo();
    for n in [
        json!(0),
        json!(43),
        json!(1.5),
        json!(-1),
        json!("1"),
        Value::Null,
    ] {
        assert_eq!(
            h.call("agenda", json!({"date":"2026-12-22","count":n}))["code"],
            "INVALID"
        );
    }
    assert_eq!(
        h.call("agenda", json!({"date":"9999-12-31","count":2}))["code"],
        "INVALID"
    );
}
#[test]
fn explicit_zero_lock_always_wins_over_a_saved_check() {
    let mut h = Lab::demo();
    h.fixture_db()
        .execute(
            "UPDATE objects SET data=json_patch(data, ?) WHERE id='N'",
            [json!({"checks":{"2026-12-22":true},"locks":{"2026-12-22":0}}).to_string()],
        )
        .unwrap();
    assert!(item(&mut h, "2026-12-22", "N").is_none());
    assert_eq!(item(&mut h, "2026-12-23", "N").unwrap()["min"], Value::Null);
}

#[test]
fn shifting_a_zero_lock_moves_only_the_hidden_day() {
    let mut h = Lab::demo();
    h.call("lock", json!({"id":"N","date":"2026-12-22","min":0}));
    h.call("shift", json!({"ids":["N"],"days":1}));
    assert!(item(&mut h, "2026-12-23", "N").is_none());
    assert_eq!(item(&mut h, "2026-12-24", "N").unwrap()["min"], Value::Null);
    assert_eq!(h.call("get", json!({"id":"N"}))["minutes"], Value::Null);
    h.call("unlock", json!({"id":"N","date":"2026-12-23"}));
    assert_eq!(item(&mut h, "2026-12-23", "N").unwrap()["min"], Value::Null);
}
