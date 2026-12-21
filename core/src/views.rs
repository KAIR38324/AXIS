use crate::{Context, Fault, Store, commit, fields};
use rusqlite::OptionalExtension;
use serde_json::{Value, json};
use std::collections::{BTreeSet, HashMap};

fn string(v: &Value) -> Result<&str, Fault> {
    v.as_str()
        .filter(|s| !s.trim().is_empty())
        .ok_or_else(Fault::invalid)
}
fn load(s: &Store, id: &str) -> Result<Value, Fault> {
    let data: Option<String> =
        s.db.query_row("SELECT data FROM saved_views WHERE id=?", [id], |r| {
            r.get(0)
        })
        .optional()?;
    data.map(|d| serde_json::from_str(&d).map_err(|_| Fault::storage()))
        .unwrap_or(Ok(Value::Null))
}
pub(crate) fn stage(s: &Store, d: &Value) -> Result<(), Fault> {
    let next = &d["after"];
    let id = string(if next.is_null() {
        &d["before"]["id"]
    } else {
        &next["id"]
    })?;
    if load(s, id)? != d["before"] {
        return Err(Fault::new("CONFLICT", "视图已修改"));
    }
    if next.is_null() {
        s.db.execute("DELETE FROM saved_views WHERE id=?", [id])?;
    } else {
        s.db.execute(
            "INSERT INTO saved_views VALUES (?,?) ON CONFLICT(id) DO UPDATE SET data=excluded.data",
            [id, &next.to_string()],
        )?;
    }
    Ok(())
}

// Dynamic membership cannot be inferred safely from a historical receipt.
pub(crate) fn check_write(c: &Context, v: &Value) -> Result<(), Fault> {
    if v.get("sets").is_some() || v["kind"] == "history" {
        return commit::require_all(c);
    }
    let scope = json!({"project":v["project"],"projects":v["projects"]});
    commit::check_object(c, &scope)
}
pub(crate) fn command(s: &Store, c: &Context, r: &Value) -> Result<Value, Fault> {
    let mut req = crate::timed(c, r);
    req["allowed"] = json!(c.projects);
    views(s, &req)
}

fn scope(s: &Store, v: &Value, allowed: &Value, saved: bool) -> Result<Value, Fault> {
    let all = allowed.as_array().is_some_and(|a| a.contains(&json!("*")));
    let forbidden = || Fault::new("FORBIDDEN", "没有访问权限");
    if v["kind"] == "history" && !all {
        return Err(forbidden());
    }
    let mut a = json!({});
    if let Some(p) = v.get("project") {
        if v.get("projects").is_some() || v.get("sets").is_some() {
            return Err(Fault::invalid());
        }
        a["projects"] = json!([string(p)?]);
    }
    if let Some(p) = v.get("projects") {
        a["projects"] = p.clone();
    }
    if let Some(sets) = v.get("sets") {
        a["sets"] = sets.clone();
        for id in sets.as_array().ok_or_else(Fault::invalid)? {
            let g = s.get(string(id)?)?;
            if g["kind"] != "group" {
                return Err(Fault::invalid());
            }
            if !all
                && g["projects"]
                    .as_array()
                    .ok_or_else(Fault::invalid)?
                    .iter()
                    .any(|p| !allowed.as_array().is_some_and(|list| list.contains(p)))
            {
                return Err(forbidden());
            }
        }
    }
    if !all {
        let permitted = allowed.as_array().ok_or_else(forbidden)?;
        if a == json!({}) {
            if saved {
                return Err(forbidden());
            }
            a["projects"] = allowed.clone();
        }
        if let Some(ids) = a.get("projects")
            && ids
                .as_array()
                .ok_or_else(Fault::invalid)?
                .iter()
                .any(|p| !permitted.contains(p))
        {
            return Err(forbidden());
        }
    }
    Ok(a)
}

