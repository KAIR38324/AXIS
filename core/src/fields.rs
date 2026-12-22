use crate::{Fault, Store};
use rusqlite::{OptionalExtension, params};
use serde_json::{Value, json};
use std::collections::HashSet;

fn string(v: &Value) -> Result<&str, Fault> {
    v.as_str()
        .filter(|s| !s.trim().is_empty())
        .ok_or_else(Fault::invalid)
}
fn owner(row: &Value) -> &Value {
    if row["kind"] == "project" {
        &row["id"]
    } else {
        &row["project"]
    }
}
fn load(s: &Store, id: &str) -> Result<Value, Fault> {
    let data: Option<String> =
        s.db.query_row("SELECT data FROM field_defs WHERE id=?", [id], |r| r.get(0))
            .optional()?;
    data.map(|d| serde_json::from_str(&d).map_err(|_| Fault::storage()))
        .unwrap_or(Ok(Value::Null))
}
pub(crate) fn definition(s: &Store, id: &str) -> Result<Value, Fault> {
    let d = load(s, id)?;
    if d.is_null() {
        return Err(Fault::new("NOT_FOUND", "字段不存在"));
    }
    Ok(d)
}
fn project(s: &Store, id: &str) -> Result<(), Fault> {
    let p = s.get(id)?;
    if p["kind"] != "project" || p["deleted"] == true {
        return Err(Fault::invalid());
    }
    Ok(())
}
fn list(s: &Store, a: &Value) -> Result<Value, Fault> {
    let p = string(&a["project"])?;
    project(s, p)?;
    let mut stmt=s.db.prepare("SELECT data FROM field_defs WHERE data->>'project' IS NULL OR data->>'project'=? ORDER BY id")?;
    let mut defs = Vec::new();
    for row in stmt.query_map([p], |r| r.get::<_, String>(0))? {
        let d: Value = serde_json::from_str(&row?).map_err(|_| Fault::storage())?;
        if d["archived"] != true || a["includeArchived"] == true {
            defs.push(d)
        }
    }
    Ok(json!({"fields":defs}))
}
fn options(d: &Value) -> impl Iterator<Item = &Value> {
    d["options"].as_array().into_iter().flatten()
}
fn validate_definition(d: &mut Value, old: &Value) -> Result<(), Fault> {
    string(&d["name"])?;
    if !d["inherit"].is_boolean() {
        return Err(Fault::invalid());
    }
    match string(&d["type"])? {
        "single" | "multi" => {
            let opts = d["options"].as_array_mut().ok_or_else(Fault::invalid)?;
            let mut seen = HashSet::new();
            for o in opts.iter() {
                if !seen.insert(string(&o["id"])?.to_owned()) {
                    return Err(Fault::invalid());
                }
                string(&o["name"])?;
                if !o["color"].is_null() {
                    string(&o["color"])?;
                }
            }
            for o in options(old) {
                if !seen.contains(string(&o["id"])?) {
                    let mut retired = o.clone();
                    retired["archived"] = json!(true);
                    opts.push(retired)
                }
            }
        }
        "text" | "number" | "percent" | "date" | "checkbox" | "link" | "member" | "attachment"
            if d["options"] == json!([]) => {}
        _ => return Err(Fault::invalid()),
    }
    Ok(())
}
pub(crate) fn valid(d: &Value, v: &Value) -> bool {
    let choice = |id: &Value| options(d).any(|o| o["id"] == *id && o["archived"] != true);
    v.is_null()
        || match d["type"].as_str() {
            Some("text") => v.is_string(),
            Some("number") => v.is_number(),
            Some("percent") => v.as_f64().is_some_and(|n| (0.0..=100.0).contains(&n)),
            Some("date") => crate::calendar::date(v).is_ok(),
            Some("checkbox") => v.is_boolean(),
            Some("link") => {
                string(&v["url"]).is_ok() && (v["text"].is_null() || v["text"].is_string())
            }
            Some("member" | "attachment") => string(v).is_ok(),
            Some("single") => choice(v),
            Some("multi") => v.as_array().is_some_and(|ids| {
                let mut seen = HashSet::new();
                ids.iter().all(|id| choice(id) && seen.insert(id))
            }),
            _ => false,
        }
}
fn convert(d: &Value, v: &Value) -> Option<Value> {
    if valid(d, v) {
        return Some(v.clone());
    }
    let n = match d["type"].as_str()? {
        "text" => json!(v.to_string()),
        "percent" | "number" | "checkbox" => serde_json::from_str(v.as_str()?).ok()?,
        "multi" => json!([v]),
        "single" if v.as_array()?.len() == 1 => v[0].clone(),
        _ => return None,
    };
    (!n.is_null() && valid(d, &n)).then_some(n)
}
fn records(s: &Store, id: &str) -> Result<Vec<Value>, Fault> {
    let mut stmt=s.db.prepare("SELECT data FROM objects WHERE EXISTS (SELECT 1 FROM json_each(data,'$.values') WHERE key=?) ORDER BY id")?;
    stmt.query_map([id], |r| r.get::<_, String>(0))?
        .map(|r| serde_json::from_str(&r?).map_err(|_| Fault::storage()))
        .collect()
}
fn schema(s: &Store, op: &str, a: &Value) -> Result<Value, Fault> {
    let mut old = Value::Null;
    let mut d = if op == "field.define" {
        if let Some(p) = a.get("project") {
            project(s, string(p)?)?;
        }
        let id: String =
            s.db.query_row("SELECT lower(hex(randomblob(16)))", [], |r| r.get(0))?;
        json!({"id":id,"name":a["name"],"type":a["type"],"project":a["project"],"inherit":false,"options":[],"archived":false})
    } else {
        old = definition(s, string(&a["field"])?)?;
        if old["archived"] == true {
            return Err(Fault::invalid());
        }
        if let Some(p) = old["project"].as_str() {
            project(s, p)?;
        }
        old.clone()
    };
    for k in a.as_object().ok_or_else(Fault::invalid)?.keys() {
        match (op, k.as_str()) {
            ("field.define", "project" | "type")
            | ("field.edit" | "field.archive" | "field.convert", "field")
            | ("field.convert", "confirm" | "cancel") => (),
            ("field.define" | "field.edit", "name" | "inherit" | "options")
            | ("field.convert", "type" | "options") => d[k] = a[k].clone(),
            _ => return Err(Fault::invalid()),
        }
    }
    if op == "field.convert" {
        string(&a["type"])?;
    }
    if op == "field.archive" {
        d["archived"] = json!(true)
    }
    if op == "field.convert"
        && a.get("options").is_none()
        && !matches!(d["type"].as_str(), Some("single" | "multi"))
    {
        d["options"] = json!([])
    }
    validate_definition(&mut d, &old)?;
    let id = string(&d["id"])?;
    let mut before = vec![];
    let mut after = vec![];
    let mut affected = vec![];
    let mut invalid = vec![];
    if !old.is_null() {
        for mut row in records(s, id)? {
            affected.push(row["id"].clone());
            if op == "field.convert" {
                if let Some(v) = convert(&d, &row["values"][id]) {
                    before.push(row.clone());
                    row["values"][id] = v;
                    after.push(row);
                } else {
                    invalid.push(row["id"].clone());
                }
            }
        }
    }
    let mut result = d.clone();
    result["affected"] = json!(affected);
    result["invalid"] = json!(invalid);
    Ok(
        json!({"before":before,"after":after,"affected":affected,"fieldDelta":{"before":old,"after":d},"result":result}),
    )
}
// Preview is bound to the exact destination definition and workspace revision.
pub(crate) fn preview(
    s: &Store,
    c: &crate::Context,
    a: &Value,
    change: &Value,
) -> Result<Option<Value>, Fault> {
    let key = json!([c.workspace, c.actor, s.revision()?, change["fieldDelta"]]).to_string();
    s.db.execute_batch("CREATE TEMP TABLE IF NOT EXISTS field_preview(token TEXT PRIMARY KEY, request TEXT UNIQUE)")?;
    if let Some(token) = a.get("cancel") {
        if a.get("confirm").is_some()
            || s.db.execute(
                "DELETE FROM field_preview WHERE token=? AND request=?",
                params![string(token)?, key],
            )? != 1
        {
            return Err(Fault::invalid());
        }
        return Ok(Some(json!({"cancelled":true})));
    }
    if let Some(token) = a.get("confirm") {
        if change["result"]["invalid"] != json!([])
            || s.db.execute(
                "DELETE FROM field_preview WHERE token=? AND request=?",
                params![string(token)?, key],
            )? != 1
        {
            return Err(Fault::new("CONFLICT", "请重新预览并处理无法转换的值"));
        }
        return Ok(None);
    }
    let token: String = s.db.query_row(
        "INSERT OR REPLACE INTO field_preview VALUES(hex(randomblob(16)),?) RETURNING token",
        [key],
        |r| r.get(0),
    )?;
    let mut result = change["result"].clone();
    result["preview"] = json!(token);
    Ok(Some(result))
}
pub(crate) fn deltas(change: &Value) -> impl Iterator<Item = &Value> {
    change
        .get("fieldDelta")
        .into_iter()
        .chain(change["fieldDeltas"].as_array().into_iter().flatten())
}
pub(crate) fn stage(s: &Store, delta: &Value) -> Result<(), Fault> {
    let next = &delta["after"];
    let id = string(if next.is_null() {
        &delta["before"]["id"]
    } else {
        &next["id"]
    })?;
    if load(s, id)? != delta["before"] {
        return Err(Fault::new("CONFLICT", "字段定义已更改"));
    }
    if next.is_null() {
        s.db.execute("DELETE FROM field_defs WHERE id=?", [id])?;
    } else {
        s.db.execute(
            "INSERT OR REPLACE INTO field_defs VALUES(?,?)",
            params![id, next.to_string()],
        )?;
    }
    Ok(())
}
fn custom(s: &Store, row: &Value, k: &str) -> Result<Value, Fault> {
    let d = definition(s, k)?;
    if !d["project"].is_null() && d["project"] != *owner(row) {
        return Err(Fault::new("NOT_FOUND", "字段不存在"));
    }
    Ok(d)
}
fn display(d: &Value, k: &str, raw: &Value) -> Value {
    let label = |v: &Value| {
        options(d)
            .find(|o| o["id"] == *v)
            .map_or(v.clone(), |o| o["name"].clone())
    };
    match (k, raw.as_str()) {
        ("priority" | "projectPriority", Some("low")) => json!("低"),
        ("priority" | "projectPriority", Some("medium")) => json!("中"),
        ("priority" | "projectPriority", Some("high")) => json!("高"),
        _ if d["type"] == "multi" && raw.is_array() => {
            Value::Array(raw.as_array().unwrap().iter().map(label).collect())
        }
        _ => label(raw),
    }
}
pub(crate) fn resolve(s: &Store, row: &Value, k: &str) -> Result<Value, Fault> {
    resolve_with_palette(s, row, k, &Value::Null)
}
fn resolve_with_palette(s: &Store, row: &Value, k: &str, colors: &Value) -> Result<Value, Fault> {
    let mut node = row.clone();
    let mut d = Value::Null;
    let mut seen = HashSet::new();
    let builtin = matches!(
        k,
        "priority"
            | "projectPriority"
            | "owner"
            | "manualColor"
            | "status"
            | "project"
            | "progress"
            | "stage"
            | "labels"
    );
    if !builtin {
        d = custom(s, row, k)?;
    }
    if k == "projectPriority" {
        node = s.get(string(owner(row))?)?;
    }
    let raw = loop {
        let val =
            match k {
                "project" => Some(owner(&node).clone()),
                "progress" => {
                    Some(
                        crate::rollup::rollup(s, &json!({"op":"rollup","args":{"id":node["id"]}}))?
                            ["progress"]
                            .clone(),
                    )
                }
                "status" => Some(if node["completed"] == true || node["progress"] == 100 {
                    json!("done")
                } else if node["status"].is_null() {
                    json!("todo")
                } else {
                    node["status"].clone()
                }),
                "stage" => (node["kind"] == "stage").then(|| node["id"].clone()),
                "projectPriority" => node.get("priority").cloned(),
                "labels" => node.get("tags").cloned(),
                _ if builtin => node.get(k).cloned(),
                _ => node["values"].get(k).cloned(),
            };
        if let Some(v) = val {
            break v;
        }
        if node["kind"] == "project" || (!matches!(k, "priority" | "stage") && d["inherit"] != true)
        {
            node = Value::Null;
            break Value::Null;
        }
        let parent = node["parent"].as_str().unwrap_or(string(owner(row))?);
        if !seen.insert(parent.to_owned()) {
            return Err(Fault::invalid());
        }
        node = s.get(parent)?;
        if owner(&node) != owner(row) {
            return Err(Fault::invalid());
        }
    };
    let selected = || {
        options(&d)
            .filter(|o| o["id"] == raw || raw.as_array().is_some_and(|ids| ids.contains(&o["id"])))
    };
    let mapped = |id: &Value| string(colors.get(id.as_str()?)?).ok();
    let rule = if raw.is_array() {
        selected().find_map(|o| mapped(&o["id"]))
    } else {
        mapped(&raw)
    };
    let color = rule.or_else(|| selected().find_map(|o| string(&o["color"]).ok()));
    Ok(
        json!({"field":k,"value":display(&d,k,&raw),"raw":raw,"source":node["id"],"archived":d["archived"]==true,"color":color}),
    )
}
fn set(s: &Store, row: &Value, k: &str, a: &Value) -> Result<Value, Fault> {
    let mut next = row.clone();
    let custom_field = !matches!(k, "priority" | "manualColor" | "owner");
    let d = if custom_field {
        custom(s, row, k)?
    } else {
        Value::Null
    };
    if d["archived"] == true {
        return Err(Fault::invalid());
    }
    let target = if custom_field {
        &mut next["values"]
    } else {
        &mut next
    };
    match (a.get("value"), a.get("inherit")) {
        (None, Some(Value::Bool(true))) if k == "priority" || d["inherit"] == true => {
            if let Some(map) = target.as_object_mut() {
                map.remove(k);
            }
        }
        (Some(v), None) => {
            if !v.is_null()
                && !match k {
                    "priority" => matches!(v.as_str(), Some("low" | "medium" | "high")),
                    "manualColor" | "owner" => string(v).is_ok(),
                    _ => valid(&d, v),
                }
            {
                return Err(Fault::parameter(
                    "value",
                    "须符合该字段的类型与可用选项，请先读取 field_list",
                ));
            }
            target[k] = v.clone();
        }
        _ => return Err(Fault::invalid()),
    }
    let result = resolve(s, &next, k)?;
    Ok(json!({"before":[row],"after":[next],"affected":[row["id"]],"result":result}))
}
pub fn fields(s: &Store, req: &Value) -> Result<Value, Fault> {
    let a = &req["args"];
    let op = string(&req["op"])?;
    match op {
        "field.list" => return list(s, a),
        "field.define" | "field.edit" | "field.convert" | "field.archive" => {
            return schema(s, op, a);
        }
        _ => (),
    }
    let row = s.get(string(&a["id"])?)?;
    if row["deleted"] == true
        || !matches!(
            row["kind"].as_str(),
            Some("project" | "task" | "stage" | "milestone")
        )
    {
        return Err(Fault::invalid());
    }
    let k = string(&a["field"])?;
    match op {
        "value.set" => set(s, &row, k, a),
        "value.get" => resolve(s, &row, k),
        "color.resolve" => {
            let value = resolve_with_palette(s, &row, k, &a["colors"])?;
            let manual = row["manualColor"].is_string();
            let color = if manual {
                &row["manualColor"]
            } else {
                &value["color"]
            };
            Ok(json!({"color":color,"manual":manual,"field":k,"raw":value["raw"]}))
        }
        _ => Err(Fault::invalid()),
    }
}

// An older definition must still describe every surviving value after undo.
// Retired options are legal in stored data, but cannot be assigned again.
pub(crate) fn validate_history(s: &Store, change: &Value) -> Result<(), Fault> {
    let conflict = || Fault::new("CONFLICT", "仍有记录引用字段或选项");
    let mut keys = HashSet::new();
    for delta in deltas(change) {
        for d in [&delta["before"], &delta["after"]] {
            if let Some(id) = d["id"].as_str() {
                keys.insert(id);
            }
        }
    }
    for row in change["after"].as_array().into_iter().flatten() {
        if let Some(values) = row["values"].as_object() {
            keys.extend(values.keys().map(String::as_str));
        }
    }
    for key in keys {
        let mut d = load(s, key)?;
        if let Some(opts) = d.get_mut("options").and_then(Value::as_array_mut) {
            for o in opts {
                o["archived"] = json!(false)
            }
        }
        for row in records(s, key)? {
            if d.is_null() || !valid(&d, &row["values"][key]) {
                return Err(conflict());
            }
        }
    }
    Ok(())
}
