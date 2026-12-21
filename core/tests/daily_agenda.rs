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
fn agenda_inherits_the_current_stage_through_nested_tasks() {
    let mut h = Lab::demo();
    let stage = h.call("stage.create", json!({"project":"A","name":"设计与装配"}))["id"].clone();
    let parent = h.call("task.create", json!({"parent":stage,"name":"结构设计"}))["id"].clone();
    let leaf = h.call(
        "task.create",
        json!({"parent":parent,"name":"结构图纸","start":"2026-12-21","end":"2026-12-21"}),
    )["id"]
        .as_str()
        .unwrap()
        .to_owned();
    let query = json!({"date":"2026-12-21","properties":true});
    let read = |h: &mut Lab| h.call("agenda", query.clone())["properties"][&leaf].clone();
    let info = read(&mut h);
    assert_eq!(info["stage"]["name"], "设计与装配");
    assert_eq!(info["stage"]["id"], stage);
    h.call("stage.edit", json!({"id":stage,"name":"设计复核"}));
    assert_eq!(read(&mut h)["stage"]["name"], "设计复核");
    h.call("tree.move", json!({"id":parent,"parent":"A"}));
    let info = read(&mut h);
    assert!(info.is_object() && info["stage"].is_null());
    h.context.projects = vec!["B".into()];
    assert!(read(&mut h).is_null());
}

#[test]
fn daily_custom_fields_resolve_labels_and_zero_only_in_the_owning_project() {
    let mut h = Lab::demo();
    let make = |h: &mut Lab, project: &str| {
        h.call(
            "task.create",
            json!({"parent":project,"name":"今日任务","start":"2026-12-21","end":"2026-12-21"}),
        )["id"]
            .as_str()
            .unwrap()
            .to_owned()
    };
    let a = make(&mut h, "A");
    let b = make(&mut h, "B");
    let def=h.call("field.define",json!({"project":"A","type":"single","inherit":true,"name":"验收","options":[{"id":"ok","name":"通过"}]}));
    let flag = h.call("field.define", json!({"type":"checkbox","name":"出库"}));
    let amount = h.call("field.define", json!({"type":"percent","name":"进度"}));
    let f = def["id"].as_str().unwrap();
    let c = flag["id"].as_str().unwrap();
    let n = amount["id"].as_str().unwrap();
    for (id, field, value) in [
        ("A", f, json!("ok")),
        (a.as_str(), c, json!(false)),
        (a.as_str(), n, json!(0)),
    ] {
        assert!(
            h.call("value.set", json!({"id":id,"field":field,"value":value}))["code"].is_null()
        );
    }
    let query = json!({"date":"2026-12-21","properties":true,"customFields":[f,c,n]});
    let agenda = h.call("agenda", query.clone());
    let info = &agenda["properties"][&a]["custom"];
    assert_eq!(info[f]["value"], "通过");
    assert_eq!(info[c]["value"], false);
    assert_eq!(info[n]["value"], 0);
    assert!(agenda["properties"][&b]["custom"][f].is_null());
    h.call("field.archive", json!({"field":f}));
    assert!(h.call("agenda", query)["properties"][&a]["custom"][f].is_null());
}

#[test]
fn agenda_priority_follows_project_inheritance_and_explicit_clear() {
    let mut h = Lab::demo();
    h.call("project.edit", json!({"id":"A","priority":"high"}));
    let id = h.call(
        "task.create",
        json!({"parent":"A","name":"校对","start":"2026-12-20","end":"2026-12-22"}),
    )["id"]
        .as_str()
        .unwrap()
        .to_owned();
    let query = json!({"date":"2026-12-21","properties":true});
    h.call(
        "value.set",
        json!({"id":id,"field":"priority","inherit":true}),
    );
    assert_eq!(
        h.call("agenda", query.clone())["properties"][&id]["priority"],
        "high"
    );
    h.call(
        "value.set",
        json!({"id":id,"field":"priority","value":null}),
    );
    let result = h.call("agenda", query);
    assert_eq!(
        result["properties"][&id].get("priority"),
        Some(&json!(null))
    );
}

#[test]
fn agenda_fields_include_scoped_original_dates_once_for_the_whole_range() {
    let mut h = Lab::demo();
    let id=h.call("task.create",json!({"parent":"A","name":"校对","owner":"小林","status":"doing","start":"2026-12-20","end":"2026-12-22"}))["id"].clone();
    assert!(id.is_string());
    h.call(
        "resize",
        json!({"id":id,"start":"2026-12-21","end":"2026-12-24"}),
    );
    let args = json!({"date":"2026-12-21","count":2,"properties":true});
    let agenda = h.call("agenda", args.clone());
    let fields = &agenda["properties"][id.as_str().unwrap()];
    assert_eq!(fields["baseline"]["start"], "2026-12-20");
    assert_eq!(fields["baseline"]["end"], "2026-12-22");
    assert_eq!(fields["end"], "2026-12-24");
    assert_eq!(fields["delta"], 2);
    assert_eq!(fields["owner"], "小林");
    assert_eq!(fields["status"], "doing");
    assert!(agenda["properties"]["N"]["baseline"].is_null());
    assert!(agenda["properties"]["T2"].is_null());
    assert!(h.call("agenda", json!({"date":"2026-12-21"}))["properties"].is_null());
    h.context.projects = vec!["B".into()];
    assert!(h.call("agenda", args)["properties"][id.as_str().unwrap()].is_null());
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
