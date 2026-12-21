mod support;
use serde_json::{Value, json};
use support::Client;

const DATE: &str = "2026-12-22";
const NAMES: [&str; 4] = ["agenda", "outline_get", "outline_save", "outline_promote"];

fn tools(c: &mut Client) -> Value {
    let r = c.wire(json!({"jsonrpc":"2.0","id":1,"method":"tools/list"}));
    let mut schemas = json!({});
    for t in r["result"]["tools"].as_array().unwrap() {
        schemas[t["name"].as_str().unwrap()] = t["inputSchema"].clone();
    }
    schemas
}

fn save(project: &str, text: &str, rev: i64) -> Value {
    json!({"project":project,"date":DATE,"key":format!("save-{rev}"),"revision":rev,
      "rows":[{"id":"line","text":text,"depth":0,"kind":"todo"}]})
}

#[test]
fn catalog_describes_group_replacement_and_write_guard() {
    let mut c = Client::demo();
    let s = tools(&mut c);
    for name in NAMES {
        assert!(s[name].is_object(), "{name}");
    }
    assert_eq!(s["agenda"]["properties"]["count"]["maximum"], 42);
    assert_eq!(s["outline_get"]["properties"]["count"]["minimum"], 1);
    let rows = &s["outline_save"]["properties"]["rows"];
    assert_eq!(rows["type"], "array");
    assert_eq!(rows["items"]["properties"]["task"]["type"], "string");
    for name in ["outline_save", "outline_promote"] {
        for field in ["project", "date", "key", "revision"] {
            assert!(
                s[name]["required"]
                    .as_array()
                    .unwrap()
                    .contains(&json!(field))
            );
        }
    }
}

#[test]
fn scope_filters_both_listing_and_direct_calls() {
    let mut c = Client::demo();
    c.grant(json!(["*"]), json!(["read", "write"]));
    let s = tools(&mut c);
    for name in NAMES {
        assert!(s[name].is_null());
        assert_eq!(c.ask(name, json!({}))["code"], "FORBIDDEN", "{name}");
    }
    c.grant(json!(["A"]), json!(["read", "calendar"]));
    let s = tools(&mut c);
    assert!(s["outline_get"].is_object() && s["agenda"].is_object());
    for name in ["outline_save", "outline_promote"] {
        assert!(s[name].is_null());
        assert_eq!(c.ask(name, json!({}))["code"], "FORBIDDEN");
    }
}

#[test]
fn agenda_includes_unestimated_authorized_tasks_only() {
    let mut c = Client::demo();
    let r = c.ask("agenda", json!({"date":DATE,"count":2}));
    assert_eq!(r["revision"], 1, "{r}");
    assert_eq!(r["days"][1]["date"], "2026-12-23");
    assert!(
        r["days"][0]["items"]
            .as_array()
            .unwrap()
            .iter()
            .any(|i| i["id"] == "N" && i.get("min") == Some(&Value::Null))
    );
    assert!(!r.to_string().contains("B-task"));
    assert_eq!(
        c.ask("agenda", json!({"date":DATE,"count":43}))["code"],
        "INVALID"
    );
}

#[test]
fn group_reads_filter_private_notes_and_other_projects() {
    let mut c = Client::demo();
    c.grant(json!(["*"]), json!(["read", "calendar", "write"]));
    for (rev, project, text) in [(1, "", "private"), (2, "B", "hidden"), (3, "A", "shared")] {
        let a = c.ask("outline_save", save(project, text, rev));
        assert_eq!(a["revision"], rev + 1, "{a}");
    }
    assert_eq!(
        c.ask("outline_get", json!({"date":DATE,"project":""}))["groups"][0]["rows"][0]["text"],
        "private"
    );
    c.grant(json!(["A"]), json!(["read", "calendar"]));
    let a = c.ask("outline_get", json!({"date":"2026-12-21","count":2}));
    assert_eq!(a["revision"], 4);
    assert_eq!(a["groups"].as_array().unwrap().len(), 1);
    assert_eq!(a["groups"][0]["rows"][0]["text"], "shared");
}

