mod support;
use serde_json::{Value, json};
use support::Client;

fn siblings(c: &mut Client, parent: &str) -> Vec<String> {
    c.ask("tree_list", json!({}))["rows"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|r| r["parent"] == parent)
        .map(|r| r["id"].as_str().unwrap().to_owned())
        .collect()
}
#[test]
fn positioning_matches_desktop_and_preserves_binding() {
    let mut c = Client::demo();
    let a = json!({"id":"MB","parent":"P","before":"T2","key":"b","revision":1});
    let r = c.ask("tree_move", a.clone());
    assert_eq!(r["revision"], 2, "{r}");
    assert_eq!(siblings(&mut c, "P"), ["MB", "T2", "DONE", "D2", "MF"]);
    assert_eq!(c.ask("tree_move", a), r);
    let r=c.ask("batch",json!({"ops":[{"op":"tree.move","id":"DONE","parent":"P","index":0},{"op":"tree.move","id":"MB","parent":"P","after":"MF"}],"key":"a","revision":2}));
    assert_eq!(r["revision"], 3, "{r}");
    assert_eq!(siblings(&mut c, "P"), ["DONE", "T2", "D2", "MF", "MB"]);
    assert_eq!(c.ask("get", json!({"id":"MB"}))["bind"], "T2");
    assert_eq!(
        c.ask(
            "tree_move",
            json!({"id":"MB","parent":"P","beforeId":"DONE","key":"gui","revision":3})
        )["revision"],
        4
    );
    assert_eq!(siblings(&mut c, "P")[0], "MB");
}
#[test]
fn invalid_positions_are_specific_and_atomic() {
    let mut c = Client::demo();
    let before = siblings(&mut c, "P");
    for (position, path) in [
        (json!({"before":"T2","index":0}), "index"),
        (json!({"after":"D3"}), "after"),
        (json!({"before":"MB"}), "before"),
        (json!({"index":99}), "index"),
        (json!({"befroe":"T2"}), "befroe"),
    ] {
        let mut op = json!({"op":"tree.move","id":"MB","parent":"P"});
        op.as_object_mut()
            .unwrap()
            .extend(position.as_object().unwrap().clone());
        let r=c.ask("batch",json!({"ops":[{"op":"tree.move","id":"DONE","parent":"P","index":0},op],"key":"err","revision":1}));
        assert_eq!(r["code"], "INVALID", "{r}");
        assert_eq!(r["field"], format!("ops[1].{path}"), "{r}");
        assert_eq!(c.store.revision().unwrap(), 1);
        assert_eq!(siblings(&mut c, "P"), before);
    }
}
#[test]
fn tools_describe_real_inputs() {
    let mut c = Client::demo();
    c.grant(
        json!(["*"]),
        json!([
            "read",
            "write",
            "calendar",
            "structure",
            "baseline",
            "files",
            "history",
            "maintenance",
            "window"
        ]),
    );
    let result = c.wire(json!({"id":1,"jsonrpc":"2.0","method":"tools/list"}));
    let mut p = json!({});
    for t in result["result"]["tools"].as_array().unwrap() {
        let fields = &t["inputSchema"]["properties"];
        for (k, f) in fields.as_object().unwrap() {
            assert!(
                f != &json!({}) && f.get("items") != Some(&json!({})),
                "{} {k}",
                t["name"]
            );
        }
        p[t["name"].as_str().unwrap()] = fields.clone();
    }
    assert_eq!(
        p["task_create"]["status"]["enum"],
        json!(["todo", "doing", "paused"])
    );
    assert_eq!(p["tree_move"]["index"]["minimum"], 0);
    assert_eq!(p["task_create"]["progress"]["maximum"], 100);
    assert_eq!(p["daily_check"]["checked"]["type"], "boolean");
    assert_eq!(
        p["document_save"]["blocks"]["items"]["properties"]["type"]["enum"]
            .as_array()
            .unwrap()
            .len(),
        16
    );
    assert_eq!(
        p["batch"]["ops"]["items"]["properties"]["before"]["type"],
        "string"
    );
}
#[test]
fn actionable_errors_and_valid_eight_blocks() {
    let mut c = Client::demo();
    for (name, args, field) in [
        (
            "task_create",
            json!({"name":"X","parent":"P","status":"done"}),
            "status",
        ),
        ("task_edit", json!({"id":"T2","owner":4}), "owner"),
        (
            "document_save",
            json!({"id":"T2","blocks":[{"type":"paragraph","children":[{"type":"checkbox","checked":"secret"}]}]}),
            "blocks[0].children[0].checked",
        ),
        (
            "document_save",
            json!({"id":"T2","blocks":[{"type":"mention"}]}),
            "blocks[0].target",
        ),
        (
            "task_create",
            json!({"name":"X","parent":"P","start":"2026-01-01"}),
            "end",
        ),
        (
            "task_create",
            json!({"name":"X","parent":"P","start":"2026-02-30","end":"2026-03-02"}),
            "start",
        ),
        (
            "task_create",
            json!({"name":"X","parent":"P","revision":"wrong"}),
            "revision",
        ),
    ] {
        let mut args = args;
        args["key"] = json!("k");
        if args.get("revision").is_none() {
            args["revision"] = json!(1)
        }
        let r = c.ask(name, args);
        assert_eq!(r["code"], "INVALID", "{r}");
        assert_eq!(r["field"], field, "{r}");
        assert!(
            r["expected"].is_string()
                && r["message"].is_string()
                && !r.to_string().contains("secret")
        );
    }
    let blocks = vec![json!({"type":"checkbox","checked":false,"text":"ok"}); 8];
    let r = c.ask(
        "document_save",
        json!({"key":"k","revision":1,"id":"T2","blocks":blocks}),
    );
    assert_eq!(r["revision"], 2, "{r}");
    let r = c.ask(
        "task_edit",
        json!({"key":"stale","revision":1,"id":"T2","status":"doing"}),
    );
    assert_eq!(r["code"], "CONFLICT");
    assert_eq!(r["field"], "revision");
    assert_eq!(r["currentRevision"], 2);
}

