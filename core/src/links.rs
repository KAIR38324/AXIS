use crate::{Fault, Store, calendar, rollup, tree};
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};

fn string(v: &Value) -> Result<&str, Fault> {
    v.as_str()
        .filter(|s| !s.trim().is_empty())
        .ok_or_else(Fault::invalid)
}
fn live(s: &Store, id: &Value, kind: &str) -> Result<Value, Fault> {
    let row = s.get(string(id)?)?;
    if row["kind"] != kind || row["deleted"] == true || row["archived"] == true {
        return Err(Fault::invalid());
    }
    Ok(row)
}
// Keep a single stored B.dependencies = [A]. Resolve both ends for the
// current rows, even when the other task is filtered out or in another project.
pub(crate) fn annotate_dependencies(
    s: &Store,
    rows: &mut [Value],
    allowed: &Value,
) -> Result<(), Fault> {
    let allowed = allowed.as_array().ok_or_else(Fault::invalid)?;
    let all = allowed.iter().any(|id| id == "*");
    let indices: std::collections::HashMap<String, usize> = rows
        .iter()
        .enumerate()
        .filter(|(_, r)| r["kind"] == "task")
        .filter_map(|(i, r)| Some((r["id"].as_str()?.to_owned(), i)))
        .collect();
    if indices.is_empty() {
        return Ok(());
    }
    let mut q = s.db.prepare(
        "SELECT a.id,a.data->>'name',ap.id,b.id,b.data->>'name',bp.id
         FROM objects b JOIN json_each(b.data,'$.dependencies') d
         JOIN objects a ON a.id=d.value
         JOIN objects ap ON ap.id=a.data->>'project'
         JOIN objects bp ON bp.id=b.data->>'project'
         WHERE b.data->>'kind'='task' AND a.data->>'kind'='task'
         AND a.data->>'deleted' IS NOT 1 AND b.data->>'deleted' IS NOT 1
         AND a.data->>'archived' IS NOT 1 AND b.data->>'archived' IS NOT 1
         AND ap.data->>'deleted' IS NOT 1 AND bp.data->>'deleted' IS NOT 1
         AND ap.data->>'archived' IS NOT 1 AND bp.data->>'archived' IS NOT 1",
    )?;
    let mut edges = q.query([])?;
    while let Some(edge) = edges.next()? {
        let a: String = edge.get(0)?;
        let b: String = edge.get(3)?;
        if !all {
            let from: String = edge.get(2)?;
            let to: String = edge.get(5)?;
            if !allowed.iter().any(|p| p == &from) || !allowed.iter().any(|p| p == &to) {
                continue;
            }
        }
        for (id, field, peer, col) in [(&a, "successors", &b, 4), (&b, "predecessors", &a, 1)] {
            if let Some(&i) = indices.get(id) {
                let name: Option<String> = edge.get(col)?;
                let list = &mut rows[i][field];
                if list.is_null() {
                    *list = json!([]);
                }
                list.as_array_mut()
                    .ok_or_else(Fault::storage)?
                    .push(json!({"id":peer,"name":name.as_deref().unwrap_or(peer)}));
            }
        }
    }
    Ok(())
}

fn view(mut row: Value) -> Value {
    row["date"] = row["end"].clone();
    row["days"] = json!(0);
    row
}
fn set_date(row: &mut Value, d: &Value) -> Result<(), Fault> {
    calendar::date(d)?;
    row["end"] = d.clone();
    Ok(())
}

// A milestone must never extend its own binding target.
fn tasks(s: &Store, p: &str) -> Result<Vec<Value>, Fault> {
    let mut rows = tree::nodes(s, p, None)?;
    rows.retain(|r| r["kind"] != "milestone");
    Ok(rows)
}
fn resolve(row: &mut Value, summary: Option<&Value>) {
    let obj = row.as_object_mut().unwrap();
    obj.remove("pending");
    obj.remove("invalid");
    if let Some(target) = summary {
        let index = usize::from(row["edge"] == "end");
        row["end"] = target["range"][index].clone();
        if row["end"].is_null() {
            row["pending"] = json!(true);
        }
    } else {
        row["invalid"] = json!(true);
    }
}

