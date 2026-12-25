use crate::{Context, Fault, Store, baseline, draft};
use rusqlite::{OptionalExtension, Transaction, TransactionBehavior, params};
use serde_json::{Value, json};
use std::collections::{BTreeMap, HashSet};

fn forbidden() -> Fault {
    Fault::new("FORBIDDEN", "没有访问权限")
}
fn permits(list: &[String], id: &str) -> bool {
    list.iter().any(|i| i == "*" || i == id)
}
pub(crate) fn require_all(c: &Context) -> Result<(), Fault> {
    if permits(&c.projects, "*") {
        Ok(())
    } else {
        Err(forbidden())
    }
}
fn project(c: &Context, id: &Value) -> Result<(), Fault> {
    if id.as_str().is_some_and(|p| permits(&c.projects, p)) {
        Ok(())
    } else {
        Err(forbidden())
    }
}
pub(crate) fn check_object(c: &Context, node: &Value) -> Result<(), Fault> {
    if permits(&c.projects, "*") {
        return Ok(());
    }
    if node["kind"] == "project" {
        project(c, &node["id"])
    } else if let Some(ids) = node["projects"].as_array() {
        ids.iter().try_for_each(|id| project(c, id))
    } else {
        project(c, &node["project"])
    }
}

pub(crate) fn authorize(s: &Store, c: &Context, req: &Value, scope: &str) -> Result<(), Fault> {
    let op = req["op"].as_str().ok_or_else(Fault::invalid)?;
    if matches!(op, "attachment.add" | "attachment.relink") && c.origin != "ui" {
        return Err(forbidden());
    }
    let scope = if matches!(op, "calendar.set" | "day" | "override") {
        "calendar"
    } else {
        scope
    };
    if c.actor.trim().is_empty()
        || c.workspace.trim().is_empty()
        || c.projects.is_empty()
        || !(permits(&c.scopes, scope) || permits(&c.scopes, op))
    {
        return Err(forbidden());
    }
    let a = &req["args"];
    if !a.is_object() {
        return Err(Fault::invalid());
    }
    if matches!(op, "outline.get" | "outline.save" | "outline.promote") {
        if !permits(&c.scopes, "calendar") {
            return Err(forbidden());
        }
        for key in ["project", "target"] {
            if let Some(p) = a.get(key) {
                outline_project(c, p)?;
            }
        }
        return Ok(());
    }
    // Views have their own ID namespace. Resolve the saved and effective scopes together.
    if op.starts_with("view.") {
        return Ok(());
    }
    if matches!(op, "template.save" | "template.apply") {
        return crate::templates::authorize(s, c, req);
    }
    if !permits(&c.projects, "*") {
        // Explicit names share a global namespace. Scoped creators can omit
        // the name to allocate a fresh ID without probing another project.
        if matches!(op, "freeze" | "snapshot" | "compare" | "supplement")
            && let Some(base) = a["base"].as_str()
            && !baseline::owner(s, base)?.is_some_and(|p| permits(&c.projects, &p))
        {
            return Err(forbidden());
        }
        if matches!(op, "shift" | "preview")
            && let Some(ids) = a["ids"].as_array()
        {
            for id in ids {
                check_object(
                    c,
                    &s.get(id.as_str().ok_or_else(Fault::invalid)?)
                        .map_err(|_| forbidden())?,
                )?;
            }
        }
        for key in ["id", "parent", "target"] {
            if let Some(id) = a[key].as_str() {
                check_object(c, &s.get(id).map_err(|_| forbidden())?)?;
            }
        }
        if let Some(id) = a.get("project") {
            project(c, id)?;
        }
        if let Some(ids) = a["projects"].as_array() {
            for id in ids {
                project(c, id)?;
            }
        }
    }
    Ok(())
}

fn outline_project(c: &Context, p: &Value) -> Result<(), Fault> {
    if p == "" {
        require_all(c)
    } else {
        project(c, p)
    }
}