fn merge(mut config: Value, patch: &Value) -> Result<Value, Fault> {
    let obj = config.as_object_mut().ok_or_else(Fault::invalid)?;
    if ["project", "projects", "sets"]
        .iter()
        .any(|k| patch.get(k).is_some())
    {
        for k in ["project", "projects", "sets"] {
            obj.remove(k);
        }
    }
    obj.extend(patch.as_object().ok_or_else(Fault::invalid)?.clone());
    Ok(config)
}
pub fn views(s: &Store, r: &Value) -> Result<Value, Fault> {
    let a = &r["args"];
    let allowed = &r["allowed"];
    let op = string(&r["op"])?;
    if op == "view.list" {
        let mut stmt =
            s.db.prepare("SELECT data FROM saved_views ORDER BY rowid")?;
        let mut list = vec![];
        for d in stmt.query_map([], |r| r.get::<_, String>(0))? {
            let v: Value = serde_json::from_str(&d?).map_err(|_| Fault::storage())?;
            match scope(s, &v, allowed, true) {
                Ok(_) => list.push(v),
                Err(e) if e.code == "FORBIDDEN" || e.code == "NOT_FOUND" => (),
                Err(e) => return Err(e),
            }
        }
        return Ok(json!({"views":list}));
    }
    let mut old = if let Some(id) = a.get("id") {
        load(s, string(id)?)?
    } else {
        Value::Null
    };
    if !old.is_null() {
        scope(s, &old, allowed, true)?;
    } else if op != "view.save" && (op != "view.read" || a.get("id").is_some()) {
        return Err(Fault::new("NOT_FOUND", "视图不存在"));
    }
    if op == "view.read" {
        let mut config = if old.is_null() { a.clone() } else { old };
        config
            .as_object_mut()
            .ok_or_else(Fault::invalid)?
            .remove("overrides");
        if let Some(p) = a.get("overrides") {
            if p.get("id").is_some() {
                return Err(Fault::invalid());
            }
            config = merge(config, p)?;
        }
        let selection = a.get("selected").cloned().unwrap_or_default();
        config
            .as_object_mut()
            .ok_or_else(Fault::invalid)?
            .remove("selected");
        return read(s, r, config, selection);
    }
    let next = match op {
        "view.save" => {
            if a.get("overrides").is_some() || a.get("selected").is_some() {
                return Err(Fault::invalid());
            }
            let mut v = merge(
                if old.is_null() {
                    json!({})
                } else {
                    old.clone()
                },
                a,
            )?;
            if v.get("id").is_none() {
                v["id"] = json!(format!("view-{}", s.revision()? + 1));
            }
            v
        }
        "view.copy" => {
            let mut copy = old.take();
            copy["id"] = match a.get("newId") {
                Some(id) => id.clone(),
                None => json!(format!("view-{}", s.revision()? + 1)),
            };
            if let Some(n) = a.get("name") {
                copy["name"] = json!(string(n)?)
            }
            copy
        }
        "view.delete" => Value::Null,
        _ => return Err(Fault::invalid()),
    };
    if !next.is_null() {
        validate(&next)?;
        range(&next, crate::allocation::today(r)?)?;
        scope(s, &next, allowed, true)?;
    }
    let result = if next.is_null() {
        json!({"id":old["id"],"deleted":true})
    } else {
        next.clone()
    };
    Ok(
        json!({"before":[],"after":[],"affected":[],"viewDelta":{"before":old,"after":next},"result":result}),
    )
}

