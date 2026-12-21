use crate::{Context, Fault, Store};
use rusqlite::{Connection, OptionalExtension, params};
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};

fn text(v: &Value) -> Result<&str, Fault> {
    v.as_str()
        .filter(|v| !v.trim().is_empty())
        .ok_or_else(Fault::invalid)
}
fn frozen() -> Fault {
    Fault::new("ALREADY_FROZEN", "已有冻结记录")
}
fn decode(raw: String) -> Result<Value, Fault> {
    serde_json::from_str(&raw).map_err(|_| Fault::storage())
}

// SQLite normalizes impossible month days with +0 days. Require the canonical
// date to round trip before subtracting whole local calendar days.
fn day(s: &Store, v: &Value) -> Result<Option<i64>, Fault> {
    if v.is_null() {
        return Ok(None);
    }
    let date = text(v)?;
    if date.len() != 10 || !date.is_ascii() {
        return Err(Fault::invalid());
    }
    let n: Option<i64> = s.db.query_row(
        "SELECT CASE WHEN date(?1,'+0 days')=?1 THEN CAST(julianday(?1) AS INTEGER) END",
        [date],
        |r| r.get(0),
    )?;
    n.map(Some).ok_or_else(Fault::invalid)
}

fn plan(s: &Store, node: &Value, total: &Value) -> Result<Value, Fault> {
    // Preserve one-sided dates on leaves. Parents display S4's effective range.
    let parent =
        node["kind"] == "task" && (total["hasChildren"] == true || !node["parentRange"].is_null());
    let end = if parent {
        &total["range"][1]
    } else {
        &node["end"]
    };
    let start = match node["kind"].as_str() {
        Some("milestone") => end,
        Some("task") if parent => &total["range"][0],
        Some("task") => &node["start"],
        _ => return Err(Fault::invalid()),
    };
    if let (Some(a), Some(b)) = (day(s, start)?, day(s, end)?)
        && a > b
    {
        return Err(Fault::invalid());
    }
    Ok(
        json!({"project":node["project"],"id":node["id"],"kind":node["kind"],"start":start,"end":end}),
    )
}

// Empty object_id is reserved for version metadata (objects.id cannot be
// empty). Older snapshots have only member rows and no project metadata.
fn original(s: &Store, project: &str) -> Result<Option<String>, Fault> {
    Ok(s.db
        .query_row(
            "SELECT baseline FROM snapshots t LEFT JOIN objects o ON o.id=t.object_id
WHERE (t.object_id='' AND t.data->>'project'=?1 AND t.data->>'original'=1)
OR (t.data->>'project' IS NULL AND o.data->>'project'=?1
    AND NOT EXISTS(SELECT 1 FROM snapshots h WHERE h.baseline=t.baseline AND h.object_id=''))
ORDER BY t.rowid LIMIT 1",
            [project],
            |r| r.get(0),
        )
        .optional()?)
}
// Pre-header snapshots inferred ownership from the live object. Pin it once,
// in the transaction that would otherwise change that inference.
pub(crate) fn pin_legacy(s: &Store, project: &str) -> Result<(), Fault> {
    let first = original(s, project)?;
    s.db.execute("INSERT INTO snapshots(baseline,object_id,data)
      SELECT DISTINCT t.baseline,'',json_object('id','','project',?1,'original',t.baseline=?2,'name',t.baseline)
      FROM snapshots t JOIN objects o ON o.id=t.object_id
      WHERE t.data->>'project' IS NULL AND o.data->>'project'=?1
        AND NOT EXISTS(SELECT 1 FROM snapshots h WHERE h.baseline=t.baseline AND h.object_id='')",
        params![project,first])?;
    Ok(())
}
pub(crate) fn owner(s: &Store, base: &str) -> Result<Option<String>, Fault> {
    Ok(s.db
        .query_row(
            "SELECT coalesce(t.data->>'project',o.data->>'project')
FROM snapshots t LEFT JOIN objects o ON o.id=t.object_id
WHERE baseline=? ORDER BY object_id LIMIT 1",
            [base],
            |r| r.get(0),
        )
        .optional()?)
}
fn draft(base: &str, rows: Vec<Value>, result: Value) -> Value {
    json!({"before":[],"after":[],"base":base,"snapshots":rows,"result":result})
}

fn fresh_id(s: &Store) -> Result<String, Fault> {
    Ok(s.db.query_row("SELECT lower(hex(randomblob(16)))", [], |r| r.get(0))?)
}

