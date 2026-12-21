mod support;
use serde_json::json;
use support::Lab;

#[test]
fn c3() {
    let mut h = Lab::demo();
    let q = json!({"id":"N","base":"B0"});
    assert!(h.call("compare", q.clone())["delta"].is_null());
    assert_eq!(h.call("supplement", q.clone())["added"], true);
    assert_eq!(h.call("supplement", q)["code"], "ALREADY_FROZEN");
    assert_eq!(
        h.call("compare", json!({"id":"T2","base":"B0"}))["delta"],
        1
    );
    assert_eq!(
        h.call("compare", json!({"id":"DONE","base":"B0"}))["actualDelta"],
        3
    );
    h.reopen();
    let v = h.call("compare", json!({"id":"N","base":"B0"}));
    assert_eq!(v["delta"], 0);
    assert_eq!(v["baseline"]["origin"], "ui");
    assert_eq!(v["baseline"]["now"], h.context.now);
    assert_eq!(v["baseline"]["supplement"], true);
    assert_eq!(
        h.call("compare", json!({"id":"N","base":"B1"}))["delta"],
        json!(null)
    );
    assert_eq!(h.call("compare", json!({"id":"DONE"}))["delta"], 4);
    assert_eq!(
        h.call("compare", json!({"id":"T2","base":"B1"}))["delta"],
        0
    );
}

#[test]
fn project_and_version_are_stable() {
    let mut h = Lab::demo();
    let b = json!({"project":"B","base":"initial","name":"review"});
    assert_eq!(h.call("freeze", b.clone())["base"], "initial");
    assert_eq!(
        h.call("freeze", json!({"project":"B","base":"another"}))["code"],
        "ALREADY_FROZEN"
    );
    assert_eq!(h.call("snapshot", b)["code"], "ALREADY_FROZEN");
    assert_eq!(
        h.call(
            "snapshot",
            json!({"project":"A","base":"v2","name":"review"})
        )["base"],
        "v2"
    );
    h.reopen();
    assert_eq!(h.call("compare", json!({"id":"B-task"}))["delta"], 0);
    assert_eq!(
        h.call("supplement", json!({"id":"B-task","base":"v2"}))["code"],
        "PROJECT_MISMATCH"
    );
    assert_eq!(
        h.call("supplement", json!({"id":"D4","base":"B0"}))["code"],
        "UNSCHEDULED"
    );
    assert_eq!(
        h.call("supplement", json!({"id":"N","base":"review"}))["code"],
        "NOT_FOUND"
    );
    let v = h.call("compare", json!({"id":"MF","base":"v2"}));
    assert_eq!(v["baseline"]["kind"], "milestone");
    assert_eq!(v["baseline"]["start"], "2026-12-10");
    assert_eq!(v["delta"], 0);
    assert!(v["actualDelta"].is_null());
    assert_eq!(h.call("compare", json!({"id":"T2"}))["delta"], 1);
}

// Seed calendar boundary values directly until scheduling commands land in S1.
#[test]
fn calendar_dates_are_strict_and_signed() {
    let mut h = Lab::demo();
    let db = rusqlite::Connection::open(
        h.file("seed")
            .parent()
            .unwrap()
            .parent()
            .unwrap()
            .join("axis.sqlite"),
    )
    .unwrap();
    let set = |date: &str| {
        db.execute(
            "UPDATE objects SET data=json_set(data,'$.end',?) WHERE id='X'",
            [date],
        )
        .unwrap()
    };
    set("2028-02-30");
    let q = json!({"id":"X","base":"B0"});
    assert_eq!(h.call("supplement", q.clone())["code"], "INVALID");
    set("2028-03-01");
    assert_eq!(h.call("supplement", q.clone())["added"], true);
    set("2028-02-28");
    assert_eq!(h.call("supplement", q.clone())["code"], "ALREADY_FROZEN");
    assert_eq!(h.call("compare", q.clone())["delta"], -2);
    set("2029-01-01");
    assert_eq!(h.call("compare", q)["delta"], 306);
}

#[test]
fn review_baseline_visibility() {
    let mut h = Lab::demo();
    h.context.projects = vec!["B".into()];
    for op in ["compare", "supplement", "freeze", "snapshot"] {
        for base in ["B0", "unused"] {
            let args = if matches!(op, "compare" | "supplement") {
                json!({"id":"B-task","base":base})
            } else {
                json!({"project":"B","base":base})
            };
            assert_eq!(h.call(op, args)["code"], "FORBIDDEN", "{op} {base}");
        }
    }
    let b = h.call("freeze", json!({"project":"B"}));
    assert_eq!(
        h.call("compare", json!({"id":"B-task","base":b["base"]}))["delta"],
        0
    );
    for projects in [vec!["A".into(), "B".into()], vec!["*".into()]] {
        h.context.projects = projects;
        for op in ["compare", "supplement"] {
            assert_eq!(
                h.call(op, json!({"id":"B-task","base":"B0"}))["code"],
                "PROJECT_MISMATCH"
            );
        }
    }
    assert_eq!(
        h.call("compare", json!({"id":"B-task","base":"unused"}))["code"],
        "NOT_FOUND"
    );
    assert_eq!(
        h.call("snapshot", json!({"project":"B","base":"B0"}))["code"],
        "ALREADY_FROZEN"
    );
}

#[test]
fn frozen_parent_range() {
    let mut h = Lab::demo();
    let parent = json!({"id":"P","base":"v"});
    h.call("snapshot", json!({"project":"A","base":"v"}));
    let old = h.call("rollup", json!({"id":"P"}));
    let v = h.call("compare", parent.clone());
    assert_eq!(v["baseline"]["start"], old["range"][0]);
    assert_eq!(v["baseline"]["end"], old["range"][1]);
    let manual = json!(["2026-12-04", "2026-12-11"]);
    h.call("override.parent", json!({"id":"P","range":manual}));
    let v = h.call("compare", parent);
    assert_eq!(v["delta"], 1);
    assert_eq!(v["current"]["end"], manual[1]);
    h.call("supplement", json!({"id":"P"}));
    assert_eq!(
        h.call("compare", json!({"id":"P"}))["baseline"]["end"],
        manual[1]
    );
    assert!(h.call("compare", json!({"id":"X","base":"v"}))["baseline"]["start"].is_null());
}

#[test]
fn supplement_only_the_original() {
    let mut h = Lab::demo();
    let review = h.call("snapshot", json!({"project":"A","name":"首轮评审"}));
    let id = h.call("task.create", json!({"project":"A","name":"新任务"}))["id"].clone();
    h.call(
        "resize",
        json!({"id":id,"start":"2026-12-10","end":"2026-12-12"}),
    );
    let q = json!({"id":id,"base":review["base"]});
    let check = h.call("compare", q.clone());
    assert!(check["baseline"].is_null());
    assert_eq!(check["current"]["end"], "2026-12-12");
    assert_eq!(h.call("supplement", q.clone())["code"], "ALREADY_FROZEN");
    let request = json!({"id":id,"base":"B0","key":"late-entry"});
    let added = h.call("supplement", request.clone());
    assert_eq!(added["code"], "ALREADY_FROZEN");
    assert_eq!(
        h.call("compare", json!({"id":id}))["baseline"]["automatic"],
        true
    );
    h.call("shift", json!({"ids":[id],"days":3}));
    assert_eq!(h.call("supplement", request), added);
    assert_eq!(h.call("compare", json!({"id":id}))["delta"], 3);
    assert!(h.call("compare", q)["baseline"].is_null());
}
