use crate::{Context, Fault, Store, calendar, commit, tree};
use rusqlite::{OptionalExtension, params};
use serde_json::{Value, json};
use std::collections::{BTreeSet, HashSet};

fn id(v: &Value) -> Result<&str, Fault> {
    v.as_str()
        .filter(|x| !x.trim().is_empty())
        .ok_or_else(Fault::invalid)
}

fn group(s: &Store, project: &str) -> Result<(), Fault> {
    if !project.is_empty() {
        let p = s.get(project)?;
        if p["kind"] != "project" || p["deleted"] == true {
            return Err(Fault::invalid());
        }
    }
    Ok(())
}

// Fetch only the owner information for all markers in a group in one query.
// A marker for an old project must not reveal a task moved to another project.
fn active(s: &Store, project: &str, rows: &[Value]) -> Result<HashSet<String>, Fault> {
    let keys: Vec<_> = rows.iter().filter_map(|r| r["task"].as_str()).collect();
    if keys.is_empty() || project.is_empty() {
        return Ok(HashSet::new());
    }
    let mut q = s.db.prepare(
        "SELECT id FROM objects WHERE id IN (SELECT value FROM json_each(?1))
         AND data->>'deleted' IS NOT 1
         AND ((data->>'kind'='project' AND id=?2)
           OR (data->>'kind' IN ('stage','task') AND data->>'project'=?2))",
    )?;
    Ok(
        q.query_map([json!(keys).to_string().as_str(), project], |r| r.get(0))?
            .collect::<Result<_, _>>()?,
    )
}

fn depth(row: &Value) -> Result<u64, Fault> {
    row["depth"].as_u64().ok_or_else(Fault::invalid)
}

fn validate(s: &Store, c: &Context, project: &str, rows: &[Value]) -> Result<(), Fault> {
    let mut ids = HashSet::new();
    let mut tasks = HashSet::new();
    let mut max_depth = 0;
    for (index, row) in rows.iter().enumerate() {
        let d = depth(row)?;
        if !ids.insert(id(&row["id"])?) {
            return Err(Fault::parameter(
                format!("rows[{index}].id"),
                "行 ID 在分组中必须唯一",
            ));
        }
        if d > max_depth {
            return Err(Fault::parameter(
                format!("rows[{index}].depth"),
                "首行深度为 0，每行最多比上一行深一级",
            ));
        }
        if !row["text"].is_string()
            || !matches!(
                row["kind"].as_str(),
                Some("todo" | "note" | "bullet" | "number" | "quote" | "h1" | "h2" | "h3")
            )
            || row
                .as_object()
                .ok_or_else(Fault::invalid)?
                .iter()
                .any(|(key, v)| match key.as_str() {
                    "id" | "text" | "kind" | "depth" | "task" => false,
                    "folded" => !v.is_boolean(),
                    "done" if row.get("task").is_none() => !v.is_boolean(),
                    "min" | "actual" if row.get("task").is_none() => {
                        v.as_i64().is_none_or(|n| n < 0)
                    }
                    _ => true,
                })
        {
            return Err(Fault::invalid());
        }
        max_depth = d + 1;
        if let Some(task) = row.get("task") {
            let key = id(task)?;
            if !tasks.insert(key) || d != 0 || row["kind"] != "todo" || row["text"] != "" {
                return Err(Fault::parameter(
                    format!("rows[{index}].task"),
                    "关联任务须唯一，且为顶层 todo、text 为空",
                ));
            }
        }
    }
    if tasks.len() != active(s, project, rows)?.len() {
        // Missing and out-of-scope IDs are indistinguishable to scoped clients.
        commit::require_all(c)?;
        return Err(Fault::invalid());
    }
    Ok(())
}

// A moved task no longer belongs to the previous project's readers. Drop the
// marker (including its client-supplied ID), but keep the handwritten subtree.
fn visible(s: &Store, project: &str, rows: Vec<Value>) -> Result<Vec<Value>, Fault> {
    let valid = active(s, project, &rows)?;
    filter_markers(rows, |id| valid.contains(id))
}

fn filter_markers(rows: Vec<Value>, keep: impl Fn(&str) -> bool) -> Result<Vec<Value>, Fault> {
    let mut result = Vec::with_capacity(rows.len());
    let mut detached = false;
    for mut row in rows {
        let d = depth(&row)?;
        if d == 0 {
            detached = row["task"].as_str().is_some_and(|key| !keep(key));
            if detached {
                continue;
            }
        } else if detached {
            row["depth"] = json!(d - 1);
        }
        result.push(row);
    }
    Ok(result)
}

fn parse(raw: &str) -> Result<Vec<Value>, Fault> {
    serde_json::from_str(raw).map_err(|_| Fault::storage())
}

