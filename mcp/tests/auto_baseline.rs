mod support;
use serde_json::json;
use support::Client;

#[test]
fn schema_exposes_defaults_and_project_snapshot_selection() {
    let mut c = Client::demo();
    c.grant(json!(["B"]), json!(["read", "write", "baseline"]));
    let reply = c.wire(json!({"jsonrpc":"2.0","method":"tools/list","id":1}));
    let mut tools = json!({});
    for tool in reply["result"]["tools"].as_array().unwrap() {
        tools[tool["name"].as_str().unwrap()] = tool.clone();
    }
    for name in ["compare", "snapshot", "supplement", "freeze"] {
        let schema = &tools[name]["inputSchema"];
        assert!(
            !schema["required"]
                .as_array()
                .unwrap()
                .contains(&json!("base")),
            "{name} must work without a base ID"
        );
        assert_eq!(schema["properties"]["base"]["type"], "string");
    }
    for name in ["task_create", "resize"] {
        assert!(
            tools[name]["description"]
                .as_str()
                .unwrap()
                .contains("原始基线")
        );
    }
    let view = &tools["view_read"]["inputSchema"]["properties"];
    assert_eq!(view["compare"]["type"], "boolean");
    assert_eq!(view["bases"]["type"], "object");
    assert_eq!(view["relations"]["type"], "boolean");
    let ops =
        tools["batch"]["inputSchema"]["properties"]["ops"]["items"]["properties"]["op"]["enum"]
            .as_array()
            .unwrap();
    for op in ["task.edit", "task.create", "snapshot"] {
        assert!(ops.contains(&json!(op)));
    }
    for op in ["project.create", "resize", "dependency.set"] {
        assert!(!ops.contains(&json!(op)));
    }
    c.grant(json!(["B"]), json!(["read", "write"]));
    let reply = c.wire(json!({"jsonrpc":"2.0","method":"tools/list","id":2}));
    let batch = reply["result"]["tools"]
        .as_array()
        .unwrap()
        .iter()
        .find(|t| t["name"] == "batch")
        .unwrap();
    assert!(
        !batch["inputSchema"]["properties"]["ops"]["items"]["properties"]["op"]["enum"]
            .as_array()
            .unwrap()
            .contains(&json!("snapshot"))
    );
}

#[test]
fn write_scope_records_first_dates_but_cannot_freeze_or_cross_projects() {
    let mut c = Client::demo();
    c.grant(json!(["B"]), json!(["read", "write"]));
    let args = json!({"parent":"B","name":"交付","start":"2026-12-04","end":"2026-12-06","key":"new","revision":1});
    let made = c.ask("task_create", args.clone());
    assert_eq!(made["revision"], 2, "{made}");
    assert_eq!(c.ask("task_create", args), made);
    let id = &made["id"];
    let first = c.ask("compare", json!({"id":id}));
    assert_eq!(first["delta"], 0);
    assert_eq!(first["baseline"]["origin"], "mcp");
    assert_eq!(c.ask("compare", json!({"id":"T2"}))["code"], "FORBIDDEN");
    assert_eq!(
        c.ask("compare", json!({"id":id,"base":"B0"}))["code"],
        "FORBIDDEN"
    );
    let args = json!({"project":"B","name":"复盘","key":"shot","revision":2});
    assert_eq!(c.ask("snapshot", args.clone())["code"], "FORBIDDEN");
    let resized = c.ask(
        "resize",
        json!({"id":id,"start":"2026-12-04","end":"2026-12-09","key":"resized","revision":2}),
    );
    assert_eq!(resized["revision"], 3, "{resized}");
    c.grant(json!(["B"]), json!(["read", "baseline"]));
    let shot = c.ask(
        "snapshot",
        json!({"project":"B","name":"复盘","key":"review","revision":3}),
    );
    assert!(shot["base"].is_string(), "{shot}");
    let saved = c.ask("compare", json!({"id":id,"base":shot["base"]}));
    assert_eq!(saved["delta"], 0);
    let original = c.ask("compare", json!({"id":id}));
    assert_eq!(original["delta"], 3);
    assert_eq!(original["baseline"], first["baseline"]);
    let list = c.ask(
        "view_read",
        json!({"project":"B","compare":true,"bases":{"B":shot["base"]}}),
    );
    assert_eq!(
        list["versions"]["B"].as_array().map(Vec::len),
        Some(2),
        "{list}"
    );
    assert_eq!(
        list["rows"]
            .as_array()
            .unwrap()
            .iter()
            .find(|r| r["id"] == *id)
            .unwrap()["delta"],
        0
    );
}

#[test]
fn resize_adds_first_dates_to_an_existing_project_baseline() {
    let mut c = Client::demo();
    let id = c.ask(
        "task_create",
        json!({"name":"待排期","parent":"A","revision":1,"key":"create"}),
    )["id"]
        .clone();
    assert!(id.is_string());
    assert!(c.ask("compare", json!({"id":id}))["baseline"].is_null());
    let resized = c.ask(
        "resize",
        json!({"id":id,"start":"2026-12-04","end":"2026-12-09","key":"first","revision":2}),
    );
    assert_eq!(resized["revision"], 3);
    let first = c.ask("compare", json!({"id":id}));
    assert_eq!(first["base"], "B0");
    assert_eq!(first["delta"], 0);
    assert_eq!(
        c.ask(
            "shift",
            json!({"id":id,"days":-2,"key":"shift","revision":3})
        )["revision"],
        4
    );
    assert_eq!(c.ask("compare", json!({"id":id}))["delta"], -2);
}