fn field(v: &Value) -> Result<&str, Fault> {
    string(v.get("field").unwrap_or(v))
}
fn validate(v: &Value) -> Result<(), Fault> {
    if let Some(id) = v.get("id") {
        string(id)?;
    }
    if let Some(n) = v.get("name") {
        string(n)?;
    }
    if !matches!(
        v["kind"].as_str().unwrap_or("gantt"),
        "gantt" | "table" | "day" | "milestones" | "history"
    ) {
        return Err(Fault::invalid());
    }
    if v.get("where").is_some() && !v["where"].is_object() {
        return Err(Fault::invalid());
    }
    for k in ["group", "sort", "columns"] {
        if let Some(items) = v.get(k) {
            let items = items.as_array().ok_or_else(Fault::invalid)?;
            if k == "group" && items.len() > 16 {
                return Err(Fault::invalid());
            }
            let mut seen = BTreeSet::new();
            for item in items {
                let name = field(item)?;
                if k == "group" && !seen.insert(name) {
                    return Err(Fault::invalid());
                }
            }
        }
    }
    Ok(())
}
fn range(v: &Value, now: time::Date) -> Result<Value, Fault> {
    let (start, end) = match v.get("range") {
        None | Some(Value::Null) => return Ok(Value::Null),
        Some(x) if x == "thisWeek" => {
            let start = now
                .checked_sub(time::Duration::days(
                    now.weekday().number_days_from_monday().into(),
                ))
                .ok_or_else(Fault::invalid)?;
            (
                start,
                start
                    .checked_add(time::Duration::days(6))
                    .ok_or_else(Fault::invalid)?,
            )
        }
        Some(x) if x == "today" => (now, now),
        Some(x) => (
            crate::calendar::date(&x["start"])?,
            crate::calendar::date(&x["end"])?,
        ),
    };
    if start > end {
        return Err(Fault::invalid());
    }
    Ok(json!({"start":start.to_string(),"end":end.to_string()}))
}
fn source(
    s: &Store,
    r: &Value,
    v: &Value,
    a: Value,
    totals: &mut Value,
) -> Result<(Value, Vec<Value>), Fault> {
    let mut tree = crate::tree::tree(s, &json!({"op":"tree.list","args":a}))?;
    let projects = tree["projects"].take();
    let mut rows = vec![];
    match v["kind"].as_str() {
        Some("day") => {
            let date = v
                .get("date")
                .cloned()
                .unwrap_or(json!(crate::allocation::today(r)?.to_string()));
            let data = crate::daily::daily(
                s,
                &json!({"op":"daily","allowed":projects,"args":{"date":date},"now":r["now"]}),
            )?;
            for x in data["items"].as_array().ok_or_else(Fault::storage)? {
                let mut row = s.get(string(&x["id"])?)?;
                row["daily"] = x.clone();
                row["date"] = date.clone();
                row["direct"] = x["min"].clone();
                rows.push(row);
            }
        }
        Some("history") => {
            let data = crate::history::history(s, &json!({"op":"history"}))?;
            for event in data["events"].as_array().ok_or_else(Fault::storage)? {
                let mut row = event.clone();
                row["id"] = event["opId"].clone();
                row["date"] = json!(event["now"].as_str().and_then(|s| s.get(..10)));
                rows.push(row);
            }
        }
        Some("milestones") => {
            for project in projects.as_array().ok_or_else(Fault::storage)? {
                let data =
                    crate::links::links(s, &json!({"op":"node.list","args":{"project":project}}))?;
                rows.extend_from_slice(data["nodes"].as_array().ok_or_else(Fault::storage)?);
            }
        }
        _ => {
            let nodes = tree["rows"].as_array_mut().ok_or_else(Fault::storage)?;
            let count = nodes.len();
            if r["args"]["portfolio"] == true {
                for id in projects.as_array().ok_or_else(Fault::storage)? {
                    nodes.push(json!({"id":id,"kind":"project"}));
                }
            }
            let mut summary = crate::rollup::summaries(nodes)?;
            for project in nodes.drain(count..) {
                let id = string(&project["id"])?;
                totals[id] = summary.remove(id).ok_or_else(Fault::storage)?;
            }
            for mut row in nodes.drain(..) {
                let total = &summary[string(&row["id"])?];
                row["direct"] = total["direct"].clone();
                row["summary"] = total.clone();
                rows.push(row);
            }
        }
    }
    Ok((projects, rows))
}
fn value<'a>(row: &'a Value, k: &str) -> &'a Value {
    row["fields"].get(k).map(|v| &v["raw"]).unwrap_or(&row[k])
}
fn matches_value(actual: &Value, want: &Value) -> bool {
    actual == want
        || want
            .as_array()
            .is_some_and(|items| items.iter().any(|x| matches_value(actual, x)))
        || actual.as_array().is_some_and(|items| items.contains(want))
}
fn compare(a: &Value, b: &Value) -> std::cmp::Ordering {
    match (a.as_f64(), b.as_f64()) {
        (Some(x), Some(y)) => x.total_cmp(&y),
        _ => a.to_string().cmp(&b.to_string()),
    }
}
// A single budget covers all branches, including intermediate groups.
struct GroupBudget {
    groups: usize,
    members: usize,
}

