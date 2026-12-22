use super::{
    Context, Fault, Store, Value,
    catalog::{all, has},
    denied, execute, invalid, json,
};
use base64::{Engine, engine::general_purpose::STANDARD};

fn integer(v: &Value, k: &str, default: u64) -> Result<u64, Fault> {
    v.get(k)
        .map_or(Ok(default), |n| n.as_u64().ok_or_else(invalid))
}
fn page(data: &mut Value, key: &str, args: &Value) -> Result<(), Fault> {
    let start = integer(args, "offset", 0)? as usize;
    let limit = integer(args, "limit", 100)?.clamp(1, 500) as usize;
    if let Some(items) = data[key].as_array_mut() {
        let count = items.len();
        let end = start.saturating_add(limit).min(count);
        *items = items[start.min(count)..end].to_vec();
        data["count"] = json!(count);
        if end < count {
            data["nextOffset"] = json!(end)
        }
    }
    Ok(())
}
fn view_permitted(c: &Context, v: &Value) -> bool {
    match v["kind"].as_str() {
        Some("day") => has(c, "calendar"),
        Some("history") => has(c, "history") && all(c),
        _ => true,
    }
}
// Raw history drafts, file-system fields and local preview tokens never leave the host.
pub fn clean(v: &mut Value, c: &Context) {
    match v {
        Value::Object(map) => {
            map.retain(|k, _| {
                !matches!(
                    k.as_str(),
                    "path"
                        | "location"
                        | "identity"
                        | "workspace"
                        | "draft"
                        | "token"
                        | "key"
                        | "link_locations"
                )
            });
            if !has(c, "calendar") {
                for key in [
                    "actual",
                    "actuals",
                    "manual",
                    "reserved",
                    "slots",
                    "blocksByDate",
                    "allocations",
                    "locks",
                    "timeEntries",
                ] {
                    map.remove(key);
                }
            }
            for val in map.values_mut() {
                clean(val, c)
            }
        }
        Value::Array(a) => {
            for val in a {
                clean(val, c)
            }
        }
        _ => (),
    }
}
pub fn query(s: &mut Store, c: &Context, op: &str, mut args: Value) -> Result<Value, Fault> {
    let mut data = match op {
        "get_attachment" => {
            let id = args["id"].as_str().ok_or_else(invalid)?;
            let offset = integer(&args, "offset", 0)?;
            let size = integer(&args, "length", 262144)?;
            if !(1..=1048576).contains(&size) {
                return Err(invalid());
            }
            let (bytes, total) =
                axis_core::attachments::read_chunk(s, c, id, offset, size as usize)?;
            json!({"id":id,"bytes":STANDARD.encode(&bytes),"size":total,"offset":offset,"nextOffset":offset+bytes.len() as u64})
        }
        "list_projects" if !all(c) => {
            let mut projects = vec![];
            for id in &c.projects {
                let row = execute(s, c, json!({"op":"get","args":{"id":id}}));
                if row["kind"] == "project" && row["deleted"] != true && row["archived"] != true {
                    projects.push(json!({"id":id,"name":row["name"],"priority":row["priority"],"icon":row["icon"]}));
                }
            }
            json!({"projects":projects})
        }
        _ => {
            let command = match op {
                "list_projects" => {
                    args = json!({"catalog":true});
                    "tree.list"
                }
                "get_project" => "get",
                "tree.list" => {
                    if args.get("catalog").is_some() {
                        return Err(denied());
                    }
                    if !all(c) {
                        if args.get("sets").is_some() {
                            return Err(denied());
                        }
                        if args.get("projects").is_none() {
                            args["projects"] = json!(c.projects)
                        }
                    }
                    op
                }
                _ => op,
            };
            let mut value = execute(s, c, json!({"op":command,"args":args}));
            if let Some(code) = value["code"].as_str() {
                if code == "FORBIDDEN" || (!all(c) && code == "NOT_FOUND") {
                    return Err(denied());
                }
                clean(&mut value, c);
                return Ok(value);
            }
            if op == "get_project" && value["kind"] != "project" {
                return Err(denied());
            }
            if op == "get"
                && !matches!(
                    value["kind"].as_str(),
                    Some("task" | "project" | "milestone" | "stage" | "group")
                )
            {
                return Err(denied());
            }
            if op == "view.read" && !view_permitted(c, &value["config"]) {
                return Err(denied());
            }
            if op == "view.list"
                && let Some(views) = value["views"].as_array_mut()
            {
                views.retain(|v| view_permitted(c, v))
            }
            value
        }
    };
    match op {
        "list_projects" => data["count"] = json!(data["projects"].as_array().map(Vec::len)),
        "search" => {
            page(&mut data, "hits", &args)?;
            data["first"] = data["hits"][0]["id"].clone();
        }
        "tree.list" => page(&mut data, "rows", &args)?,
        "history" => page(&mut data, "events", &args)?,
        _ => (),
    }
    finish(s, c, op, data)
}

fn finish(s: &Store, c: &Context, op: &str, mut data: Value) -> Result<Value, Fault> {
    clean(&mut data, c);
    if !data.is_object() {
        data = json!({"value":data})
    }
    // A later revision would let a stale group replacement pass the write check.
    // These commands already captured the revision inside their read transaction.
    if !matches!(op, "agenda" | "outline.get" | "trash.preview") {
        data["revision"] = json!(s.revision()?);
    }
    Ok(data)
}

#[test]
fn calendar_snapshots_keep_the_version_that_was_read() {
    let dir = tempfile::tempdir().unwrap();
    let mut s = Store::open(dir.path()).unwrap();
    let c = Context {
        actor: "reader".into(),
        workspace: "test".into(),
        origin: "mcp".into(),
        now: "2026-12-21T08:00:00+08:00".into(),
        scopes: vec!["read".into(), "calendar".into(), "write".into()],
        projects: vec!["*".into()],
    };
    let snapshots = ["agenda", "outline.get"].map(|op| {
        let data = execute(&mut s, &c, json!({"op":op,"args":{"date":"2026-12-21"}}));
        assert_eq!(data["revision"], 1, "{data}");
        (op, data)
    });
    let saved = execute(
        &mut s,
        &c,
        json!({"op":"outline.save","key":"later","revision":1,
        "args":{"date":"2026-12-21","project":"","rows":[{"id":"n","text":"new","kind":"note","depth":0}]}}),
    );
    assert_eq!(saved["revision"], 2, "{saved}");
    for (op, data) in snapshots {
        assert_eq!(finish(&s, &c, op, data).unwrap()["revision"], 1, "{op}");
    }
}