#[test]
fn desktop_and_mcp_show_same_order_on_stage_and_task_moves() {
    let mut c = Client::demo();
    for (rev, op, args) in [
        (1, "stage_create", json!({"name":"first","project":"A"})),
        (2, "stage_create", json!({"name":"second","project":"A"})),
    ] {
        let mut args = args;
        args["key"] = json!(format!("{rev}"));
        args["revision"] = json!(rev);
        let result = c.ask(op, args);
        assert_eq!(result["revision"], rev + 1, "{result}");
    }
    let stages: Vec<Value> = c.ask("tree_list", json!({}))["rows"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|r| r["kind"] == "stage")
        .map(|r| r["id"].clone())
        .collect();
    let [first, second] = stages.as_slice() else {
        panic!("{stages:?}")
    };
    for (i, fields) in [
        json!({"id":second,"parent":"A","before":first}),
        json!({"id":"DONE","parent":second}),
        json!({"id":"MF","parent":second,"after":"DONE"}),
    ]
    .into_iter()
    .enumerate()
    {
        let mut a = fields;
        a["key"] = json!(format!("move{i}"));
        a["revision"] = json!(3 + i);
        let r = c.ask("tree_move", a);
        assert_eq!(r["revision"], 4 + i, "{r}");
    }
    let args =
        json!({"project":"A","kind":"gantt","portfolio":true,"compare":true,"relations":true});
    let gui = c.local("view.read", args.clone());
    let remote = c.ask("view_read", args);
    assert!(remote["totals"]["A"].is_object(), "{remote}");
    let ids = |v: &Value| {
        v["rows"]
            .as_array()
            .unwrap()
            .iter()
            .map(|r| r["id"].clone())
            .collect::<Vec<_>>()
    };
    assert_eq!(ids(&gui), ids(&remote));
    let list = ids(&remote);
    let i = list.iter().position(|id| id == second).unwrap();
    assert_eq!(
        &list[i..i + 4],
        &[second.clone(), json!("DONE"), json!("MF"), first.clone()]
    );
}
#[test]
fn explicit_completion_date_and_day_check() {
    let mut c = Client::demo();
    let r = c.ask(
        "complete",
        json!({"id":"T2","date":"2026-12-05","key":"done","revision":1}),
    );
    assert_eq!(r["actualEnd"], "2026-12-05", "{r}");
    let r = c.ask(
        "task_edit",
        json!({"id":"T2","status":"paused","key":"edit","revision":2}),
    );
    assert_eq!(r["field"], "status", "{r}");
    for rev in 2..4 {
        let r=c.ask("daily_check",json!({"id":"E","date":"2026-12-21","checked":true,"key":format!("check-{rev}"),"revision":rev}));
        assert_eq!(r["revision"], rev + 1, "{r}");
    }
    let row = c.ask("get", json!({"id":"E"}));
    assert_eq!(row["checks"]["2026-12-21"], true);
}
#[test]
fn nested_schema_and_auth_errors() {
    let mut c = Client::demo();
    for (op, a, field) in [
        (
            "batch",
            json!({"ops":[{"op":"task.edit","id":"DONE","progress":101}]}),
            "ops[0].progress",
        ),
        (
            "block_set",
            json!({"id":"E","date":"2026-12-21","slots":[["10:00","09:00"]]}),
            "slots[0][1]",
        ),
        (
            "outline_save",
            json!({"date":"2026-12-21","project":"A","rows":[{"id":"u","text":"x","depth":2,"kind":"note"}]}),
            "rows[0].depth",
        ),
        ("tree_move", json!({"id":"E","parent":"MB"}), "parent"),
        (
            "task_create",
            json!({"name":"item","parent":"A","priority":"urgent"}),
            "priority",
        ),
    ] {
        let mut args = a;
        args["key"] = json!("key");
        args["revision"] = json!(1);
        let r = c.ask(op, args);
        assert_eq!(r["field"], field, "{r}");
    }
    assert_eq!(
        c.ask(
            "tree_move",
            json!({"id":"B-task","parent":"A","key":"k","revision":1})
        ),
        json!({"code":"FORBIDDEN"})
    );
    assert_eq!(c.store.revision().unwrap(), 1);
}

