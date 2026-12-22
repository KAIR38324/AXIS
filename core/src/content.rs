use crate::{Context, Fault, Store, fields};
use rusqlite::params;
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};

pub(crate) fn command(s: &Store, c: &Context, req: &Value) -> Result<Value, Fault> {
    let mut cmd = req.clone();
    cmd["allowed"] = json!(c.projects);
    cmd["now"] = json!(c.now);
    content(s, &cmd)
}
fn string(v: &Value) -> Result<&str, Fault> {
    v.as_str()
        .filter(|x| !x.trim().is_empty())
        .ok_or_else(Fault::invalid)
}
fn owner(row: &Value) -> &Value {
    if row["kind"] == "project" {
        &row["id"]
    } else {
        &row["project"]
    }
}
type Rows = BTreeMap<String, Value>;

// Filter before decoding documents. Resolve references against this same snapshot.
fn visible(s: &Store, allowed: &Value, ids: Option<Value>) -> Result<Rows, Fault> {
    let filter = if ids.is_some() {
        "AND id IN (SELECT value FROM json_each(?2))"
    } else {
        ""
    };
    let mut stmt = s.db.prepare(&format!(
        "SELECT id,data FROM objects
        WHERE data->>'kind' IN ('project','task','stage','milestone')
        AND ('*' IN (SELECT value FROM json_each(?1))
        OR (CASE WHEN data->>'kind'='project' THEN id ELSE data->>'project' END)
        IN (SELECT value FROM json_each(?1))) {filter}"
    ))?;
    let mut rows = Rows::new();
    let mut args = vec![allowed.to_string()];
    if let Some(ids) = ids {
        args.push(ids.to_string());
    }
    let mut iter = stmt.query(rusqlite::params_from_iter(args))?;
    while let Some(row) = iter.next()? {
        rows.insert(
            row.get(0)?,
            serde_json::from_str(&row.get::<_, String>(1)?).map_err(|_| Fault::storage())?,
        );
    }
    Ok(rows)
}
fn scope<'a>(rows: &'a Rows, mut row: &'a Value) -> Result<&'static str, Fault> {
    if row["deleted"] == true {
        return Ok("trash");
    }
    for _ in 0..=rows.len() {
        if row["archived"] == true {
            return Ok("archived");
        }
        if row["kind"] == "project" {
            return Ok("active");
        }
        let parent = row
            .get("parent")
            .filter(|v| v.is_string())
            .unwrap_or(owner(row));
        let Some(next) = rows.get(string(parent)?) else {
            return Err(Fault::invalid());
        };
        row = next;
    }
    Err(Fault::invalid())
}

pub(crate) fn visit(
    v: &Value,
    f: &mut impl FnMut(&Value) -> Result<(), Fault>,
) -> Result<(), Fault> {
    f(v)?;
    match v {
        Value::Array(a) => {
            for item in a {
                visit(item, f)?
            }
        }
        Value::Object(o) => {
            for item in o.values() {
                visit(item, f)?
            }
        }
        _ => {}
    }
    Ok(())
}
fn mentions(blocks: &Value) -> Result<BTreeSet<String>, Fault> {
    let mut targets = BTreeSet::new();
    visit(blocks, &mut |b| {
        if b["type"] == "mention" {
            targets.insert(string(&b["target"])?.to_owned());
        }
        Ok(())
    })?;
    Ok(targets)
}

pub const BLOCK_TYPES: &[&str] = &[
    "heading",
    "paragraph",
    "list",
    "item",
    "image",
    "table",
    "row",
    "cell",
    "quote",
    "code",
    "divider",
    "text",
    "checkbox",
    "mention",
    "attachment",
    "link",
];