#[test]
fn private_sources_foreign_targets_and_references_are_denied() {
    let mut c = Client::demo();
    for project in ["", "B"] {
        assert_eq!(
            c.ask("outline_get", json!({"date":DATE,"project":project}))["code"],
            "FORBIDDEN"
        );
        assert_eq!(
            c.ask("outline_save", save(project, "no", 1))["code"],
            "FORBIDDEN"
        );
        let from = json!({"date":DATE,"project":project,"target":"A",
            "rowId":"line","revision":1,"key":"from"});
        assert_eq!(c.ask("outline_promote", from)["code"], "FORBIDDEN");
    }
    let mut foreign = save("A", "", 1);
    foreign["rows"][0]["task"] = json!("B-task");
    assert_eq!(c.ask("outline_save", foreign)["code"], "FORBIDDEN");
    assert_eq!(c.ask("outline_save", save("A", "task", 1))["revision"], 2);
    assert_eq!(
        c.ask(
            "outline_promote",
            json!({"date":DATE,"project":"A","target":"B","rowId":"line","revision":2,"key":"to"})
        )["code"],
        "FORBIDDEN"
    );
    assert_eq!(c.store.revision().unwrap(), 2);
}

#[test]
fn retries_preserve_receipts_and_create_one_task() {
    let mut c = Client::demo();
    let a = save("A", "prepare", 1);
    for field in ["key", "revision"] {
        let mut incomplete = a.clone();
        incomplete.as_object_mut().unwrap().remove(field);
        assert_eq!(c.ask("outline_save", incomplete)["code"], "INVALID");
    }
    let saved = c.ask("outline_save", a.clone());
    assert_eq!(saved["revision"], 2, "{saved}");
    assert!(saved["opId"].is_string());
    let change = c.store.take_change().unwrap();
    assert_eq!(change["opId"], saved["opId"]);
    assert_eq!(change["revision"], 2);
    assert_eq!(c.ask("outline_save", a), saved);
    assert!(c.store.take_change().is_none());
    assert_eq!(
        c.ask("outline_save", save("A", "changed", 1))["code"],
        "KEY_REUSE"
    );
    let mut p =
        json!({"date":DATE,"project":"A","target":"A","rowId":"line","revision":1,"key":"stale"});
    assert_eq!(c.ask("outline_promote", p.clone())["code"], "CONFLICT");
    p["revision"] = json!(2);
    p["key"] = json!("convert");
    let made = c.ask("outline_promote", p.clone());
    assert_eq!(made["revision"], 3, "{made}");
    assert!(made["id"].is_string() && made["opId"].is_string());
    let change = c.store.take_change().unwrap();
    assert_eq!(change["opId"], made["opId"]);
    assert_eq!(change["revision"], 3);
    assert!(change["ids"].as_array().unwrap().contains(&made["id"]));
    assert_eq!(c.ask("outline_promote", p), made);
    assert!(c.store.take_change().is_none());
    assert_eq!(c.store.revision().unwrap(), 3);
    assert_eq!(c.ask("get", json!({"id":made["id"]}))["name"], "prepare");
    assert_eq!(
        c.ask("outline_get", json!({"date":DATE}))["groups"][0]["rows"][0]["task"],
        made["id"]
    );
}

#[test]
fn calendar_revocation_blocks_receipts_and_history_writes() {
    let mut c = Client::demo();
    c.grant(
        json!(["*"]),
        json!(["read", "write", "history", "calendar"]),
    );
    let request = save("A", "draft", 1);
    let saved = c.ask("outline_save", request.clone());
    let undo = json!({"opId":saved["opId"],"revision":2,"key":"day-undo"});
    let reversed = c.ask("undo", undo.clone());
    assert_eq!(reversed["revision"], 3, "{reversed}");
    let redo = json!({"opId":reversed["opId"],"revision":3,"key":"day-redo"});
    c.grant(json!(["*"]), json!(["read", "write", "history"]));
    // A new grant has its own idempotency namespace. It cannot replay the
    // old token's undo receipt, and a fresh request still needs calendar.
    assert_eq!(c.ask("undo", undo.clone())["code"], "CONFLICT");
    let mut fresh = undo;
    fresh["revision"] = json!(3);
    for (name, args) in [
        ("outline_save", request),
        ("undo", fresh),
        ("redo", redo.clone()),
    ] {
        assert_eq!(c.ask(name, args)["code"], "FORBIDDEN", "{name}");
    }
    assert_eq!(c.store.revision().unwrap(), 3);
    c.grant(
        json!(["*"]),
        json!(["read", "write", "history", "calendar"]),
    );
    let restored = c.ask("redo", redo);
    assert_eq!(restored["revision"], 4, "{restored}");
}
