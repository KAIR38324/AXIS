mod support;
use serde_json::json;
use support::Lab;
#[test]
fn s6() {
    let mut h = Lab::demo();
    let r = h.call("shift", json!({"ids":["P","T2"],"days":3}));
    assert_eq!(r["ends"], json!({"T2":"2026-12-09","MB":"2026-12-09"}));
    assert_eq!(h.call("get", json!({"id":"MF"}))["date"], "2026-12-10");
    assert_eq!(h.call("get", json!({"id":"DONE"}))["end"], "2026-12-09");
    h.call("undo", json!({"opId":r["opId"]}));
    assert_eq!(h.call("get", json!({"id":"T2"}))["end"], "2026-12-06");
}
#[test]
fn preview_and_fixed() {
    let mut h = Lab::demo();
    let q = json!({"ids":["P","T2","T2"],"days":3});
    let p = h.call("preview", q.clone());
    assert_eq!(p["ends"]["MB"], "2026-12-09");
    assert_eq!(h.call("get", json!({"id":"T2"}))["end"], "2026-12-06");
    let r = h.call("shift", q);
    assert_eq!(p["ends"], r["ends"]);
    assert_eq!(
        h.call("compare", json!({"id":"T2","base":"B0"}))["delta"],
        4
    );
    assert_eq!(
        h.call("get", json!({"id":"DONE"}))["actualEnd"],
        "2026-12-08"
    );
    let history = h.call("history", json!({}));
    assert_eq!(
        h.call("shift", json!({"ids":["DONE","MF","D4"],"days":1}))["ends"],
        json!({})
    );
    assert_eq!(h.call("history", json!({})), history);
    assert_eq!(
        h.call("shift", json!({"ids":["X"],"days":2}))["ends"]["X"],
        "2027-01-02"
    );
    h.context.projects = vec!["A".into()];
    assert_eq!(
        h.call("preview", json!({"ids":["B-task"],"days":1}))["code"],
        "FORBIDDEN"
    );
}
#[test]
fn slots_and_bounds() {
    let mut h = Lab::demo();
    let slots = json!([["09:00", "10:00"]]);
    h.call(
        "block.set",
        json!({"id":"E","date":"2026-12-22","slots":slots}),
    );
    h.call("daily.check", json!({"id":"E","date":"2026-12-22"}));
    h.call("shift", json!({"ids":["E"],"days":5}));
    let old = h.call("get", json!({"id":"E"}));
    assert_eq!(old["blocks"]["2026-12-27"], slots);
    assert_eq!(old["checks"]["2026-12-22"], true);
    assert_eq!(old["locks"]["2026-12-27"], 80);
    let mut q = json!({"id":"E","edge":"end","date":"2026-12-26"});
    let warning = h.call("resize", q.clone());
    assert_eq!(warning["code"], "CONFIRM_REQUIRED");
    assert_eq!(warning["removedBlocks"]["2026-12-27"], slots);
    assert_eq!(h.call("get", json!({"id":"E"})), old);
    q["confirm"] = json!(true);
    let r = h.call("resize", q);
    let new = h.call("get", json!({"id":"E"}));
    assert_eq!(new["start"], "2026-12-26");
    assert_eq!(new["reserved"]["2026-12-26"], 240);
    h.call("undo", json!({"opId":r["opId"]}));
    assert_eq!(h.call("get", json!({"id":"E"})), old);
}
#[test]
fn parent_and_pending() {
    let mut h = Lab::demo();
    h.call("shift", json!({"ids":["K"],"days":1}));
    assert_eq!(
        h.call("rollup", json!({"id":"R"}))["range"][0],
        "2026-12-21"
    );
    h.call("shift", json!({"ids":["R","K"],"days":2}));
    assert_eq!(
        h.call("rollup", json!({"id":"R"}))["range"],
        json!(["2026-12-23", "2026-12-26"])
    );
    h.call("unschedule", json!({"id":"T2"}));
    assert_eq!(h.call("get", json!({"id":"MB"}))["pending"], true);
}
#[test]
fn preview_includes_recomputed_parent_and_handles_overrides() {
    let mut h = Lab::demo();
    let args = json!({"ids":["P"],"days":3});
    let preview = h.call("preview", args.clone());
    h.call("shift", args.clone());
    assert_eq!(
        preview["ranges"]["P"],
        h.call("rollup", json!({"id":"P"}))["range"]
    );
    h.call(
        "override.parent",
        json!({"id":"P","progress":100,"range":["2026-12-10","2026-12-11"]}),
    );
    let r = h.call("shift", args);
    assert_eq!(r["ends"]["T2"], "2026-12-12");
    assert_eq!(r["ranges"]["P"], json!(["2026-12-13", "2026-12-14"]));
}
#[test]
fn no_op_and_left_edge() {
    let mut h = Lab::demo();
    let r = h.call(
        "resize",
        json!({"id":"E","edge":"start","date":"2026-12-21"}),
    );
    assert!(r["opId"].is_null());
    let q = json!({"id":"E","edge":"start","date":"2026-12-20"});
    let r = h.call("resize", q);
    assert_eq!(r["ranges"]["E"], json!(["2026-12-20", "2026-12-23"]));
    assert_eq!(
        h.call("resize", json!({"id":"E","edge":"end","date":"2026-12-19"}))["code"],
        "INVALID"
    );
}
#[test]
fn atomic_schedule() {
    let mut h = Lab::demo();
    let task = h.call("task.create", json!({"parent":"A","name":"new"}));
    let id = &task["id"];
    let q = json!({"id":id});
    assert_eq!(
        h.call("allocate", json!({"id":id,"min":61}))["unassigned"],
        61
    );
    let old = h.call("get", q.clone());
    assert_eq!(h.call("shift", json!({"ids":[id],"days":3}))["moved"], 0);
    for bad in [
        json!({"id":id,"start":"2026-12-21"}),
        json!({"id":id,"start":"2026-12-22","end":"2026-12-21"}),
        json!({"id":id,"edge":"end","date":"2026-12-22","start":"2026-12-21","end":"2026-12-22"}),
    ] {
        assert_eq!(h.call("resize", bad)["code"], "INVALID");
    }
    let args = json!({"id":id,"start":"2026-12-26","end":"2026-12-28"});
    let mut preview = args.clone();
    preview["action"] = json!("resize");
    let p = h.call("preview", preview.clone());
    assert_eq!(p["ends"][id.as_str().unwrap()], "2026-12-28", "{p}");
    assert_eq!(h.call("get", q.clone()), old);
    let r = h.call("resize", args.clone());
    assert_eq!(r["ranges"], p["ranges"]);
    assert_eq!(h.call("allocation", q.clone())["days"], json!([31, 0, 30]));
    h.call("undo", json!({"opId":r["opId"]}));
    assert_eq!(h.call("get", q.clone()), old);
    h.call("resize", args.clone());
    let base = json!({"id":id,"base":"B0"});
    assert_eq!(
        h.call("compare", base.clone())["baseline"]["end"],
        "2026-12-28"
    );
    assert_eq!(h.call("supplement", base.clone())["code"], "ALREADY_FROZEN");
    h.call("unschedule", q);
    assert_eq!(
        h.call(
            "resize",
            json!({"id":id,"start":"2026-12-29","end":"2026-12-29"})
        )["moved"],
        1
    );
    assert_eq!(h.call("compare", base)["delta"], 1);
    h.context.projects = vec!["B".into()];
    assert_eq!(h.call("preview", preview)["code"], "FORBIDDEN");
    assert_eq!(h.call("resize", args)["code"], "FORBIDDEN");
}
#[test]
fn milestone_only_leaf() {
    let mut h = Lab::demo();
    let n = h.call(
        "node.create",
        json!({"parent":"T2","name":"bound","date":"2026-12-12"}),
    );
    let node = json!({"id":n["id"]});
    assert_eq!(
        h.call(
            "node.bind",
            json!({"id":n["id"],"target":"T2","edge":"end"})
        )["date"],
        "2026-12-06"
    );
    let r = h.call(
        "resize",
        json!({"id":"T2","edge":"end","date":"2026-12-07"}),
    );
    assert_eq!(r["ends"]["T2"], "2026-12-07", "{r}");
    assert_eq!(h.call("get", node.clone())["end"], "2026-12-07");
    let u = h.call("unschedule", json!({"id":"T2"}));
    assert_eq!(h.call("get", node.clone())["pending"], true);
    assert_eq!(h.call("shift", json!({"ids":["T2"],"days":1}))["moved"], 0);
    let restored = h.call(
        "resize",
        json!({"id":"T2","start":"2026-12-21","end":"2026-12-23"}),
    );
    let bound = h.call("get", node.clone());
    assert_eq!(bound["end"], "2026-12-23");
    assert_ne!(bound["pending"], true);
    assert_eq!(
        h.call("compare", json!({"id":"T2","base":"B0"}))["delta"],
        18
    );
    h.call("undo", json!({"opId":restored["opId"]}));
    assert_eq!(h.call("get", node.clone())["pending"], true);
    h.call("undo", json!({"opId":u["opId"]}));
    assert_eq!(h.call("get", node.clone())["end"], "2026-12-07");
    assert_eq!(h.call("get", json!({"id":"T2"}))["end"], "2026-12-07");
    assert_eq!(
        h.call(
            "resize",
            json!({"id":"D2","start":"2026-12-21","end":"2026-12-23"})
        )["code"],
        "INVALID"
    );
}
#[test]
fn partial_date_keeps_manual_work() {
    let mut h = Lab::demo();
    let r = h.call("lock", json!({"id":"X","date":"2026-12-31","min":45}));
    assert_eq!(r["total"], 45, "{r}");
    h.call("shift", json!({"ids":["X"],"days":2}));
    let x = h.call("get", json!({"id":"X"}));
    assert!(x["start"].is_null());
    assert_eq!(x["locks"], json!({"2027-01-02":45}));
    assert_eq!(x["reserved"], x["locks"]);
    assert_eq!(
        h.call("daily", json!({"id":"X","date":"2027-01-02"}))["min"],
        45
    );
}
#[test]
fn replacing_range_requires_confirmation() {
    let mut h = Lab::demo();
    h.call(
        "block.set",
        json!({"id":"E","date":"2026-12-22","slots":[["09:00","10:00"]]}),
    );
    let mut a = json!({"id":"E","start":"2026-12-23","end":"2026-12-23"});
    assert_eq!(h.call("resize", a.clone())["code"], "CONFIRM_REQUIRED");
    assert_eq!(h.call("get", json!({"id":"E"}))["start"], "2026-12-21");
    a["confirm"] = json!(true);
    assert_eq!(h.call("resize", a)["moved"], 1);
    assert_eq!(h.call("get", json!({"id":"E"}))["blocks"], json!({}));
}
