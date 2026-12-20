use crate::{Fault, Store, calendar::date};
use serde_json::{Value, json};
use std::collections::BTreeMap;

#[derive(Default)]
struct Stats<'a> {
    range: Option<(&'a str, &'a str)>,
    sum: u64,
    count: u64,
    minutes: i64,
}
impl<'a> Stats<'a> {
    fn include(&mut self, d: &'a str) {
        let (lo, hi) = self.range.unwrap_or((d, d));
        self.range = Some((lo.min(d), hi.max(d)));
    }
    fn merge(&mut self, other: &Self) -> Result<(), Fault> {
        if let Some((lo, hi)) = other.range {
            self.include(lo);
            self.include(hi);
        }
        self.sum += other.sum;
        self.count += other.count;
        self.minutes = self
            .minutes
            .checked_add(other.minutes)
            .ok_or_else(Fault::invalid)?;
        Ok(())
    }
    fn work(&mut self, row: &'a Value) -> Result<i64, Fault> {
        let mut days = BTreeMap::new();
        for field in ["manual", "locks", "blocks"] {
            if let Some(plan) = row[field].as_object() {
                for (d, v) in plan {
                    let n = if field == "blocks" {
                        crate::daily::duration(v)?
                    } else {
                        v.as_i64().ok_or_else(Fault::invalid)?
                    };
                    let amount = days.entry(d.as_str()).or_insert(0i64);
                    *amount = if field == "blocks" { n.max(*amount) } else { n };
                }
            }
        }
        for (&d, &n) in &days {
            if n > 0 {
                self.include(d);
            }
        }
        // Reserved already contains the locked minutes and automatic shares.
        if let Some(plan) = row["reserved"].as_object() {
            for (d, v) in plan {
                days.entry(d)
                    .or_insert(v.as_i64().ok_or_else(Fault::invalid)?);
            }
        }
        let planned = days
            .values()
            .try_fold(0i64, |n, m| n.checked_add(*m).ok_or_else(Fault::invalid))?;
        Ok(planned.max(row["minutes"].as_i64().unwrap_or(0)))
    }
}

// Fold a flat project forest in postorder. Carry raw leaf sums through
// intermediate overrides so rounding and display values never feed back.
pub fn summaries(rows: &[Value]) -> Result<BTreeMap<String, Value>, Fault> {
    let mut nodes = BTreeMap::new();
    let mut children: BTreeMap<&str, Vec<&str>> = BTreeMap::new();
    for row in rows {
        if row["deleted"] == true || row["archived"] == true {
            continue;
        }
        let id = row["id"].as_str().ok_or_else(Fault::invalid)?;
        if nodes.insert(id, row).is_some() {
            return Err(Fault::invalid());
        }
        if let Some(p) = row["parent"].as_str().or(row["project"].as_str()) {
            children.entry(p).or_default().push(id);
        }
    }
    let mut stack = Vec::new();
    for &id in nodes.keys() {
        let row = nodes[id];
        if row["parent"]
            .as_str()
            .or(row["project"].as_str())
            .is_none_or(|p| !nodes.contains_key(p))
        {
            stack.push(id);
        }
    }
    let mut order = Vec::new();
    while let Some(id) = stack.pop() {
        order.push(id);
        if let Some(ids) = children.get(id) {
            stack.extend(ids);
        }
    }
    if order.len() != nodes.len() {
        return Err(Fault::invalid());
    }
    let mut stats = BTreeMap::new();
    let mut out = BTreeMap::new();
    for id in order.into_iter().rev() {
        let row = nodes[id];
        let mut acc = Stats::default();
        let mut has_tasks = false;
        if let Some(ids) = children.get(id) {
            for child in ids {
                has_tasks |= nodes[child]["kind"] != "milestone";
                acc.merge(&stats.remove(child).ok_or_else(Fault::invalid)?)?;
            }
        }
        let descendants = acc.minutes;
        let leaf = row["kind"] == "task" && !has_tasks;
        if leaf || row["kind"] == "milestone" {
            for k in ["start", "end"] {
                if let Some(d) = row[k].as_str() {
                    acc.include(d);
                }
            }
            // A scheduled leaf with no explicit progress is still pending.
            // A milestone below it does not schedule the task itself.
            if leaf
                && (row["progress"].is_u64() || row["start"].is_string() || row["end"].is_string())
            {
                acc.sum = row["progress"].as_u64().unwrap_or(0);
                acc.count = 1;
            }
        }
        let direct = if row["kind"] == "milestone" {
            0
        } else {
            acc.work(row)?
        };
        acc.minutes = descendants.checked_add(direct).ok_or_else(Fault::invalid)?;
        if let (Some(a), Some(b)) = (
            row["parentRange"][0].as_str(),
            row["parentRange"][1].as_str(),
        ) {
            acc.range = Some((a, b));
        }
        let progress = if !row["parentProgress"].is_null() {
            row["parentProgress"].clone()
        } else {
            json!((acc.sum + acc.count / 2).checked_div(acc.count))
        };
        out.insert(id.to_owned(),json!({"id":id,"range":acc.range,"progress":progress,"direct":direct,"descendants":descendants,"total":acc.minutes,"hasChildren":children.contains_key(id),"hasTaskChildren":has_tasks}));
        stats.insert(id, acc);
    }
    Ok(out)
}

pub fn rollup(s: &Store, req: &Value) -> Result<Value, Fault> {
    let a = &req["args"];
    let id = a["id"].as_str().ok_or_else(Fault::invalid)?;
    let old = s.get(id)?;
    let project = if old["kind"] == "project" {
        id
    } else {
        old["project"].as_str().ok_or_else(Fault::invalid)?
    };
    let mut rows = crate::tree::nodes(s, project, None)?;
    rows.push(s.get(project)?);
    let mut result = summaries(&rows)?.remove(id).ok_or_else(Fault::invalid)?;
    if req["op"] == "rollup" {
        return Ok(result);
    }
    if old["kind"] != "task"
        || (result["hasChildren"] != true
            && old["parentRange"].is_null()
            && old["parentProgress"].is_null())
    {
        return Err(Fault::invalid());
    }
    let mut row = old.clone();
    match req["op"].as_str() {
        Some("override.parent") => {
            if a.get("range").is_none() && a.get("progress").is_none() {
                return Err(Fault::invalid());
            }
            if let Some(span) = a.get("range") {
                if span.as_array().map(Vec::len) != Some(2) || date(&span[0])? > date(&span[1])? {
                    return Err(Fault::invalid());
                }
                row["parentRange"] = span.clone();
            }
            if let Some(p) = a.get("progress") {
                if p.as_u64().is_none_or(|n| n > 100) {
                    return Err(Fault::invalid());
                }
                row["parentProgress"] = p.clone();
            }
        }
        Some("clear.parent") => {
            let field = a["field"].as_str().ok_or_else(Fault::invalid)?;
            if !matches!(field, "range" | "progress" | "all") {
                return Err(Fault::invalid());
            }
            let obj = row.as_object_mut().ok_or_else(Fault::invalid)?;
            if field != "progress" {
                obj.remove("parentRange");
            }
            if field != "range" {
                obj.remove("parentProgress");
            }
        }
        _ => return Err(Fault::invalid()),
    }
    *rows
        .iter_mut()
        .find(|r| r["id"] == id)
        .ok_or_else(Fault::invalid)? = row.clone();
    result = summaries(&rows)?.remove(id).ok_or_else(Fault::invalid)?;
    Ok(json!({"before":[old],"after":[row],"affected":[id],"result":result}))
}
