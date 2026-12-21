use crate::{Context, Fault, Store, commit};
use rusqlite::{OptionalExtension, params};
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};

fn conflict() -> Fault {
    Fault::new("CONFLICT", "操作已失效或相关字段发生变化")
}
fn read_event(s: &Store, id: &str) -> Result<Value, Fault> {
    let raw: String =
        s.db.query_row(
            "SELECT data FROM events WHERE op_id=? AND data!='null'",
            [id],
            |r| r.get(0),
        )
        .optional()?
        .ok_or_else(conflict)?;
    serde_json::from_str(&raw).map_err(|_| Fault::storage())
}
fn target(s: &Store, req: &Value) -> Result<(String, Value), Fault> {
    let id = req["args"]["opId"].as_str().ok_or_else(Fault::invalid)?;
    let event = read_event(s, id)?;
    if let Some(root) = event["draft"]["target"].as_str() {
        Ok((root.to_owned(), read_event(s, root)?))
    } else {
        Ok((id.to_owned(), event))
    }
}
pub(crate) fn authorize_target(s: &Store, c: &Context, req: &Value) -> Result<(), Fault> {
    let (_, e) = target(s, req).map_err(|err| {
        if commit::require_all(c).is_err() {
            Fault::new("FORBIDDEN", "没有访问权限")
        } else {
            err
        }
    })?;
    // Restored history stays readable, but it belongs to a retired workspace.
    if e["workspace"] != c.workspace {
        return Err(Fault::new("IRREVERSIBLE", "不能跨工作区撤销或重做"));
    }
    commit::check_impact(c, &e["draft"])?;
    if c.origin == "mcp" {
        let required = match e["op"].as_str().unwrap_or_default() {
            "field.define" | "field.edit" | "field.convert" | "field.archive" | "template.save"
            | "template.apply" => Some("structure"),
            "attachment.add" | "attachment.remove" | "attachment.relink" => Some("files"),
            "override" | "calendar.set" | "allocate" | "lock" | "unlock" | "block.set"
            | "block.remove" | "daily.check" | "actual.add" | "actual.correct" | "timer.start"
            | "timer.stop" => Some("calendar"),
            _ => None,
        };
        if required.is_some_and(|scope| !c.scopes.iter().any(|s| s == scope || s == "*")) {
            return Err(Fault::new("FORBIDDEN", "没有操作权限"));
        }
    }
    for id in e["draft"]["affected"]
        .as_array()
        .ok_or_else(Fault::storage)?
    {
        if let Ok(node) = s.get(id.as_str().ok_or_else(Fault::storage)?) {
            commit::check_object(c, &node)?;
        }
    }
    Ok(())
}
fn list(s: &Store) -> Result<Value, Fault> {
    let mut stmt = s.db.prepare(
        "SELECT revision,op_id,data FROM events
         WHERE data!='null' AND data->>'op'!='history.clear' ORDER BY revision DESC",
    )?;
    let mut rows = stmt.query([])?;
    let mut events = Vec::new();
    while let Some(row) = rows.next()? {
        let mut e: Value =
            serde_json::from_str(&row.get::<_, String>(2)?).map_err(|_| Fault::storage())?;
        e["revision"] = json!(row.get::<_, i64>(0)?);
        e["opId"] = json!(row.get::<_, String>(1)?);
        e.as_object_mut().ok_or_else(Fault::storage)?.remove("key");
        events.push(e);
    }
    Ok(json!({"events":events,"count":events.len()}))
}