pub fn check_impact(c: &Context, changes: &Value) -> Result<(), Fault> {
    if let Some(ds) = changes["outlineDeltas"].as_array() {
        if !permits(&c.scopes, "calendar") {
            return Err(forbidden());
        }
        for d in ds {
            outline_project(c, &d["project"])?;
        }
    }
    if let Some(delta) = changes.get("templateDelta")
        && [&delta["before"], &delta["after"]]
            .iter()
            .any(|t| !t.is_null() && t["project"].is_null())
    {
        require_all(c)?;
    }
    if let Some(delta) = changes.get("viewDelta") {
        for config in [&delta["before"], &delta["after"]] {
            if !config.is_null() {
                crate::views::check_write(c, config)?;
            }
        }
    }
    for delta in crate::fields::deltas(changes) {
        for d in [&delta["before"], &delta["after"]] {
            if !d.is_null() {
                if d["project"].is_null() {
                    require_all(c)?;
                } else {
                    project(c, &d["project"])?;
                }
            }
        }
    }
    if let Some(delta) = changes.get("timer") {
        for active in [&delta["before"], &delta["after"]] {
            if !active.is_null() && active["workspace"] != c.workspace {
                return Err(forbidden());
            }
        }
    }
    if let Some(delta) = changes.get("calendar")
        && !permits(&c.scopes, "calendar")
        && !permits(
            &c.scopes,
            if delta["slot"] == "pattern" {
                "calendar.set"
            } else {
                "override"
            },
        )
    {
        return Err(forbidden());
    }
    if let Some(ids) = changes["linkedProjects"].as_array() {
        for id in ids {
            project(c, id)?;
        }
    }
    for key in ["before", "after", "snapshots"] {
        if let Some(nodes) = changes[key].as_array() {
            for node in nodes {
                check_object(c, node)?;
            }
        }
    }
    if let Some(steps) = changes["steps"].as_array() {
        for step in steps {
            check_impact(c, step)?;
        }
    }
    Ok(())
}

fn stage(s: &Store, c: &Context, mut change: Value) -> Result<Value, Fault> {
    check_impact(c, &change)?;
    if let Some(delta) = change.get("viewDelta") {
        crate::views::stage(s, delta)?;
    }
    crate::templates::stage(s, &change)?;
    for delta in crate::fields::deltas(&change) {
        crate::fields::stage(s, delta)?;
    }
    crate::attachments::validate(s, c, &change)?;
    if let Some(delta) = change.get("calendar") {
        crate::calendar::stage(s, delta)?;
    }
    let rows = change["after"].as_array().ok_or_else(Fault::invalid)?;
    for node in rows {
        s.db.execute("INSERT INTO objects(id,data) VALUES (?,?) ON CONFLICT(id) DO UPDATE SET data=excluded.data",
            params![node["id"].as_str().ok_or_else(Fault::invalid)?,node.to_string()])?;
    }
    if let Some(ids) = change["remove"].as_array() {
        for id in ids {
            let id = id.as_str().ok_or_else(Fault::invalid)?;
            check_object(c, &s.get(id)?)?;
            s.db.execute("DELETE FROM objects WHERE id=?", [id])?;
        }
    }
    if change.get("snapshots").is_some() {
        baseline::append(&s.db, c, &mut change)?;
        let snapshots = change["snapshots"].as_array().ok_or_else(Fault::invalid)?;
        change["affected"] = json!(
            snapshots
                .iter()
                .map(|row| {
                    if row["id"] == "" {
                        &row["project"]
                    } else {
                        &row["id"]
                    }
                })
                .collect::<Vec<_>>()
        );
    }
    let history = change.get("target").is_some();
    if let Some(ds) = change
        .get_mut("outlineDeltas")
        .and_then(Value::as_array_mut)
    {
        for d in ds {
            crate::outline::stage(s, c, d, history)?;
        }
    }
    crate::timer::stage(s, &change)?;
    Ok(change)
}