fn freeze(s: &Store, a: &Value, first: bool) -> Result<Value, Fault> {
    let project = text(&a["project"])?;
    let p = s.get(project)?;
    if p["kind"] != "project" || p["deleted"] == true {
        return Err(Fault::invalid());
    }
    let base: String = match a.get("base") {
        Some(v) => text(v)?.into(),
        None => fresh_id(s)?,
    };
    if owner(s, &base)?.is_some() || (first && original(s, project)?.is_some()) {
        return Err(frozen());
    }
    let name = a.get("name").map(text).transpose()?.unwrap_or(&base);
    let mut rows = vec![json!({"id":"","project":project,"original":first,"name":name})];
    let nodes = crate::tree::nodes(s, project, None)?;
    let totals = crate::rollup::summaries(&nodes)?;
    for node in &nodes {
        if node["deleted"] == true || node["kind"] == "stage" {
            continue;
        }
        let total = totals.get(text(&node["id"])?).unwrap_or(&Value::Null);
        let item = plan(s, node, total)?;
        if !item["end"].is_null() {
            rows.push(item)
        }
    }
    let count = rows.len() - 1;
    Ok(draft(
        &base,
        rows,
        json!({"base":base,"project":project,"count":count,"name":name}),
    ))
}

pub fn baseline(s: &Store, req: &Value) -> Result<Value, Fault> {
    let a = &req["args"];
    let supplement = match text(&req["op"])? {
        "freeze" => return freeze(s, a, true),
        "snapshot" => return freeze(s, a, false),
        "supplement" => true,
        "compare" => false,
        _ => return Err(Fault::invalid()),
    };
    let id = text(&a["id"])?;
    let node = s.get(id)?;
    let project = text(&node["project"])?;
    let base = match a.get("base") {
        Some(v) => Some(text(v)?.to_owned()),
        None => original(s, project)?,
    };
    let mut old = Value::Null;
    if let Some(b) = &base {
        match owner(s, b)? {
            Some(p) if p != project => {
                return Err(Fault::new("PROJECT_MISMATCH", "基线属于其他项目"));
            }
            None => return Err(Fault::new("NOT_FOUND", "基线不存在")),
            _ => {}
        }
        let raw =
            s.db.query_row(
                "SELECT data FROM snapshots WHERE baseline=? AND object_id=?",
                params![b, id],
                |r| r.get::<_, String>(0),
            )
            .optional()?;
        if let Some(raw) = raw {
            old = decode(raw)?
        }
    }
    // Named snapshots remain closed even to additions. Resolve ownership
    // above first to preserve permission and project mismatch behavior.
    if supplement && (!old.is_null() || (a.get("base").is_some() && base != original(s, project)?))
    {
        return Err(frozen());
    }
    let active_task = node["kind"] == "task" && node["deleted"] != true && node["archived"] != true;
    let total = if active_task && (!node["parentRange"].is_null() || s.db.query_row(
        "SELECT EXISTS(SELECT 1 FROM objects WHERE parent=? AND data->>'kind' IN ('task','milestone'))",
        [id], |r| r.get::<_,bool>(0),
    )?) {
        crate::rollup::rollup(s, &json!({"op":"rollup","args":{"id":id}}))?
    } else {
        Value::Null
    };
    let mut current = plan(s, &node, &total)?;
    if supplement {
        let b = base
            .as_deref()
            .ok_or(Fault::new("NOT_FOUND", "项目尚无基线"))?;
        if node["deleted"] == true {
            return Err(Fault::invalid());
        }
        if current["end"].is_null() {
            return Err(Fault::new("UNSCHEDULED", "请先排期"));
        }
        current["supplement"] = json!(true);
        return Ok(draft(
            b,
            vec![current],
            json!({"added":true,"base":b,"id":id}),
        ));
    }
    let scheduled = day(s, &old["end"])?;
    let delta = |v: &Value| -> Result<Option<i64>, Fault> {
        Ok(day(s, v)?.zip(scheduled).map(|(now, then)| now - then))
    };
    Ok(json!({"id":id,"base":base,"baseline":old,"current":current,
        "actualEnd":node["actualEnd"],
        "delta":delta(&current["end"])?,"actualDelta":delta(&node["actualEnd"])?}))
}