fn consume(remaining: &mut usize) -> Result<(), Fault> {
    *remaining = remaining
        .checked_sub(1)
        .ok_or_else(|| Fault::new("LIMIT", "分组结果过大，请减少分组层级或缩小范围"))?;
    Ok(())
}

fn groups(rows: &[&Value], keys: &[&str], budget: &mut GroupBudget) -> Result<Vec<Value>, Fault> {
    let Some((k, rest)) = keys.split_first() else {
        return Ok(vec![]);
    };
    let mut buckets: Vec<(&Value, Vec<&Value>)> = vec![];
    let mut index = HashMap::new();
    for &row in rows {
        let val = value(row, k);
        let keys = match val.as_array() {
            Some(a) if a.is_empty() => std::slice::from_ref(&Value::Null),
            Some(a) => a.as_slice(),
            None => std::slice::from_ref(val),
        };
        for key in keys {
            let pos = match index.entry(key) {
                std::collections::hash_map::Entry::Occupied(e) => *e.get(),
                std::collections::hash_map::Entry::Vacant(e) => {
                    consume(&mut budget.groups)?;
                    buckets.push((key, vec![]));
                    *e.insert(buckets.len() - 1)
                }
            };
            let members = &mut buckets[pos].1;
            if members.last().is_none_or(|last| last["id"] != row["id"]) {
                consume(&mut budget.members)?;
                members.push(row);
            }
        }
    }
    buckets.into_iter().map(|(key,members)|{
        let ids:Vec<_>=members.iter().map(|r|&r["id"]).collect();
        let minutes=members.iter().map(|r|r["direct"].as_i64().unwrap_or(0)).sum::<i64>();
        let children=groups(&members,rest,budget)?;
        Ok(json!({"field":k,"key":key,"ids":ids,"count":ids.len(),"minutes":minutes,"groups":children}))
    }).collect()
}

fn decorate(
    s: &Store,
    row: &mut Value,
    requested: &BTreeSet<&str>,
    v: &Value,
) -> Result<(), Fault> {
    for &k in requested {
        if row.get(k).is_some()
            && !matches!(
                k,
                "project"
                    | "projectPriority"
                    | "owner"
                    | "labels"
                    | "stage"
                    | "manualColor"
                    | "status"
                    | "progress"
                    | "priority"
            )
        {
            continue;
        }
        match fields::resolve(s, row, k) {
            Ok(result) => row["fields"][k] = result,
            // A project-local column has no value in other projects.
            Err(e) if e.code == "NOT_FOUND" => (),
            Err(e) => return Err(e),
        }
    }
    row["color"] = row["manualColor"].clone();
    if let Some(color) = v.get("color") {
        let args = json!({"id":row["id"],"field":field(color)?,"colors":color["colors"]});
        match fields::fields(s, &json!({"op":"color.resolve","args":args})) {
            Ok(result) => row["color"] = result["color"].clone(),
            Err(e) if e.code == "NOT_FOUND" => (),
            Err(e) => return Err(e),
        }
    }
    Ok(())
}