// Merge only changed bindings into the original draft, preserving its undo image.
pub fn refresh(s: &Store, mut change: Value) -> Result<Value, Fault> {
    let after = change["after"].as_array().ok_or_else(Fault::invalid)?;
    let mut projects = BTreeSet::new();
    let mut missing = vec![];
    let mut change_projects = BTreeSet::new();
    let mut slots = BTreeMap::new();
    let mut created_bindings = BTreeMap::new();
    for (i, row) in after.iter().enumerate() {
        slots.insert(string(&row["id"])?.to_owned(), i);
        if let Some(target) = row["bind"].as_str() {
            created_bindings.insert(string(&row["id"])?.to_owned(), (i, target.to_owned()));
        }
        if row["kind"] == "task" || row["kind"] == "stage" {
            projects.insert(string(&row["project"])?.to_owned());
        }
    }
    // A separately restored milestone may have missed target changes while trashed.
    for old in change["before"].as_array().ok_or_else(Fault::invalid)? {
        created_bindings.remove(string(&old["id"])?);
        if matches!(old["kind"].as_str(), Some("task" | "stage"))
            && let Some(i) = slots.get(string(&old["id"])?)
            && after[*i]["project"] != old["project"]
        {
            projects.insert(string(&old["project"])?.to_owned());
        }
        if old["deleted"] == true
            && let Some(id) = old["bind"].as_str()
            && let Some(i) = slots.get(string(&old["id"])?)
            && after[*i]["deleted"] != true
        {
            if let Some(p) = target_project(s, id)? {
                projects.insert(p.clone());
                change_projects.insert(p);
            } else {
                missing.push(*i);
            }
        }
    }
    for (_, target) in created_bindings.values() {
        if let Some(p) = target_project(s, target)? {
            projects.insert(p.clone());
            change_projects.insert(p);
        }
    }
    for i in missing {
        resolve(&mut change["after"][i], None);
    }
    if !change_projects.is_empty() {
        for p in change["linkedProjects"].as_array().into_iter().flatten() {
            change_projects.insert(string(p)?.to_owned());
        }
        change["linkedProjects"] = json!(change_projects);
    }
    // Bindings still join the old owner until commit. Resolve their target by
    // stable ID against the staged summaries of both projects.
    let mut old = BTreeMap::new();
    let mut new = BTreeMap::new();
    for p in &projects {
        let mut rows = tasks(s, p)?;
        old.extend(rollup::summaries(&rows)?);
        rows.retain(|r| !slots.contains_key(r["id"].as_str().unwrap_or_default()));
        rows.extend(
            change["after"]
                .as_array()
                .unwrap()
                .iter()
                .filter(|r| {
                    r["project"] == *p && matches!(r["kind"].as_str(), Some("task" | "stage"))
                })
                .cloned(),
        );
        new.extend(rollup::summaries(&rows)?);
    }
    for (i, target) in created_bindings.into_values() {
        resolve(&mut change["after"][i], new.get(&target));
    }
    for p in projects {
        let mut stmt=s.db.prepare("SELECT n.data FROM objects n JOIN objects t ON t.id=n.data->>'bind' WHERE n.data->>'kind'='milestone' AND t.data->>'project'=?1")?;
        for data in stmt.query_map([&p], |r| r.get::<_, String>(0))? {
            let original: Value = serde_json::from_str(&data?).map_err(|_| Fault::storage())?;
            let slot = slots.get(string(&original["id"])?);
            let current = slot.map_or(&original, |i| &change["after"][*i]);
            if current["deleted"] == true
                || current["archived"] == true
                || current["bind"].is_null()
            {
                continue;
            }
            let id = string(&current["bind"])?;
            if old.get(id).map(|v| &v["range"]) == new.get(id).map(|v| &v["range"])
                && original["deleted"] != true
            {
                continue;
            }
            let mut next = current.clone();
            resolve(&mut next, new.get(id));
            if next == *current {
                continue;
            }
            if let Some(i) = slot {
                change["after"][*i] = next;
            } else {
                change["affected"]
                    .as_array_mut()
                    .ok_or_else(Fault::invalid)?
                    .push(original["id"].clone());
                change["before"]
                    .as_array_mut()
                    .ok_or_else(Fault::invalid)?
                    .push(original);
                change["after"].as_array_mut().unwrap().push(next);
            }
        }
    }
    Ok(change)
}