pub(crate) fn append(db: &Connection, c: &Context, draft: &mut Value) -> Result<(), Fault> {
    let base = text(&draft["base"])?.to_owned();
    let mut insert = db.prepare("INSERT INTO snapshots(baseline,object_id,data) VALUES(?,?,?)")?;
    for row in draft["snapshots"]
        .as_array_mut()
        .ok_or_else(Fault::invalid)?
    {
        row["actor"] = json!(c.actor);
        row["origin"] = json!(c.origin);
        row["now"] = json!(c.now);
        insert.execute(params![base, row["id"].as_str(), row.to_string()])?;
    }
    Ok(())
}

fn dated(node: &Value) -> bool {
    node["end"].is_string() || node["parentRange"][1].is_string()
}

// A parent without an explicit range acquires its first dates from its
// children. Reconstruct the preceding rollup only for nested scheduling.
fn first_parent_plans(
    s: &Store,
    project: &str,
    nodes: &[&Value],
    before: &BTreeMap<&str, &Value>,
) -> Result<Vec<Value>, Fault> {
    let mut ancestors = BTreeSet::new();
    let mut visited = BTreeSet::new();
    for node in nodes {
        let mut next = node["parent"].as_str().map(str::to_owned);
        while let Some(id) = next {
            if id == project || !visited.insert(id.clone()) {
                break;
            }
            let parent = s.get(&id)?;
            if parent["kind"] != "task" || dated(&parent) {
                break;
            }
            ancestors.insert(id);
            next = parent["parent"].as_str().map(str::to_owned);
        }
    }
    if ancestors.is_empty() {
        return Ok(Vec::new());
    }
    let mut tree = crate::tree::nodes(s, project, None)?;
    let now = crate::rollup::summaries(&tree)?;
    let mut plans = Vec::new();
    for row in &tree {
        let id = text(&row["id"])?;
        if ancestors.contains(id)
            && let Some(total) = now.get(id)
            && total["range"][1].is_string()
        {
            plans.push(plan(s, row, total)?);
        }
    }
    if plans.is_empty() {
        return Ok(plans);
    }
    let changed: BTreeSet<_> = nodes.iter().filter_map(|r| r["id"].as_str()).collect();
    tree.retain_mut(|row| {
        let Some(id) = row["id"].as_str() else {
            return true;
        };
        if let Some(old) = before.get(id) {
            *row = (*old).clone();
            true
        } else {
            !changed.contains(id)
        }
    });
    let old = crate::rollup::summaries(&tree)?;
    plans.retain(|p| {
        p["id"]
            .as_str()
            .and_then(|id| old.get(id))
            .is_none_or(|t| t["range"][1].is_null())
    });
    Ok(plans)
}

// Called once per committed change (including batches), after explicit snapshots
// are staged. Never infer a historical first date from an unrelated edit.
pub(crate) fn capture_first_dates(s: &Store, c: &Context, change: &Value) -> Result<(), Fault> {
    let after = change["after"].as_array().ok_or_else(Fault::storage)?;
    let before: BTreeMap<_, _> = change["before"]
        .as_array()
        .ok_or_else(Fault::storage)?
        .iter()
        .filter_map(|r| Some((r["id"].as_str()?, r)))
        .collect();
    let first_dates = |row: &Value| {
        dated(row)
            && !row["id"]
                .as_str()
                .and_then(|id| before.get(id))
                .is_some_and(|old| dated(old))
    };
    let mut projects = BTreeMap::<&str, Vec<&Value>>::new();
    for row in after {
        if !matches!(row["kind"].as_str(), Some("task" | "milestone")) || row["deleted"] == true {
            continue;
        }
        // A moved subtree can give a new ancestor its first range even when
        // the root of that subtree has no explicit dates of its own.
        let moved = before
            .get(text(&row["id"])?)
            .is_some_and(|old| old["parent"] != row["parent"]);
        if !moved && !first_dates(row) {
            continue;
        }
        projects
            .entry(text(&row["project"])?)
            .or_default()
            .push(row);
    }
    if projects.is_empty() {
        return Ok(());
    }
    let mut exists =
        s.db.prepare("SELECT EXISTS(SELECT 1 FROM snapshots WHERE baseline=? AND object_id=?)")?;
    for (project, nodes) in projects {
        let mut plans = first_parent_plans(s, project, &nodes, &before)?;
        for node in nodes.into_iter().filter(|node| first_dates(node)) {
            plans.push(plan(s, node, &json!({"range":node["parentRange"]}))?);
        }
        if plans.is_empty() {
            continue;
        }
        let mut rows = Vec::new();
        let base = match original(s, project)? {
            Some(id) => id,
            None => {
                rows.push(json!({"id":"","project":project,"original":true,"automatic":true,"name":"原始基线"}));
                fresh_id(s)?
            }
        };
        for mut item in plans {
            let id = text(&item["id"])?;
            if exists.query_row(params![base, id], |row| row.get::<_, bool>(0))? {
                continue;
            }
            item["automatic"] = json!(true);
            rows.push(item);
        }
        if !rows.is_empty() {
            let mut entry = json!({"base":base,"snapshots":rows});
            append(&s.db, c, &mut entry)?;
        }
    }
    Ok(())
}