/// The dispatcher and MCP discovery must agree on supported atomic steps.
pub const BATCH_OPS: &[&str] = &[
    "rename",
    "tree.move",
    "project.create",
    "project.edit",
    "stage.create",
    "stage.edit",
    "task.create",
    "task.edit",
    "set.create",
    "set.edit",
    "freeze",
    "snapshot",
    "archive",
    "unarchive",
    "trash",
    "restore",
    "supplement",
];

fn commands(req: &Value, ui: bool) -> Result<Vec<Value>, Fault> {
    if req["op"] != "batch" {
        return Ok(vec![req.clone()]);
    }
    let args = &req["args"];
    if args
        .as_object()
        .is_none_or(|a| a.keys().any(|k| k != "ops" && k != "reason"))
    {
        return Err(Fault::invalid());
    }
    args["ops"]
        .as_array()
        .ok_or_else(Fault::invalid)?
        .iter()
        .map(|step| {
            let mut args = step.clone();
            let op = args
                .as_object_mut()
                .and_then(|a| a.remove("op"))
                .ok_or_else(Fault::invalid)?;
            if !op.as_str().is_some_and(|op| {
                BATCH_OPS.contains(&op)
                    || (ui
                        && matches!(
                            op,
                            "resize"
                                | "unschedule"
                                | "node.edit"
                                | "node.move"
                                | "node.bind"
                                | "node.detach"
                                | "dependency.set"
                                | "allocate"
                                | "complete"
                                | "reopen"
                                | "override.parent"
                                | "clear.parent"
                                | "value.set"
                                | "log.append"
                        ))
            }) {
                return Err(Fault::invalid());
            }
            Ok(json!({"op":op,"args":args}))
        })
        .collect()
}

// Preserve the original row once, even when several steps edit the same object.
fn combine(steps: Vec<Value>) -> Result<Value, Fault> {
    let mut before = Vec::new();
    let mut after = BTreeMap::new();
    let mut affected = HashSet::new();
    let mut ids = Vec::new();
    let mut results = Vec::new();
    for step in &steps {
        for node in step["before"].as_array().ok_or_else(Fault::invalid)? {
            if !after.contains_key(&node["id"].as_str().ok_or_else(Fault::invalid)?) {
                before.push(node);
            }
        }
        for node in step["after"].as_array().ok_or_else(Fault::invalid)? {
            after.insert(node["id"].as_str().ok_or_else(Fault::invalid)?, node);
        }
        for id in step["affected"].as_array().ok_or_else(Fault::invalid)? {
            if affected.insert(id) {
                ids.push(id);
            }
        }
        results.push(&step["result"]);
    }
    Ok(
        json!({"before":before,"after":after.into_values().collect::<Vec<_>>(),"affected":ids,"steps":steps,"result":{"results":results}}),
    )
}

// Only emit field names for free text, IDs of related rows, documents and arrays.
// Receipts are persisted for idempotency, so bound their extra size.
fn describe_changes(change: &Value, result: &mut Value) {
    let old: BTreeMap<_, _> = change["before"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|r| Some((r["id"].as_str()?, r)))
        .collect();
    let mut changes = Vec::new();
    let mut add = |v| {
        if changes.len() < 200 {
            changes.push(v)
        } else {
            result["changesTruncated"] = json!(true)
        }
    };
    for row in change["after"].as_array().into_iter().flatten() {
        let Some(id) = row["id"].as_str() else {
            continue;
        };
        let Some(prev) = old.get(id) else {
            add(json!({"id":id,"field":"created"}));
            continue;
        };
        let fields: std::collections::BTreeSet<_> = [*prev, row]
            .into_iter()
            .filter_map(Value::as_object)
            .flat_map(|o| o.keys())
            .collect();
        for k in fields {
            if prev.get(k) == row.get(k) {
                continue;
            }
            let mut entry = json!({"id":id,"field":k});
            if matches!(
                k.as_str(),
                "order"
                    | "progress"
                    | "status"
                    | "completed"
                    | "start"
                    | "end"
                    | "actualEnd"
                    | "priority"
                    | "deleted"
                    | "archived"
                    | "parent"
                    | "parentProgress"
                    | "closedOn"
            ) {
                entry["before"] = prev[k].clone();
                entry["after"] = row[k].clone();
            }
            add(entry);
        }
    }
    for (key, label) in [
        ("calendar", "calendar"),
        ("fieldDelta", "field"),
        ("fieldDeltas", "fields"),
        ("viewDelta", "view"),
        ("templateDelta", "template"),
        ("outlineDeltas", "outline"),
        ("timer", "timer"),
        ("snapshots", "baseline"),
        ("remove", "removed"),
    ] {
        if change
            .get(key)
            .is_some_and(|v| !v.is_null() && v.as_array().is_none_or(|a| !a.is_empty()))
        {
            add(json!({"field":label}));
        }
    }
    result["changes"] = json!(changes);
}