fn target_project(s: &Store, id: &str) -> Result<Option<String>, Fault> {
    use rusqlite::OptionalExtension;
    Ok(s.db
        .query_row(
            "SELECT data->>'project' FROM objects WHERE id=?",
            [id],
            |r| r.get(0),
        )
        .optional()?)
}

pub fn links(s: &Store, req: &Value) -> Result<Value, Fault> {
    let a = &req["args"];
    let op = string(&req["op"])?;
    if op == "node.list" {
        let parent = a.get("parent").map(string).transpose()?;
        let owner = parent.map(|id| s.get(id)).transpose()?;
        let project = match &owner {
            Some(row) if row["kind"] == "project" => string(&row["id"])?,
            Some(row) => string(&row["project"])?,
            None => string(&a["project"])?,
        };
        let nodes: Vec<_> = tree::nodes(s, project, parent)?
            .into_iter()
            .filter(|row| {
                row["kind"] == "milestone" && row["deleted"] != true && row["archived"] != true
            })
            .map(view)
            .collect();
        return Ok(json!({"nodes":nodes}));
    }
    if op == "dependency.set" {
        let mut source = live(s, &a["id"], "task")?;
        let target = live(s, &a["target"], "task")?;
        if source["id"] == target["id"] {
            return Err(Fault::invalid());
        }
        let enabled = a
            .get("enabled")
            .unwrap_or(&Value::Bool(true))
            .as_bool()
            .ok_or_else(Fault::invalid)?;
        let old = source.clone();
        let ids = source
            .as_object_mut()
            .unwrap()
            .entry("dependencies")
            .or_insert(json!([]))
            .as_array_mut()
            .ok_or_else(Fault::invalid)?;
        ids.retain(|id| id != &target["id"]);
        if enabled {
            ids.push(target["id"].clone())
        }
        return Ok(
            json!({"linkedProjects":[target["project"]],"before":[old],"after":[source],"affected":[a["id"]],"result":{"id":a["id"],"target":a["target"],"enabled":enabled}}),
        );
    }
    let mut before = vec![];
    let mut row = if op == "node.create" {
        let id: String =
            s.db.query_row("SELECT lower(hex(randomblob(16)))", [], |r| r.get(0))?;
        let mut row = json!({"id":id,"kind":"milestone","name":string(&a["name"])?,"minutes":0});
        tree::place(s, &mut row, a)?;
        set_date(&mut row, &a["date"])?;
        if let Some(actual) = a.get("actualEnd") {
            calendar::date(actual)?;
            row["actualEnd"] = actual.clone();
        }
        row
    } else {
        let old = live(s, &a["id"], "milestone")?;
        before.push(old.clone());
        old
    };
    match op {
        "node.create" => {}
        "node.bind" => {
            let target = live(s, &a["target"], "task")?;
            if !matches!(a["edge"].as_str(), Some("start" | "end")) {
                return Err(Fault::invalid());
            }
            let summaries = rollup::summaries(&tasks(s, string(&target["project"])?)?)?;
            row["bind"] = target["id"].clone();
            row["edge"] = a["edge"].clone();
            resolve(&mut row, summaries.get(string(&target["id"])?));
        }
        "node.detach" | "node.move" => {
            if op == "node.move" {
                if !row["bind"].is_null() && a["detach"] != true {
                    return Err(Fault::new("DETACH_REQUIRED", "请先解除绑定"));
                }
                set_date(&mut row, &a["date"])?;
            }
            for key in ["bind", "edge", "pending", "invalid"] {
                row.as_object_mut().unwrap().remove(key);
            }
        }
        _ => return Err(Fault::invalid()),
    }
    let mut projects = BTreeSet::new();
    for n in before.iter().chain([&row]) {
        if let Some(id) = n["bind"].as_str()
            && let Some(p) = target_project(s, id)?
        {
            projects.insert(p);
        }
    }
    Ok(
        json!({"linkedProjects":projects,"before":before,"after":[row],"affected":[row["id"]],"result":view(row)}),
    )
}