// Only this open UI session may confirm its most recent preview.
pub(crate) fn preview(s: &Store, c: &Context) -> Result<Value, Fault> {
    let mut p = list(s)?;
    s.db.execute_batch(
        "CREATE TEMP TABLE IF NOT EXISTS clear_preview(token,actor,workspace,rev,issued,assets);
 DELETE FROM clear_preview;",
    )?;
    let rev = s.revision()?;
    let plan = crate::attachments::clear_plan(s)?;
    p["detachedFiles"] = json!(
        plan.as_object()
            .ok_or_else(Fault::storage)?
            .keys()
            .collect::<Vec<_>>()
    );
    let token: String = s.db.query_row(
        "INSERT INTO clear_preview VALUES(hex(randomblob(16)),?,?,?,unixepoch(?),?) RETURNING token",
        params![c.actor, c.workspace, rev, c.now,plan.to_string()],
        |r| r.get(0),
    )?;
    p["token"] = json!(token);
    p["revision"] = json!(rev);
    p["irreversible"] =
        json!("清除所列历史及无引用托管附件后无法撤销或重做，保留当前值、外链原件、基线与独立备份");
    Ok(p)
}
pub(crate) fn consume_preview(
    s: &Store,
    c: &Context,
    req: &Value,
    action: &str,
) -> Result<(), Fault> {
    let token = req["args"][action].as_str().ok_or_else(Fault::invalid)?;
    if req["args"] != json!({(action):token}) {
        return Err(Fault::invalid());
    }
    let active = s.db.query_row(
        "SELECT EXISTS(SELECT 1 FROM sqlite_temp_master WHERE name='clear_preview')",
        [],
        |r| r.get::<_, bool>(0),
    )?;
    let plan = if action == "confirm" {
        crate::attachments::clear_plan(s)?
    } else {
        Value::Null
    };
    if !active
        || s.db.execute(
            "DELETE FROM temp.clear_preview WHERE token=? AND actor=? AND workspace=?
         AND rev=? AND unixepoch(?)-issued BETWEEN 0 AND 299 AND (?='cancel' OR assets=?)",
            params![
                token,
                c.actor,
                c.workspace,
                s.revision()?,
                c.now,
                action,
                plan.to_string()
            ],
        )? != 1
    {
        return Err(conflict());
    }
    if action == "confirm" {
        crate::trash::queue(s, &plan)?;
        s.db.execute("DELETE FROM objects WHERE data->>'kind'='file' AND id IN (SELECT key FROM json_each(?))",[plan.to_string()])?;
        s.db.execute("DELETE FROM link_locations WHERE token NOT IN (SELECT data->>'location' FROM objects WHERE data->>'location' IS NOT NULL)",[])?;
    }
    Ok(())
}
fn clear(s: &Store) -> Result<Value, Fault> {
    // Keep foreign keys and consumed idempotency keys, discard historical payloads.
    let count: i64 = s.db.query_row(
        "SELECT count(*) FROM events WHERE data!='null' AND data->>'op'!='history.clear'",
        [],
        |r| r.get(0),
    )?;
    s.db.execute(
        "UPDATE receipts SET request='null',response='null' WHERE request!='null'",
        [],
    )?;
    s.db.execute("UPDATE events SET data='null' WHERE data!='null'", [])?;
    Ok(json!({"before":[],"after":[],"affected":[],"result":{"cleared":count}}))
}

fn index(rows: &Value) -> Result<BTreeMap<&str, &Value>, Fault> {
    rows.as_array()
        .ok_or_else(Fault::storage)?
        .iter()
        .map(|row| Ok((row["id"].as_str().ok_or_else(Fault::storage)?, row)))
        .collect()
}
fn patch(current: &Value, from: &Value, to: &Value) -> Result<Value, Fault> {
    let keys = |v: &Value| {
        v.as_object()
            .map(|o| o.keys().cloned().collect::<BTreeSet<_>>())
            .ok_or_else(Fault::storage)
    };
    let mut result = current.clone();
    for k in keys(from)?.union(&keys(to)?) {
        if from.get(k) == to.get(k) {
            continue;
        }
        if current.get(k) != from.get(k) {
            return Err(conflict());
        }
        if let Some(value) = to.get(k) {
            result[k] = value.clone();
        } else {
            result.as_object_mut().ok_or_else(Fault::storage)?.remove(k);
        }
    }
    Ok(result)
}
fn compensate(s: &Store, req: &Value) -> Result<Value, Fault> {
    let (id, event) = target(s, req)?;
    let d = &event["draft"];
    if d.get("snapshots").is_some()
        || d["steps"]
            .as_array()
            .is_some_and(|steps| steps.iter().any(|x| x.get("snapshots").is_some()))
        || d["irreversible"] == true
        || d["remove"].as_array().is_some_and(|v| !v.is_empty())
        || event["op"] == "history.clear"
    {
        return Err(Fault::new("IRREVERSIBLE", "此操作不能撤销"));
    }
    let (last, op, rev): (String, String, i64) = s.db.query_row(
        "SELECT op_id,data->>'op',revision FROM events
         WHERE op_id=?1 OR json_extract(data,'$.draft.target')=?1
         ORDER BY revision DESC LIMIT 1",
        [&id],
        |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
    )?;
    let redo = req["op"] == "redo";
    if (req["args"]["opId"] != id && req["args"]["opId"] != last) || redo != (op == "undo") {
        return Err(conflict());
    }
    if redo
        && s.db.query_row(
            "SELECT EXISTS(SELECT 1 FROM events WHERE revision>?
         AND data->>'op' NOT IN ('undo','redo'))",
            [rev],
            |r| r.get::<_, bool>(0),
        )?
    {
        return Err(conflict());
    }
    let mut src = index(&d["after"])?;
    let mut dst = index(&d["before"])?;
    if redo {
        std::mem::swap(&mut src, &mut dst);
    }
    let mut before = Vec::new();
    let mut after = Vec::new();
    let mut remove = Vec::new();
    for key in src
        .keys()
        .chain(dst.keys())
        .copied()
        .collect::<BTreeSet<_>>()
    {
        match (src.get(key), dst.get(key), s.get(key)) {
            (Some(a), Some(b), Ok(cur)) => {
                after.push(patch(&cur, a, b)?);
                before.push(cur);
            }
            (Some(a), None, Ok(cur)) if **a == cur => {
                remove.push(key);
                before.push(cur);
            }
            (None, Some(b), Err(e)) if e.code == "NOT_FOUND" => after.push((*b).clone()),
            _ => return Err(conflict()),
        }
    }
    let mut change = json!({"before":before,"after":after,"remove":remove,"affected":d["affected"],"target":id,"result":{"target":id}});
    if let Some(delta) = d.get("timer") {
        change["timer"] = if redo {
            delta.clone()
        } else {
            json!({"before":delta["after"],"after":delta["before"]})
        };
    }
    if let Some(projects) = d.get("linkedProjects") {
        change["linkedProjects"] = projects.clone();
    }
    if let Some(ds) = d["outlineDeltas"].as_array() {
        let mut deltas = ds.clone();
        if !redo {
            for delta in &mut deltas {
                let before = delta["before"].take();
                delta["before"] = delta["after"].take();
                delta["after"] = before;
            }
        }
        change["outlineDeltas"] = Value::Array(deltas);
    }
    if let Some(ds) = d["fieldDeltas"].as_array() {
        change["fieldDeltas"] = json!(
            ds.iter()
                .map(|delta| if redo {
                    delta.clone()
                } else {
                    json!({"before":delta["after"],"after":delta["before"]})
                })
                .collect::<Vec<_>>()
        );
    }
    for key in ["fieldDelta", "viewDelta", "templateDelta"] {
        if let Some(delta) = d.get(key) {
            change[key] = if redo {
                delta.clone()
            } else {
                json!({"before":delta["after"],"after":delta["before"]})
            };
        }
    }
    if let Some(delta) = d.get("calendar") {
        change["calendar"] = if redo {
            delta.clone()
        } else {
            json!({"slot":delta["slot"],"before":delta["after"],"after":delta["before"]})
        };
    }
    Ok(change)
}

