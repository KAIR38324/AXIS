use crate::{
    Fault, Store, allocation,
    calendar::{Calendar, date},
    rollup, tree,
};
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};
use time::Duration;

fn name(v: &Value) -> Result<&str, Fault> {
    v.as_str().ok_or_else(Fault::invalid)
}
fn translated(v: &Value, days: i64) -> Result<Value, Fault> {
    let d = date(v)?
        .checked_add(Duration::days(days))
        .filter(|d| d.year() >= 0)
        .ok_or_else(Fault::invalid)?;
    Ok(json!(d.to_string()))
}
fn translate(row: &mut Value, days: i64) -> Result<(), Fault> {
    allocation::normalize_manual(row)?;
    for key in ["start", "end"] {
        if !row[key].is_null() {
            row[key] = translated(&row[key], days)?;
        }
    }
    if let Some(range) = row["parentRange"].as_array_mut() {
        for d in range {
            *d = translated(d, days)?;
        }
    }
    for key in ["locks", "blocks"] {
        if let Some(map) = row[key].as_object_mut() {
            for (day, n) in std::mem::take(map) {
                map.insert(name(&translated(&json!(day), days)?)?.to_owned(), n);
            }
        }
    }
    // Past automatic shares belong to the old schedule. Rebuild from the new locks.
    row["reserved"] = json!({});
    Ok(())
}

fn bounds(row: &mut Value, a: &Value, unschedule: bool, removed: &mut Value) -> Result<(), Fault> {
    allocation::normalize_manual(row)?;
    if unschedule {
        row["start"] = Value::Null;
        row["end"] = Value::Null;
        row["locks"] = json!({});
        row["reserved"] = json!({});
    } else {
        if a.get("start").is_some() || a.get("end").is_some() {
            if a.get("edge").is_some() || a.get("date").is_some() {
                return Err(Fault::invalid());
            }
            row["start"] = a["start"].clone();
            row["end"] = a["end"].clone();
        } else {
            let edge = match name(&a["edge"])? {
                "start" | "left" => "start",
                "end" | "right" => "end",
                _ => return Err(Fault::invalid()),
            };
            row[edge] = a["date"].clone();
        }
        if date(&row["start"])? > date(&row["end"])? {
            return Err(Fault::invalid());
        }
    }
    let start = row["start"].clone();
    let end = row["end"].clone();
    if let Some(slots) = row["blocks"].as_object_mut() {
        slots.retain(|day, v| {
            let keep = !unschedule
                && day.as_str() >= start.as_str().unwrap_or_default()
                && day.as_str() <= end.as_str().unwrap_or_default();
            if !keep {
                removed[day] = v.clone();
            }
            keep
        });
    }
    Ok(())
}

