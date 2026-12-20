mod support;
use serde_json::json;
use support::Client;

#[test]
fn scoped_search_tree_and_private_content() {
    let mut c = Client::demo();
    assert_eq!(c.ask("search", json!({"text":"B独有"}))["count"], 0);
    assert_eq!(
        c.ask("get_attachment", json!({"id":"B-file"}))["code"],
        "FORBIDDEN"
    );
    assert_eq!(
        c.ask("get_attachment", json!({"id":"SHARED"}))["code"],
        "FORBIDDEN"
    );
    let hit = c.ask("search", json!({"text":"设备","limit":1}));
    assert_eq!(hit["hits"][0]["id"], "T2");
    let tree = c.ask("tree_list", json!({}));
    assert_eq!(tree["projects"], json!(["A"]));
    assert!(!tree.to_string().contains("B-task"));
    for (name, a) in [
        ("tree_list", json!({"sets":["G1"]})),
        ("tree_list", json!({"projects":["B"]})),
        ("history", json!({})),
        ("get", json!({"id":"B-task"})),
        ("get", json!({"id":"missing"})),
    ] {
        assert_eq!(c.ask(name, a), json!({"code":"FORBIDDEN"}), "{name}");
    }
    assert_eq!(c.ask("list_projects", json!({}))["count"], 1);
    assert_eq!(
        c.ask("search", json!({"text":"设备","offset":1}))["first"],
        json!(null)
    );
}
#[test]
fn catalog_is_filtered_and_files_are_addressed_only_by_id() {
    let mut c = Client::demo();
    c.grant(json!(["A"]), json!(["read", "files"]));
    let tools = c.wire(json!({"jsonrpc":"2.0","id":5,"method":"tools/list"}));
    let entries = tools["result"]["tools"].as_array().unwrap();
    assert!(
        entries
            .iter()
            .all(|e| e["inputSchema"]["type"] == "object" && e["name"] != "shift")
    );
    assert!(entries.iter().any(|e| e["name"] == "get_attachment"));
    assert_eq!(
        c.ask("get_attachment", json!({"id":"B-file"})),
        json!({"code":"FORBIDDEN"})
    );
    let file = c.ask("get_attachment", json!({"id":"SHARED","length":2}));
    assert!(file["bytes"].is_string(), "{file}");
    assert!(file.get("path").is_none());
    assert_eq!(
        c.ask("get_attachment", json!({"id":"SHARED","path":"C:/other"}))["code"],
        "INVALID"
    );
}
#[test]
fn complete_schema_has_nine_domains() {
    let mut c = Client::demo();
    c.grant(
        json!(["*"]),
        json!([
            "read",
            "files",
            "calendar",
            "write",
            "baseline",
            "structure",
            "window",
            "maintenance",
            "history"
        ]),
    );
    let tools = c.wire(json!({"jsonrpc":"2.0","id":2,"method":"tools/list"}));
    let items = tools["result"]["tools"].as_array().unwrap();
    let domains: std::collections::HashSet<_> = items
        .iter()
        .map(|e| e["_meta"]["axis/domain"].as_str().unwrap())
        .collect();
    assert_eq!(domains.len(), 9);
    let names: std::collections::HashSet<_> =
        items.iter().map(|e| e["name"].as_str().unwrap()).collect();
    assert_eq!(names.len(), items.len());
    assert!(
        names.contains("shift")
            && names.contains("navigate")
            && names.contains("purge")
            && !names.contains("approve")
    );
}
