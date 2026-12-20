mod support;
use serde_json::json;
use support::Lab;

#[test]
fn pattern_read_does_not_fold_an_exception_into_the_cycle() {
    let mut h = Lab::demo();
    let q = json!({"date":"2027-01-02","settings":true});
    let mut p = h.call("day", q.clone())["pattern"].clone();
    assert_eq!(p["weekStart"], 1);
    p["anchor"] = json!("2026-12-21");
    p["small"][5]["available"] = json!(90);
    assert!(h.call("calendar.set", p.clone())["code"].is_null());
    let edit = json!({"date":"2027-01-02","work":true,"available":0});
    h.call("override", edit);
    let day = h.call("day", q);
    assert_eq!(day["pattern"], p);
    assert_eq!(day["exception"]["available"], 0);
    assert_eq!(day["work"], true);
    let clear = json!({"date":"2027-01-02","reset":true});
    assert_eq!(h.call("override", clear)["available"], 90);
}

#[test]
fn s1() {
    let mut h = Lab::demo();
    for (d, on) in [
        ("2026-12-19", false),
        ("2026-12-26", true),
        ("2027-01-02", false),
    ] {
        assert_eq!(h.call("day", json!({"date":d}))["work"], on);
    }
    assert_eq!(
        h.call("duration", json!({"start":"2028-02-28","end":"2028-03-01"}))["days"],
        3
    );
    assert_eq!(
        h.call("duration", json!({"start":"2026-12-21","end":"2026-12-21"}))["days"],
        1
    );
    assert_eq!(
        h.call("duration", json!({"kind":"milestone","end":"2026-12-21"}))["days"],
        0
    );
    assert_eq!(
        h.call("duration", json!({"start":"2026-12-22","end":"2026-12-21"}))["code"],
        "INVALID"
    );
    for d in ["2026-02-29", "2026-1-02", "2026-12-21T01:00:00Z"] {
        assert_eq!(h.call("day", json!({"date":d}))["code"], "INVALID");
    }
}

#[test]
fn exceptions_are_atomic_and_local() {
    let mut h = Lab::demo();
    let d = json!({"date":"2026-12-21"});
    assert_eq!(h.call("day", d.clone())["available"], 300);
    let r = h.call("override", json!({"date":"2026-12-21","available":0}));
    assert_eq!(r["revision"], 2);
    h.reopen();
    let day = h.call("day", d.clone());
    assert_eq!(day["work"], true);
    assert_eq!(day["available"], 0);
    h.call("undo", json!({"opId":r["opId"]}));
    assert_eq!(h.call("day", d.clone())["available"], 300);
    h.call(
        "override",
        json!({"date":"2026-12-21","available":null,"work":false}),
    );
    assert_eq!(h.call("day", d.clone())["available"], json!(null));
    assert_eq!(h.call("day", d.clone())["work"], false);
    assert_eq!(h.call("day", json!({"date":"2027-01-04"}))["work"], true);
    h.fail_next("receipt");
    assert_eq!(
        h.call("override", json!({"date":"2026-12-21","work":true}))["code"],
        "WRITE_FAILED"
    );
    assert_eq!(h.call("day", d)["work"], false);
}

#[test]
fn sunday_start_and_small_anchor() {
    let mut h = Lab::demo();
    let mut big = vec![json!({"work":false}); 7];
    big[0] = json!({"work":true,"available":95});
    let small = vec![json!({"work":false}); 7];
    let cfg =
        json!({"weekStart":7,"anchor":"2026-12-23","anchorWeek":"small","big":big,"small":small});
    assert_eq!(h.call("calendar.set", cfg.clone())["revision"], 2);
    h.reopen();
    for d in ["2026-12-13", "2026-12-27"] {
        assert_eq!(h.call("day", json!({"date":d}))["available"], 95);
    }
    assert_eq!(h.call("day", json!({"date":"2026-12-20"}))["work"], false);
    assert_eq!(h.call("day", json!({"date":"2026-12-28"}))["work"], false);
    for bad in [
        json!({"weekStart":0}),
        json!({"big":[]}),
        json!({"anchorWeek":"x"}),
    ] {
        let mut args = cfg.clone();
        args.as_object_mut()
            .unwrap()
            .extend(bad.as_object().unwrap().clone());
        assert_eq!(h.call("calendar.set", args)["code"], "INVALID");
    }
    h.context.scopes = vec!["write".into(), "read".into()];
    assert_eq!(h.call("calendar.set", cfg)["code"], "FORBIDDEN");
    assert_eq!(
        h.call("day", json!({"date":"2026-12-20"}))["code"],
        "FORBIDDEN"
    );
}

#[test]
fn calendar_history_needs_calendar_access() {
    let mut h = Lab::demo();
    let edit = h.call("override", json!({"date":"2027-01-02","work":true}));
    h.context.scopes = vec!["read".into(), "write".into()];
    assert_eq!(h.call("history", json!({}))["code"], "FORBIDDEN");
    assert_eq!(
        h.call("undo", json!({"opId":edit["opId"]}))["code"],
        "FORBIDDEN"
    );
    h.context.scopes.push("calendar".into());
    h.call("override", json!({"date":"2027-01-02","available":60}));
    assert_eq!(
        h.call("undo", json!({"opId":edit["opId"]}))["code"],
        "CONFLICT"
    );
}

#[test]
fn explicit_operation_grants_are_limited_to_that_operation() {
    let mut h = Lab::demo();
    h.context.scopes = vec!["override".into()];
    assert_eq!(
        h.call("override", json!({"date":"2027-01-02","work":true}))["revision"],
        2
    );
    assert_eq!(h.call("calendar.set", json!({}))["code"], "FORBIDDEN");
}
#[test]
fn partial_override_follows_template() {
    let mut h = Lab::demo();
    let q = json!({"date":"2026-12-21"});
    h.call("override", json!({"date":"2026-12-21","available":0}));
    let week = vec![json!({"work":false,"available":90}); 7];
    assert_eq!(
        h.call(
            "calendar.set",
            json!({"weekStart":1,"anchor":"2026-12-21","anchorWeek":"big","big":week,"small":week})
        )["revision"],
        3
    );
    let d = h.call("day", q);
    assert_eq!(d["work"], false);
    assert_eq!(d["available"], 0);
}

#[test]
fn bounded_calendar_window() {
    let mut h = Lab::demo();
    let args = json!({"date":"2026-12-19","count":8});
    let days = h.call("day", args.clone());
    assert_eq!(days["days"][2]["available"], 300);
    assert_eq!(days["days"][7]["work"], true);
    for count in [0, 367] {
        assert_eq!(
            h.call("day", json!({"date":"2026-12-19","count":count}))["code"],
            "INVALID"
        );
    }
    h.context.scopes = vec!["read".into()];
    assert_eq!(h.call("day", args)["code"], "FORBIDDEN");
}
