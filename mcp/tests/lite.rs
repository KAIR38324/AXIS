mod support;
use serde_json::json;
use support::Client;
#[test]
fn move_receipt_is_a_delta_and_replays() {
    let mut c = Client::demo();
    let args = json!({"id":"DONE","parent":"P","index":0,"key":"m","revision":1});
    let r = c.ask("tree_move", args.clone());
    assert_eq!(
        r["changes"][0],
        json!({"id":"DONE","field":"order","before":null,"after":0}),
        "{r}"
    );
    assert!(!r["changes"].to_string().contains("progress"));
    assert_eq!(r, c.ask("tree_move", args));
    let r=c.ask("batch",json!({"ops":[{"op":"task.edit","id":"T2","progress":25},{"op":"task.edit","id":"T2","progress":75}],"key":"p","revision":2}));
    assert_eq!(
        r["changes"],
        json!([{"id":"T2","field":"progress","before":0,"after":75}])
    );
}
#[test]
fn calendar_modes() {
    let mut c = Client::demo();
    let mut a = json!({"start":"2026-12-21","end":"2027-01-03"});
    assert_eq!(c.ask("duration", a.clone())["days"], 14);
    a["mode"] = json!("work");
    assert_eq!(c.ask("duration", a.clone())["days"], 11);
    c.ask(
        "calendar_override",
        json!({"date":"2026-12-21","work":false,"key":"h","revision":1}),
    );
    assert_eq!(c.ask("duration", a)["days"], 10);
    for end in ["2026-12-21", "2027-01-04", "2027-02-10"] {
        let d = c.ask(
            "duration",
            json!({"start":"2026-12-20","end":end,"mode":"work"}),
        );
        let days = c.ask(
            "day",
            json!({"date":"2026-12-20","count":d["calendarDays"]}),
        );
        let count = days["days"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|v| v["work"] == true)
            .count();
        assert_eq!(d["days"], count);
    }
    assert_eq!(
        c.ask(
            "duration",
            json!({"kind":"milestone","end":"2026-12-22","mode":"work"})
        )["days"],
        0
    );
}
#[test]
fn preview_scopes_relations_without_committing() {
    let mut c = Client::demo();
    c.local("dependency.set", json!({"id":"E","target":"T2"}));
    let outside = c.local("dependency.set", json!({"id":"B-task","target":"T2"}));
    assert!(outside["revision"].is_number(), "{outside}");
    let rev = c.store.revision().unwrap();
    let r = c.ask("trash_preview", json!({"id":"T2"}));
    assert_eq!(r["affected"], json!(["T2"]), "{r}");
    assert!(!r.to_string().contains("B-task"));
    for x in ["E", "MB"] {
        assert!(
            r["related"]
                .as_array()
                .unwrap()
                .iter()
                .any(|v| v["id"] == x),
            "{r}"
        );
    }
    let all = c.ask("trash_preview", json!({"ids":["P","T2"]}));
    assert!(all["affected"].as_array().unwrap().contains(&json!("D4")));
    assert_eq!(
        c.ask("trash_preview", json!({"id":"B-task"})),
        json!({"code":"FORBIDDEN"})
    );
    assert_eq!(c.store.revision().unwrap(), rev);
    assert_ne!(c.ask("get", json!({"id":"T2"}))["deleted"], true);
}
#[test]
fn diagnostics_are_local_bounded_and_sanitized() {
    let mut c = Client::demo();
    for i in 0..101 {
        c.wire(json!({"jsonrpc":"2.0","method":"ping","id":i}));
    }
    c.ask(
        "task_edit",
        json!({"id":"T2","status":"secret-data","revision":1,"key":"test-secret"}),
    );
    let d = c.host.local("diagnostics", json!({}), &c.context);
    assert_eq!(d["entries"].as_array().unwrap().len(), 100);
    assert_eq!(d["entries"][0]["code"], "INVALID");
    assert!(!d.to_string().contains("secret"));
    assert!(!d.to_string().contains(&c.token));
}