pub fn shift(s: &Store, req: &Value) -> Result<Value, Fault> {
    let a = &req["args"];
    let op = name(&req["op"])?;
    let moving = op == "shift";
    let days = if moving {
        a["days"]
            .as_i64()
            .filter(|d| d.unsigned_abs() < 4_000_000)
            .ok_or_else(Fault::invalid)?
    } else {
        0
    };
    let ids = if moving {
        a["ids"]
            .as_array()
            .filter(|v| !v.is_empty())
            .ok_or_else(Fault::invalid)?
            .as_slice()
    } else {
        std::slice::from_ref(&a["id"])
    };
    let mut projects = BTreeSet::new();
    let mut selected = BTreeSet::new();
    for id in ids {
        let key = name(id)?;
        let row = s.get(key)?;
        if row["deleted"] == true || row["archived"] == true {
            return Err(Fault::invalid());
        }
        match name(&row["kind"])? {
            "group" if moving => {
                for p in row["projects"].as_array().ok_or_else(Fault::invalid)? {
                    projects.insert(name(p)?.to_owned());
                    selected.insert(name(p)?.to_owned());
                }
            }
            "project" if moving => {
                projects.insert(key.to_owned());
            }
            "task" | "stage" | "milestone" => {
                projects.insert(name(&row["project"])?.to_owned());
            }
            _ => return Err(Fault::invalid()),
        }
        selected.insert(key.to_owned());
    }
    let mut rows = vec![];
    for p in projects {
        let project = s.get(&p)?;
        if project["deleted"] == true || project["archived"] == true {
            return Err(Fault::invalid());
        }
        rows.push(project);
        rows.extend(
            tree::nodes(s, &p, None)?
                .into_iter()
                .filter(|v| v["deleted"] != true && v["archived"] != true),
        );
    }
    let mut children: BTreeMap<&str, Vec<&str>> = BTreeMap::new();
    for row in &rows {
        if let Some(p) = row["parent"].as_str().or(row["project"].as_str()) {
            children.entry(p).or_default().push(name(&row["id"])?);
        }
    }
    if moving {
        let mut pending: Vec<_> = selected.iter().cloned().collect();
        while let Some(id) = pending.pop() {
            if let Some(branch) = children.get(id.as_str()) {
                for &child in branch {
                    if selected.insert(child.to_owned()) {
                        pending.push(child.to_owned())
                    }
                }
            }
        }
    }
    let cal = Calendar::load(s)?;
    let today = allocation::today(req)?;
    let mut before = vec![];
    let mut after = vec![];
    let mut affected = vec![];
    let mut fixed = 0;
    let mut removed = json!({});
    let old = rollup::summaries(&rows)?;
    for row in &mut rows {
        let id = name(&row["id"])?.to_owned();
        if !selected.contains(&id) {
            continue;
        }
        if row["kind"] == "milestone"
            || row["completed"] == true
            || row["progress"] == 100
            || row["status"] == "done"
        {
            if !moving {
                return Err(Fault::parameter(
                    "id",
                    "里程碑改期请用 node_move，已完成任务改期需先 reopen",
                ));
            }
            if row["bind"].is_null() {
                fixed += 1;
            }
            continue;
        }
        let mut next = row.clone();
        if moving {
            if old[&id]["range"].is_null() {
                fixed += 1;
                continue;
            }
            if days == 0
                || (row["start"].is_null()
                    && row["end"].is_null()
                    && row["parentRange"].is_null()
                    && ["manual", "locks", "blocks"]
                        .iter()
                        .all(|k| row[*k].as_object().is_none_or(|m| m.is_empty())))
            {
                continue;
            }
            translate(&mut next, days)?;
        } else {
            if row["kind"] != "task" || old[&id]["hasTaskChildren"] == true {
                return Err(Fault::invalid());
            }
            bounds(&mut next, a, op == "unschedule", &mut removed)?;
            if row["start"] == next["start"] && row["end"] == next["end"] {
                continue;
            }
        }
        allocation::recompute(&mut next, &cal, today)?;
        if *row != next {
            before.push(std::mem::replace(row, next.clone()));
            after.push(next);
            affected.push(id);
        }
    }
    // Bindings can also change the visible span of a containing task.
    let mut change = crate::links::refresh(
        s,
        json!({"before":before,"after":after,"affected":affected}),
    )?;
    let milestones: BTreeMap<_, _> = change["after"]
        .as_array()
        .ok_or_else(Fault::invalid)?
        .iter()
        .filter(|r| r["kind"] == "milestone")
        .map(|r| Ok((name(&r["id"])?, r)))
        .collect::<Result<_, Fault>>()?;
    for row in &mut rows {
        if let Some(node) = milestones.get(name(&row["id"])?) {
            *row = (*node).clone();
        }
    }
    let mut ranges = json!({});
    for (id, summary) in rollup::summaries(&rows)? {
        if old[&id]["range"] != summary["range"] {
            ranges[id] = summary["range"].clone();
        }
    }
    let mut result = json!({"ranges":ranges,"fixed":fixed,"moved":affected.len(),"ends":{}});
    if removed != json!({}) {
        result["removedBlocks"] = removed;
        if a["confirm"] != true {
            result["code"] = json!("CONFIRM_REQUIRED");
        }
    }
    change["result"] = result;
    finish(change)
}

fn finish(mut change: Value) -> Result<Value, Fault> {
    let mut ends = json!({});
    for (a, b) in change["before"]
        .as_array()
        .ok_or_else(Fault::invalid)?
        .iter()
        .zip(change["after"].as_array().ok_or_else(Fault::invalid)?)
    {
        if a["end"] != b["end"] {
            ends[name(&b["id"])?] = b["end"].clone();
        }
    }
    change["result"]["ends"] = ends;
    change["skip"] =
        json!(change["after"] == json!([]) || change["result"]["code"] == "CONFIRM_REQUIRED");
    Ok(change)
}