fn load(s: &Store, date: &str, project: &str) -> Result<Vec<Value>, Fault> {
    let raw =
        s.db.query_row(
            "SELECT data FROM outlines WHERE date=? AND project=?",
            [date, project],
            |r| r.get::<_, String>(0),
        )
        .optional()?;
    raw.as_deref()
        .map(parse)
        .transpose()
        .map(Option::unwrap_or_default)
}

pub(crate) fn get(s: &Store, c: &Context, a: &Value) -> Result<Value, Fault> {
    let start = calendar::date(&a["date"])?;
    let count = match a.get("count") {
        None => 1,
        Some(v) => v
            .as_i64()
            .filter(|n| (1..=42).contains(n))
            .ok_or_else(Fault::invalid)?,
    };
    let end = start
        .checked_add(time::Duration::days(count - 1))
        .ok_or_else(Fault::invalid)?;
    let project = a
        .get("project")
        .map(|v| v.as_str().ok_or_else(Fault::invalid))
        .transpose()?;
    let mut query = s.db.prepare(
        "SELECT date,project,data FROM outlines
         WHERE date BETWEEN ?1 AND ?2 AND (?3 IS NULL OR project=?3)
         AND (?4 OR (project!='' AND project IN (SELECT value FROM json_each(?5))))
         AND (project='' OR EXISTS(SELECT 1 FROM objects o WHERE o.id=outlines.project
              AND o.data->>'kind'='project' AND o.data->>'deleted' IS NOT 1))
         ORDER BY date,project",
    )?;
    let mut result = query.query(params![
        start.to_string(),
        end.to_string(),
        project,
        commit::require_all(c).is_ok(),
        json!(c.projects).to_string()
    ])?;
    let mut groups = vec![];
    while let Some(row) = result.next()? {
        let project = row.get::<_, String>(1)?;
        let rows = visible(s, &project, parse(&row.get::<_, String>(2)?)?)?;
        if !rows.is_empty() {
            groups.push(json!({"date":row.get::<_,String>(0)?,"project":project,"rows":rows}));
        }
    }
    Ok(json!({"groups":groups,"revision":s.revision()?}))
}

fn delta(date: &str, project: &str, before: &[Value], after: &[Value]) -> Value {
    json!({"date":date,"project":project,"before":before,"after":after})
}

pub(crate) fn draft(s: &Store, req: &Value) -> Result<Value, Fault> {
    let a = &req["args"];
    let date = calendar::date(&a["date"])?.to_string();
    let project = a["project"].as_str().ok_or_else(Fault::invalid)?;
    group(s, project)?;
    let old = load(s, &date, project)?;
    let mut change = if req["op"] == "outline.save" {
        let rows = a["rows"].as_array().ok_or_else(Fault::invalid)?;

        json!({"before":[],"after":[],"affected":[],"result":{},"outlineDeltas":[delta(&date,project,&old,rows)]})
    } else {
        promote(s, a, &date, project, &old)?
    };
    // The purge ledger and window notifications use object IDs only.
    let mut affected = BTreeSet::new();
    for d in change["outlineDeltas"]
        .as_array()
        .ok_or_else(Fault::invalid)?
    {
        let project = d["project"].as_str().ok_or_else(Fault::invalid)?;
        if !project.is_empty() {
            affected.insert(project.to_owned());
        }
        affected.extend(active(
            s,
            project,
            d["before"].as_array().ok_or_else(Fault::invalid)?,
        )?);
        for row in d["after"].as_array().ok_or_else(Fault::invalid)? {
            if let Some(task) = row["task"].as_str() {
                affected.insert(task.to_owned());
            }
        }
    }
    change["affected"] = json!(affected);
    Ok(change)
}