fn validate_block(b: &Value, path: &str, top: bool) -> Result<(), Fault> {
    if top || b.get("type").is_some() {
        let kind = b["type"]
            .as_str()
            .filter(|k| BLOCK_TYPES.contains(k))
            .ok_or_else(|| {
                Fault::parameter(format!("{path}.type"), "需使用 document_save 声明的块类型")
            })?;
        match kind {
            "checkbox" if !b["checked"].is_boolean() => {
                return Err(Fault::parameter(
                    format!("{path}.checked"),
                    "布尔值 true 或 false",
                ));
            }
            "mention" | "attachment" | "link" => {
                let key = if kind == "link" { "url" } else { "target" };
                string(&b[key])
                    .map_err(|_| Fault::parameter(format!("{path}.{key}"), "非空字符串"))?;
            }
            _ => {}
        }
    }
    match b {
        Value::Array(items) => {
            for (i, item) in items.iter().enumerate() {
                validate_block(item, &format!("{path}[{i}]"), false)?;
            }
        }
        Value::Object(obj) => {
            for (key, child) in obj {
                if child.is_object() || child.is_array() {
                    let key = if matches!(
                        key.as_str(),
                        "children"
                            | "content"
                            | "items"
                            | "blocks"
                            | "rows"
                            | "cells"
                            | "marks"
                            | "data"
                    ) {
                        key
                    } else {
                        "*"
                    };
                    validate_block(child, &format!("{path}.{key}"), false)?;
                }
            }
        }
        _ => {}
    }
    Ok(())
}
fn document(a: &Value) -> Result<Value, Fault> {
    if a.get("version").is_some_and(|v| v != 1) {
        return Err(Fault::parameter("version", "文档版本应为 1"));
    }
    let blocks = a["blocks"]
        .as_array()
        .ok_or_else(|| Fault::parameter("blocks", "文档块数组"))?;
    for (i, b) in blocks.iter().enumerate() {
        validate_block(b, &format!("blocks[{i}]"), true)?;
    }
    Ok(json!({"version":1,"blocks":blocks}))
}

pub fn content(s: &Store, req: &Value) -> Result<Value, Fault> {
    let a = &req["args"];
    let allowed = &req["allowed"];

    let op = string(&req["op"])?;
    if op == "search" {
        return search(s, &visible(s, allowed, None)?, a);
    }
    let id = string(&a["id"])?;
    let rows = visible(s, allowed, (op != "reference.list").then(|| json!([id])))?;
    let full = allowed
        .as_array()
        .is_some_and(|x| x.iter().any(|p| p == "*"));
    let row = rows.get(id).ok_or_else(|| {
        if full {
            Fault::new("NOT_FOUND", "对象不存在")
        } else {
            Fault::new("FORBIDDEN", "没有访问权限")
        }
    })?;
    let mut next = row.clone();
    match op {
        "reference.list" => {
            let mut from = Vec::new();
            for (source, r) in &rows {
                if r["deleted"] != true && mentions(&r["document"]["blocks"])?.contains(id) {
                    from.push(source)
                }
            }
            return Ok(json!({"from":from}));
        }
        "document.get" => {
            let mut doc = row
                .get("document")
                .cloned()
                .unwrap_or_else(|| json!({"version":1,"blocks":[]}));
            let mut refs = Vec::new();
            let targets = mentions(&doc["blocks"])?;
            let resolved = visible(s, allowed, Some(json!(targets)))?;
            for target in targets {
                let mut info = json!({"target":target,"reconnect":true});
                if let Some(r) = resolved.get(&target).filter(|r| r["deleted"] != true) {
                    info = json!({"target":target,"name":r["name"],"project":owner(r),"reconnect":false});
                }
                refs.push(info)
            }
            doc["references"] = json!(refs);
            // Derived only on read. Blocks remain the single editable representation.
            let mut text = Vec::new();
            visit(&doc["blocks"], &mut |block| {
                if let Some(part) = block["text"].as_str() {
                    text.push(part.to_owned());
                }
                Ok(())
            })?;
            doc["text"] = json!(text.join("\n"));
            doc["logs"] = row.get("logs").cloned().unwrap_or_else(|| json!([]));
            return Ok(doc);
        }
        _ if row["deleted"] == true => return Err(Fault::invalid()),
        "document.save" => {
            let doc = document(a)?;
            let existing = mentions(&row["document"]["blocks"])?;
            if !full {
                let targets = mentions(&doc["blocks"])?;
                let added: Vec<_> = targets.difference(&existing).collect();
                if !added.is_empty()
                    && visible(s, allowed, Some(json!(added)))?.len() != added.len()
                {
                    return Err(Fault::new("FORBIDDEN", "没有访问权限"));
                }
            }
            next["document"] = doc;
        }
        "log.append" => {
            let kind = a.get("kind").map(string).transpose()?.unwrap_or("work");
            if !matches!(kind, "work" | "note" | "progress") {
                return Err(Fault::invalid());
            }
            let entry = json!({"kind":kind,"text":string(&a["text"])?,"at":string(&req["now"])?});
            if next["logs"].is_null() {
                next["logs"] = json!([])
            }
            next["logs"]
                .as_array_mut()
                .ok_or_else(Fault::storage)?
                .push(entry);
        }
        _ => return Err(Fault::invalid()),
    }
    Ok(json!({"before":[row],"after":[next],"affected":[id],"result":{"id":id}}))
}