#[test]
fn template_names_are_not_ignored() {
    let mut c = Client::demo();
    c.grant(json!(["*"]), json!(["read", "write", "structure"]));
    let save = c.ask(
        "template_save",
        json!({"source":"T2","name":"Reusable","key":"s","revision":1}),
    );
    assert_eq!(save["revision"], 2, "{save}");
    let list = c.ask("template_list", json!({}));
    assert_eq!(list["items"][0]["name"], "Reusable", "{list}");
    let applied = c.ask(
        "template_apply",
        json!({"id":save["id"],"target":"A","name":"Copy","key":"a","revision":2}),
    );
    assert_eq!(applied["revision"], 3, "{applied}");
    let copy = c.ask("get", json!({"id":applied["newId"]}));
    assert_eq!(copy["name"], "Copy");
    assert_eq!(c.ask("get", json!({"id":"T2"}))["name"], "设备选型");
}
#[test]
fn declared_input_sets_match_the_guide() {
    let mut c = Client::demo();
    c.grant(
        json!(["*"]),
        json!([
            "read",
            "write",
            "calendar",
            "structure",
            "baseline",
            "files",
            "history",
            "maintenance",
            "window"
        ]),
    );
    let result = c.wire(json!({"id":1,"jsonrpc":"2.0","method":"tools/list"}));
    let guide = include_str!("../../docs/evidence/mcp-coverage.md");
    let tools = result["result"]["tools"].as_array().unwrap();
    assert_eq!(tools.len(), 96);
    for tool in tools {
        let name = tool["name"].as_str().unwrap();
        let row = guide
            .lines()
            .find(|line| {
                line.split('|')
                    .nth(2)
                    .is_some_and(|n| n.trim() == format!("`{name}`"))
            })
            .unwrap();
        let spec = &tool["inputSchema"];
        let mut declared: Vec<_> = row
            .split('|')
            .nth(4)
            .unwrap()
            .split_whitespace()
            .filter(|k| *k != "—")
            .map(str::to_owned)
            .collect();
        let mut actual: Vec<_> = spec["properties"]
            .as_object()
            .unwrap()
            .keys()
            .filter(|k| !matches!(k.as_str(), "key" | "revision" | "reason"))
            .map(|k| {
                if spec["required"].as_array().unwrap().contains(&json!(k)) {
                    k.clone()
                } else {
                    format!("?{k}")
                }
            })
            .collect();
        declared.sort();
        actual.sort();
        assert_eq!(declared, actual, "{name}");
    }
}