// Modern headers own their versions. Older snapshots have no header and
// use their first member for ownership until pin_legacy runs.
fn versions(s: &Store, project: &str, first: Option<&str>) -> Result<Vec<Value>, Fault> {
    let mut q = s.db.prepare(
        "SELECT t.baseline, t.data->>'name', t.data->>'now'
         FROM snapshots t LEFT JOIN objects o ON o.id=t.object_id
         WHERE (t.object_id='' AND t.data->>'project'=?1)
            OR (t.data->>'project' IS NULL AND o.data->>'project'=?1
                AND t.rowid=(SELECT min(rowid) FROM snapshots h WHERE h.baseline=t.baseline)
                AND NOT EXISTS(SELECT 1 FROM snapshots h WHERE h.baseline=t.baseline AND h.object_id=''))
         ORDER BY t.baseline=?2 DESC, (SELECT min(rowid) FROM snapshots h WHERE h.baseline=t.baseline)"
    )?;
    Ok(q.query_map(params![project, first], |r| {
        let base: String = r.get(0)?;
        let name = r.get::<_,Option<String>>(1)?.unwrap_or_else(||base.clone());
        Ok(json!({"base":base,"name":name,"original":Some(base.as_str())==first,"now":r.get::<_,Option<String>>(2)?}))
    })?.collect::<Result<_,_>>()?)
}

// Only inspect versions in the authorized view scope. Never probe an
// arbitrary requested ID to distinguish unknown from inaccessible versions.
pub(crate) fn annotate(
    s: &Store,
    projects: &Value,
    rows: &mut [Value],
    bases: &Value,
) -> Result<Value, Fault> {
    let mut catalog = json!({});
    if !bases.is_null() && !bases.is_object() {
        return Err(Fault::invalid());
    }
    let mut stmt =
        s.db.prepare("SELECT object_id,data FROM snapshots WHERE baseline=? AND object_id<>''")?;
    let mut selected = std::collections::HashMap::new();
    for p in projects.as_array().ok_or_else(Fault::invalid)? {
        let project = text(p)?;
        let first = original(s, project)?;
        let options = versions(s, project, first.as_deref())?;
        let base = match bases.get(project) {
            Some(v) => Some(text(v)?),
            None => first.as_deref(),
        };
        if let Some(id) = base
            && !options.iter().any(|v| v["base"] == id)
        {
            return Err(Fault::new("PROJECT_MISMATCH", "项目中没有这份基线"));
        }
        catalog[project] = Value::Array(options);
        let Some(base) = base else {
            continue;
        };
        let mut items = std::collections::HashMap::new();
        let mut cursor = stmt.query([base])?;
        while let Some(record) = cursor.next()? {
            items.insert(record.get::<_, String>(0)?, decode(record.get(1)?)?);
        }
        selected.insert(project, items);
    }
    for row in rows {
        if !matches!(row["kind"].as_str(), Some("task" | "milestone")) {
            continue;
        }
        let Some(old) = selected
            .get(text(&row["project"])?)
            .and_then(|items| items.get(row["id"].as_str()?))
        else {
            continue;
        };
        for field in ["start", "end"] {
            row["baseline"][field] = old[field].clone();
        }
        if !old["end"].is_null() {
            let end = crate::calendar::date(&old["end"])?;
            for (key, out) in [("end", "delta"), ("actualEnd", "actualDelta")] {
                let date = if key == "end"
                    && (row["summary"]["hasChildren"] == true || !row["parentRange"].is_null())
                {
                    &row["summary"]["range"][1]
                } else {
                    &row[key]
                };
                if !date.is_null() {
                    row[out] = json!((crate::calendar::date(date)? - end).whole_days());
                }
            }
        }
    }
    Ok(catalog)
}