fn read(s: &Store, r: &Value, v: Value, selected: Value) -> Result<Value, Fault> {
    validate(&v)?;
    let a = scope(s, &v, &r["allowed"], false)?;
    let range = range(&v, crate::allocation::today(r)?)?;
    let mut totals = json!({});
    let (projects, mut rows) = source(s, r, &v, a, &mut totals)?;
    let mut requested = BTreeSet::new();
    let mut group = vec![];
    let mut sort = vec![];
    for k in ["columns", "group", "sort"] {
        for item in v[k].as_array().into_iter().flatten() {
            let f = field(item)?;
            requested.insert(f);
            if k == "group" {
                group.push(f);
            }
            if k == "sort" {
                sort.push((f, item["desc"] == true));
            }
        }
    }
    if let Some(filters) = v["where"].as_object() {
        requested.extend(filters.keys().map(String::as_str));
    }
    if v["kind"] != "history" {
        for row in &mut rows {
            decorate(s, row, &requested, &v)?;
        }
    }
    rows.retain(|row| {
        if !range.is_null() {
            let day = row["date"].as_str();
            let start = day
                .or(row["start"].as_str())
                .or(row["summary"]["range"][0].as_str());
            let end = day
                .or(row["end"].as_str())
                .or(row["summary"]["range"][1].as_str());
            if start
                .or(end)
                .is_none_or(|d| Some(d) > range["end"].as_str())
                || end.or(start) < range["start"].as_str()
            {
                return false;
            }
        }
        v["where"]
            .as_object()
            .is_none_or(|filters| filters.iter().all(|(k, w)| matches_value(value(row, k), w)))
    });
    if r["args"]["relations"] == true {
        crate::links::annotate_dependencies(s, &mut rows, &r["allowed"])?;
    }
    let versions = if r["args"]["compare"] == true
        && matches!(
            v["kind"].as_str().unwrap_or("gantt"),
            "gantt" | "table" | "milestones"
        ) {
        Some(crate::baseline::annotate(
            s,
            &projects,
            &mut rows,
            &r["args"]["bases"],
        )?)
    } else {
        None
    };
    rows.sort_by(|a, b| {
        for &(key, desc) in &sort {
            let cmp = compare(value(a, key), value(b, key));
            if !cmp.is_eq() {
                return if desc { cmp.reverse() } else { cmp };
            }
        }
        std::cmp::Ordering::Equal
    });
    let selected = rows.iter().find(|r| r["id"] == selected).map(|r| &r["id"]);
    let minutes = rows.iter().try_fold(0i64, |sum, r| {
        sum.checked_add(r["direct"].as_i64().unwrap_or(0))
            .ok_or_else(Fault::invalid)
    })?;
    let grouped = groups(
        &rows.iter().collect::<Vec<_>>(),
        &group,
        &mut GroupBudget {
            groups: 4096,
            members: 65536,
        },
    )?;
    let mut result = json!({"projects":projects,"config":v,"range":range,"rows":rows,"count":rows.len(),"minutes":minutes,"groups":grouped,"selected":selected});
    if r["args"]["portfolio"] == true {
        result["totals"] = totals;
    }
    if let Some(versions) = versions {
        result["versions"] = versions;
    }
    Ok(result)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn shared_group_budget() {
        let row = json!({"id":"one","a":[1,2],"b":[3,4]});
        let other = json!({"id":"two","a":[1,2],"b":[3,4]});
        let run = |groups_left, members| {
            groups(
                &[&row, &other],
                &["a", "b"],
                &mut GroupBudget {
                    groups: groups_left,
                    members,
                },
            )
        };
        assert!(run(6, 12).is_ok());
        assert_eq!(run(5, 12).unwrap_err().code, "LIMIT");
        assert_eq!(run(6, 11).unwrap_err().code, "LIMIT");
    }
}