fn promote(s: &Store, a: &Value, date: &str, project: &str, old: &[Value]) -> Result<Value, Fault> {
    let target = id(&a["target"])?;
    group(s, target)?;
    let key = id(&a["rowId"])?;
    let mut rows = visible(s, project, old.to_vec())?;
    let start = rows
        .iter()
        .position(|r| r["id"] == key)
        .ok_or(Fault::new("NOT_FOUND", "大纲行不存在"))?;
    let level = depth(&rows[start])?;
    let mut end = start + 1;
    while end < rows.len() && depth(&rows[end])? > level {
        end += 1;
    }
    let mut moved: Vec<_> = rows.drain(start..end).collect();
    let row = &moved[0];
    if row.get("task").is_some() {
        return Err(Fault::invalid());
    }
    let mut change = tree::tree(
        s,
        &json!({"op":"task.create","args":{"name":id(&row["text"])?,"project":target,"start":date,"end":date}}),
    )?;
    let task = &mut change["after"][0];
    if let Some(n) = row["min"].as_i64().filter(|&n| n > 0) {
        task["minutes"] = json!(n);
        task["reserved"] = json!({(date):n});
        task["locks"] = json!({(date):n});
        task["unassigned"] = json!(0);
    }
    if let Some(n) = row["actual"].as_i64().filter(|&n| n > 0) {
        task["actual"] = json!([{"entryId":format!("actual-{}",s.revision()?+1),"date":date,"source":"manual","minutes":n}]);
    }
    if row["done"] == true {
        task["checks"] = json!({(date):true});
    }
    let mut marker = json!({"id":key,"depth":0,"kind":"todo","text":"","task":task["id"]});
    if let Some(folded) = row.get("folded") {
        marker["folded"] = folded.clone();
    }
    change["result"] = json!({"id":task["id"]});
    moved[0] = marker;
    for row in &mut moved[1..] {
        row["depth"] = json!(depth(row)? - level);
    }

    change["outlineDeltas"] = if project == target {
        // A nested conversion becomes a root after its original branch.
        let mut at = start;
        while at < rows.len() && depth(&rows[at])? > 0 {
            at += 1;
        }
        rows.splice(at..at, moved);
        json!([delta(date, project, old, &rows)])
    } else {
        let prior = load(s, date, target)?;
        let mut dest = visible(s, target, prior.clone())?;
        let ids: HashSet<_> = dest.iter().map(|r| &r["id"]).collect();
        if moved.iter().any(|r| ids.contains(&r["id"])) {
            return Err(Fault::new("CONFLICT", "目标分组已有相同行标识"));
        }
        dest.extend(moved);
        json!([
            delta(date, project, old, &rows),
            delta(date, target, &prior, &dest)
        ])
    };
    Ok(change)
}

pub(crate) fn stage(s: &Store, c: &Context, d: &mut Value, history: bool) -> Result<(), Fault> {
    let date = id(&d["date"])?;
    let project = d["project"].as_str().ok_or_else(Fault::invalid)?;
    let rows = d["after"].as_array().ok_or_else(Fault::invalid)?;
    let raw = load(s, date, project)?;
    if d["before"].as_array() != Some(&raw) {
        return Err(Fault::new("CONFLICT", "大纲已发生变化"));
    }
    if !rows.is_empty() {
        let check = group(s, project).and_then(|_| validate(s, c, project, rows));
        match check {
            Err(e) if history && matches!(e.code, "NOT_FOUND" | "INVALID") => {
                return Err(Fault::new("CONFLICT", "关联项目或任务已变化"));
            }
            other => other?,
        }
    }
    store(s, date, project, rows)?;
    // Check the exact stored snapshot above, but undo a new edit to the
    // outline the author actually saw. Never revive obsolete task markers.
    if !history {
        d["before"] = Value::Array(visible(s, project, raw)?);
    }
    Ok(())
}

fn store(s: &Store, date: &str, project: &str, rows: &[Value]) -> Result<(), Fault> {
    if rows.is_empty() {
        s.db.execute(
            "DELETE FROM outlines WHERE date=? AND project=?",
            [date, project],
        )?;
    } else {
        s.db.execute(
            "INSERT INTO outlines(date,project,data) VALUES(?,?,?)
          ON CONFLICT(date,project) DO UPDATE SET data=excluded.data",
            params![
                date,
                project,
                serde_json::to_string(rows).map_err(|_| Fault::storage())?
            ],
        )?;
    }
    Ok(())
}

// Run only after permanent deletion has been confirmed. Unrelated notes,
// including children of a retired task, remain with their original project.
pub(crate) fn purge(s: &Store, removed: &Value) -> Result<(), Fault> {
    let ids = removed
        .as_array()
        .ok_or_else(Fault::storage)?
        .iter()
        .map(id)
        .collect::<Result<HashSet<_>, _>>()?;
    let keys = removed.to_string();
    s.db.execute(
        "DELETE FROM outlines WHERE project IN (SELECT value FROM json_each(?))",
        [&keys],
    )?;
    let mut q=s.db.prepare("SELECT date,project,data FROM outlines WHERE EXISTS(
        SELECT 1 FROM json_each(outlines.data) WHERE value->>'task' IN (SELECT value FROM json_each(?)))")?;
    let groups = q
        .query_map([keys], |r| {
            Ok((
                r.get::<_, String>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, String>(2)?,
            ))
        })?
        .collect::<Result<Vec<_>, _>>()?;
    for (date, project, raw) in groups {
        let rows = filter_markers(parse(&raw)?, |key| !ids.contains(key))?;
        store(s, &date, &project, &rows)?;
    }
    Ok(())
}