fn replay(
    s: &Store,
    c: &Context,
    actor: &str,
    key: &str,
    request: &str,
) -> Result<Option<Value>, Fault> {
    let row=s.db.query_row("SELECT request,response,data FROM receipts JOIN events USING(op_id) WHERE actor=? AND key=?",
        params![actor,key],|r| Ok((r.get::<_,String>(0)?,r.get::<_,String>(1)?,r.get::<_,String>(2)?))).optional()?;
    let Some((saved, response, event)) = row else {
        return Ok(None);
    };
    let event: Value = serde_json::from_str(&event).map_err(|_| Fault::storage())?;
    if saved == "null" || event.is_null() {
        return Err(Fault::new("KEY_REUSE", "历史已清理，不能重复提交"));
    }
    check_impact(c, &event["draft"])?;
    if event["draft"].get("outlineDeltas").is_some() && require_all(c).is_err() {
        // An old receipt may name a task moved to a different project.
        for id in event["draft"]["affected"]
            .as_array()
            .ok_or_else(Fault::storage)?
        {
            if let Ok(node) = s.get(id.as_str().ok_or_else(Fault::storage)?) {
                check_object(c, &node)?;
            }
        }
    }
    if saved != request {
        return Err(Fault::new("KEY_REUSE", "同一键对应不同请求"));
    }
    Ok(Some(
        serde_json::from_str(&response).map_err(|_| Fault::storage())?,
    ))
}