fn matches_text(value: &Value, text: &str) -> bool {
    match value {
        Value::Array(v) => v.iter().any(|v| matches_text(v, text)),
        Value::Object(o) => o.iter().any(|(k, v)| {
            !matches!(k.as_str(), "type" | "target" | "checked") && matches_text(v, text)
        }),
        Value::String(v) => v.to_lowercase().contains(text),
        Value::Null => false,
        _ => value.to_string().contains(text),
    }
}
fn search(s: &Store, rows: &Rows, a: &Value) -> Result<Value, Fault> {
    let range = a.get("scope").map(string).transpose()?.unwrap_or("active");
    let browse = a["browse"] == true && matches!(range, "archived" | "trash");
    let text = if browse {
        String::new()
    } else {
        string(&a["text"])?.trim().to_lowercase()
    };
    if !matches!(range, "active" | "archived" | "trash") {
        return Err(Fault::invalid());
    }
    let mut stmt=s.db.prepare("SELECT id FROM field_defs WHERE data->>'project' IS NULL OR data->>'project'=? ORDER BY id")?;
    let mut hits = Vec::new();
    for (id, r) in rows {
        if scope(rows, r)? != range || a.get("project").is_some_and(|p| p != owner(r)) {
            continue;
        }
        let mut root = r;
        if range == "archived" {
            while root["archived"] != true {
                let parent = root
                    .get("parent")
                    .filter(|v| v.is_string())
                    .unwrap_or(owner(root));
                root = rows.get(string(parent)?).ok_or_else(Fault::invalid)?;
            }
        }
        let action_id = root["trashRoot"].as_str().unwrap_or(string(&root["id"])?);
        if browse {
            if action_id == id {
                hits.push(
                    json!({"id":id,"root":id,"name":r["name"],"project":owner(r),"locations":[]}),
                );
            }
            continue;
        }
        let mut locations = Vec::new();
        for key in [
            "id", "name", "start", "end", "minutes", "progress", "notes", "note",
        ] {
            if matches_text(&r[key], &text) {
                locations.push(json!({"kind":key}))
            }
        }
        for (i, b) in r["document"]["blocks"]
            .as_array()
            .into_iter()
            .flatten()
            .enumerate()
        {
            if matches_text(b, &text) {
                locations.push(json!({"kind":"block","index":i}))
            }
        }
        for (i, l) in r["logs"].as_array().into_iter().flatten().enumerate() {
            if matches_text(&l["text"], &text) {
                locations.push(json!({"kind":l["kind"],"index":i}))
            }
        }
        let mut keys = stmt
            .query_map(params![string(owner(r))?], |row| row.get::<_, String>(0))?
            .collect::<Result<Vec<_>, _>>()?;
        keys.extend(["priority", "owner", "status", "labels", "manualColor"].map(str::to_string));
        for k in keys {
            let value = fields::resolve(s, r, &k)?;
            if matches_text(&value["raw"], &text) || matches_text(&value["value"], &text) {
                locations.push(json!({"kind":"field","field":k}))
            }
        }
        if !locations.is_empty() {
            let mut hit =
                json!({"id":id,"name":r["name"],"project":owner(r),"locations":locations});
            if range != "active" {
                hit["root"] = json!(action_id)
            }
            hits.push(hit)
        }
    }
    hits.sort_by_key(|hit| {
        if hit["id"].as_str().unwrap().to_lowercase() == text {
            0
        } else if matches_text(&hit["name"], &text) {
            1
        } else {
            2
        }
    });
    Ok(json!({"first":hits.first().map(|v|&v["id"]),"hits":hits}))
}