// Check the final staged graph, including references added after a creation.
pub(crate) fn validate(s: &Store, d: &Value) -> Result<(), Fault> {
    crate::fields::validate_history(s, d)?;
    // First dates are immutable, like manual snapshots, but are created with
    // the task. Removing its live row on undo must not invalidate its redo.
    for id in d["remove"].as_array().ok_or_else(Fault::storage)? {
        if s.db.query_row(
            "SELECT EXISTS(SELECT 1 FROM objects WHERE parent=?1 OR data->>'project'=?1
        OR EXISTS(SELECT 1 FROM json_each(data,'$.projects') WHERE value=?1)
        UNION ALL SELECT 1 FROM outlines WHERE project=?1
           OR EXISTS(SELECT 1 FROM json_each(data) WHERE value->>'task'=?1)
        UNION ALL SELECT 1 FROM field_defs WHERE data->>'project'=?1
        UNION ALL SELECT 1 FROM snapshots WHERE (object_id=?1 OR data->>'project'=?1)
          AND data->>'automatic' IS NOT 1)",
            [id.as_str().ok_or_else(Fault::storage)?],
            |r| r.get::<_, bool>(0),
        )? {
            return Err(conflict());
        }
    }
    for row in d["after"].as_array().ok_or_else(Fault::storage)? {
        if let Some(projects) = row["projects"].as_array() {
            for project in projects {
                let node = s
                    .get(project.as_str().ok_or_else(Fault::storage)?)
                    .map_err(|_| conflict())?;
                if node["kind"] != "project" {
                    return Err(conflict());
                }
            }
        }
        // Later children are absent from the event. Check their staged edges,
        // including legacy roots linked to a project only by ownership.
        let project = if row["kind"] == "project" {
            &row["id"]
        } else {
            &row["project"]
        };
        if s.db.query_row(
            "SELECT EXISTS(SELECT 1 FROM objects WHERE parent=?1 AND
             ((data->>'deleted' IS 1) != ?2 OR data->>'project' IS NOT ?3))",
            rusqlite::params![row["id"].as_str(), row["deleted"] == true, project.as_str()],
            |r| r.get::<_, bool>(0),
        )? {
            return Err(conflict());
        }
        if row["kind"] == "project"
            && row["deleted"] == true
            && s.db.query_row(
                "SELECT EXISTS(SELECT 1 FROM objects WHERE data->>'project'=? AND
             data->>'kind' IN ('stage','task','milestone') AND data->>'deleted' IS NOT 1)",
                [project.as_str()],
                |r| r.get::<_, bool>(0),
            )?
        {
            return Err(conflict());
        }
        let mut seen = BTreeSet::new();
        let mut node = row.clone();
        while let Some(parent) = node["parent"].as_str() {
            if !seen.insert(parent.to_owned()) {
                return Err(conflict());
            }
            let child_deleted = node["deleted"] == true;
            node = s.get(parent).map_err(|_| conflict())?;
            let owner = if node["kind"] == "project" {
                &node["id"]
            } else {
                &node["project"]
            };
            if owner != project || (node["deleted"] == true) != child_deleted {
                return Err(conflict());
            }
        }
    }
    Ok(())
}

pub(crate) fn history(s: &Store, req: &Value) -> Result<Value, Fault> {
    match req["op"].as_str() {
        Some("history") => {
            let mut result = list(s)?;
            if crate::trash::cleanup_pending(s)? {
                result["cleanupPending"] = json!(true);
                result["cleanupWarning"] =
                    json!("仍有托管附件未清理，请检查文件占用、访问权限或同名替换。");
            }
            Ok(result)
        }
        Some("undo" | "redo") => compensate(s, req),
        Some("history.clear") => clear(s),
        _ => Err(Fault::invalid()),
    }
}