// Null selects deferred resolution. Only trusted internal callers may pass a draft.
pub(crate) fn commit(
    s: &mut Store,
    c: &Context,
    req: &Value,
    changes: &Value,
) -> Result<Value, Fault> {
    let tx = Transaction::new_unchecked(&s.db, TransactionBehavior::Immediate)?;
    authorize(s, c, req, "write")?;
    let purge = req["op"] == "purge";
    if purge && (c.origin != "ui" || !permits(&c.scopes, "maintenance")) {
        return Err(forbidden());
    }
    if req["op"] == "history.clear" {
        require_all(c)?;
        if c.origin != "ui" || !permits(&c.scopes, "maintenance") {
            return Err(forbidden());
        }
        if req["args"].get("cancel").is_some() {
            crate::history::consume_preview(s, c, req, "cancel")?;
            tx.commit()?;
            return Ok(json!({"cancelled":true}));
        }
        if req["args"] == json!({}) {
            let preview = crate::history::preview(s, c)?;
            tx.commit()?;
            return Ok(preview);
        }
    }
    if purge && req["args"].get("reason").is_some() {
        return Err(Fault::invalid());
    }
    let reason = req["args"].get("reason").unwrap_or(&req["op"]);
    if reason.as_str().is_none_or(|r| r.trim().is_empty()) {
        return Err(Fault::invalid());
    }
    let commands = commands(req, c.origin == "ui")?;
    for sub in &commands {
        authorize(s, c, sub, "write")?;
    }
    let key = req["key"]
        .as_str()
        .filter(|k| !k.trim().is_empty())
        .ok_or_else(Fault::invalid)?;
    let actor = json!([c.workspace, c.actor]).to_string();
    let request = json!({"op":req["op"],"args":req["args"]}).to_string();
    if let Some(result) = replay(s, c, &actor, key, &request)? {
        return Ok(result);
    }
    let expected = req["revision"].as_i64().ok_or_else(Fault::invalid)?;
    if s.revision()? != expected {
        return Err(Fault::new("CONFLICT", "版本已变化"));
    }
    if matches!(req["op"].as_str(), Some("undo" | "redo")) {
        crate::history::authorize_target(s, c, req)?;
    }
    if req["op"] == "history.clear" {
        crate::history::consume_preview(s, c, req, "confirm")?;
    }
    let revision = expected.checked_add(1).ok_or_else(Fault::storage)?;
    let op_id = format!("op-{revision}");
    let mut pending = None;
    let mut change = if req["op"] == "batch" {
        if commands.is_empty() {
            return Err(Fault::invalid());
        }
        let mut steps = Vec::new();
        for (i, sub) in commands.into_iter().enumerate() {
            let mut step = draft(s, c, &sub)
                .and_then(|d| stage(s, c, d))
                .map_err(|mut err| {
                    if err.code == "INVALID" {
                        let prefix = format!("ops[{i}]");
                        err.field = Some(match err.field {
                            Some(field) => format!("{prefix}.{field}"),
                            None => prefix,
                        });
                    }
                    err
                })?;
            step["op"] = sub["op"].clone();
            if let Some(reason) = sub["args"].get("reason") {
                if reason.as_str().is_none_or(|r| r.trim().is_empty()) {
                    return Err(Fault::invalid());
                }
                step["reason"] = reason.clone();
            }
            steps.push(step);
        }
        combine(steps)?
    } else {
        let mut change = if changes.is_null() {
            draft(s, c, req)?
        } else {
            changes.clone()
        };
        if change["skip"] == true {
            check_impact(c, &change)?;
            return Ok(change["result"].clone());
        }
        if req["op"] == "field.convert" {
            check_impact(c, &change)?;
            if let Some(preview) = crate::fields::preview(s, c, &req["args"], &change)? {
                tx.commit()?;
                return Ok(preview);
            }
        }
        if req["op"] == "move.commit" {
            check_impact(c, &change)?;
            crate::templates::preview(s, c, req, &change)?;
        }
        if purge && let Some(result) = crate::trash::confirm(s, c, req, &change)? {
            tx.commit()?;
            return Ok(result);
        }
        pending = crate::attachments::prepare(s, c, req, &mut change)?;
        stage(s, c, change)?
    };
    if matches!(req["op"].as_str(), Some("undo" | "redo")) {
        crate::history::validate(s, &change)?;
    } else {
        baseline::capture_first_dates(s, c, &change)?;
    }
    if purge {
        crate::outline::purge(s, &change["remove"])?;
        crate::trash::redact(s, &mut change)?;
    }
    let mut result = change["result"].clone();
    if !result.is_object() {
        return Err(Fault::invalid());
    }
    result["opId"] = json!(op_id);
    result["revision"] = json!(revision);
    if c.origin == "mcp" {
        result["affected"] = change["affected"].clone();
        describe_changes(&change, &mut result);
    }
    let event = json!({"actor":c.actor,"workspace":c.workspace,"now":c.now,"origin":c.origin,"key":key,"op":req["op"],"reason":reason,"draft":change});
    tx.execute("UPDATE workspace SET revision=?", [revision])?;
    tx.execute(
        "INSERT INTO events(revision,op_id,data) VALUES (?,?,?)",
        params![revision, op_id, event.to_string()],
    )?;
    tx.execute(
        "INSERT INTO receipts(actor,key,request,response,op_id) VALUES(?,?,?,?,?)",
        params![actor, key, request, result.to_string(), op_id],
    )
    .map_err(|_| Fault::new("WRITE_FAILED", "无法写入回执"))?;
    tx.commit()?;
    if let Some(copy) = &mut pending {
        copy.committed = true;
    }
    drop(pending);
    s.change = Some(json!({"opId": op_id, "revision": revision, "ids": change["affected"]}));
    if (purge || req["op"] == "history.clear") && crate::trash::cleanup(s).is_err() {
        result["cleanupPending"] = json!(true);
    }
    Ok(result)
}
