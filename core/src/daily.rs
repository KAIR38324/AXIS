use crate::{
    Fault, Store,
    allocation::{recompute, today},
    calendar::{Calendar, date},
};
use serde_json::{Value, json};

fn clock(v: &Value) -> Result<i64, Fault> {
    let t = v.as_str().ok_or_else(Fault::invalid)?;
    if t.len() != 5
        || t.as_bytes()[2] != b':'
        || !t
            .bytes()
            .enumerate()
            .all(|(i, b)| i == 2 || b.is_ascii_digit())
    {
        return Err(Fault::invalid());
    }
    let h = t[..2].parse::<i64>().map_err(|_| Fault::invalid())?;
    let m = t[3..].parse::<i64>().map_err(|_| Fault::invalid())?;
    if h > 23 || m > 59 {
        return Err(Fault::invalid());
    }
    Ok(h * 60 + m)
}
pub(crate) fn duration(slots: &Value) -> Result<i64, Fault> {
    slots
        .as_array()
        .ok_or_else(Fault::invalid)?
        .iter()
        .try_fold(0i64, |sum, p| {
            let [a, b] = p.as_array().ok_or_else(Fault::invalid)?.as_slice() else {
                return Err(Fault::invalid());
            };
            let n = clock(b)? - clock(a)?;
            sum.checked_add(n)
                .filter(|_| n > 0)
                .ok_or_else(Fault::invalid)
        })
}
// Older schedule edits wrote zero minutes and automatic zero shares even
// when there was no estimate. Only an explicit lock can suppress such a day.
fn unestimated(row: &Value, d: &str) -> bool {
    row["kind"] == "task"
        && (row["minutes"].is_null() || row["minutes"] == 0)
        && row["start"].as_str().is_some_and(|a| a <= d)
        && row["end"].as_str().is_some_and(|b| d <= b)
        && row["locks"].get(d).is_none()
        && row["reserved"][d].as_i64().unwrap_or(0) == 0
}

fn project_id(row: &Value) -> &Value {
    if row["kind"] == "project" {
        &row["id"]
    } else {
        &row["project"]
    }
}

fn entry(row: &Value, d: &str) -> Result<Value, Fault> {
    // Each closed interval excludes its completion day and its reopening day.
    let hidden = row["closedOn"].as_str().is_some_and(|start| start < d)
        || row["missed"].as_array().is_some_and(|ranges| {
            ranges.iter().any(|r| {
                r[0].as_str().is_some_and(|a| a < d) && r[1].as_str().is_some_and(|b| d < b)
            })
        });
    let min = if hidden {
        json!(0)
    } else if unestimated(row, d) {
        Value::Null
    } else {
        row["reserved"][d].clone()
    };
    let slots = if hidden || row["blocks"][d].is_null() {
        json!([])
    } else {
        row["blocks"][d].clone()
    };
    let scheduled = duration(&slots)?;
    let project = project_id(row);
    Ok(
        json!({"id":row["id"],"project":project,"name":row["name"],"priority":row["priority"],"date":d,"min":min,"slots":slots,"scheduled":scheduled,"remaining":min.as_i64().unwrap_or(0)-scheduled,"checked":row["checks"][d]==true,"completed":row["completed"]==true}),
    )
}
fn valid(row: &Value) -> bool {
    row["deleted"] != true && matches!(row["kind"].as_str(), Some("task" | "project" | "stage"))
}
#[derive(Default)]
struct Day {
    date: String,
    items: Vec<Value>,
    total: i64,
    scheduled: i64,
}

impl Day {
    fn add(&mut self, row: &Value, details: bool) -> Result<bool, Fault> {
        let d = self.date.as_str();
        // Avoid constructing empty entries for every task on a six-week calendar.
        let share = &row["reserved"][d];
        if share.as_i64().unwrap_or(0) == 0
            && !unestimated(row, d)
            && !(share.is_null() && row["checks"].get(d).is_some())
        {
            return Ok(false);
        }
        let mut item = entry(row, d)?;
        if item["min"] == 0 {
            return Ok(false);
        }
        self.total = self
            .total
            .checked_add(item["min"].as_i64().unwrap_or(0))
            .ok_or_else(Fault::invalid)?;
        self.scheduled = self
            .scheduled
            .checked_add(item["scheduled"].as_i64().unwrap_or(0))
            .ok_or_else(Fault::invalid)?;
        if details {
            item["locked"] = json!(row["locks"].get(d).is_some());
            item["actual"] = json!(
                row["actual"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .filter(|e| e["date"] == d)
                    .collect::<Vec<_>>()
            );
        }
        self.items.push(item);
        Ok(true)
    }

    fn finish(mut self, balances: Option<&[Value]>) -> Value {
        self.items
            .sort_by(|a, b| a["id"].as_str().cmp(&b["id"].as_str()));
        let mut out = json!({"date":self.date,"min":self.total,"total":self.total,"scheduled":self.scheduled,"remaining":self.total-self.scheduled});
        out["items"] = Value::Array(self.items);
        if let Some(balances) = balances {
            out["balances"] = Value::Array(balances.to_vec());
        }
        out
    }
}

fn aggregate(
    s: &Store,
    req: &Value,
    cal: &Calendar,
    count: i64,
    details: bool,
    properties: Option<&mut Value>,
) -> Result<Vec<Value>, Fault> {
    let a = &req["args"];
    let start = date(&a["date"])?;
    let mut days = (0..count)
        .map(|offset| {
            let day = start
                .checked_add(time::Duration::days(offset))
                .ok_or_else(Fault::invalid)?;
            Ok(Day {
                date: day.to_string(),
                ..Day::default()
            })
        })
        .collect::<Result<Vec<_>, Fault>>()?;
    let now = today(req)?;
    let mut balances = vec![];
    // An archived container also hides its descendants. Use the same active
    // hierarchy as the Gantt view, including the project's own direct hours.
    let mut active = crate::tree::tree(s, &json!({"op":"tree.list","args":{}}))?;
    let Value::Array(mut entries) = active["rows"].take() else {
        return Err(Fault::storage());
    };
    for name in active["projects"].as_array().ok_or_else(Fault::storage)? {
        entries.push(s.get(name.as_str().ok_or_else(Fault::storage)?)?);
    }
    entries.retain(|row| {
        let project = project_id(row);
        !req["allowed"]
            .as_array()
            .is_some_and(|ids| !ids.iter().any(|p| p == "*" || p == project))
            && (a["project"].is_null() || a["project"] == *project)
    });
    let mut totals = if properties.is_some() {
        annotate_stages(&mut entries);
        crate::rollup::summaries(&entries)?
    } else {
        Default::default()
    };
    let mut visible = Vec::new();
    for mut row in entries {
        if !valid(&row) {
            continue;
        }
        prepare(&mut row, cal, now)?;
        if details && row["unassigned"].as_i64().unwrap_or(0) > 0 && row["completed"] != true {
            let project = project_id(&row);
            balances.push(json!({"id":row["id"],"name":row["name"],"project":project,"minutes":row["unassigned"]}));
        }
        let mut shown = false;
        for day in &mut days {
            shown |= day.add(&row, details)?;
        }
        if properties.is_some() && shown && row["kind"] == "task" {
            if let Some(summary) = row["id"].as_str().and_then(|id| totals.remove(id)) {
                row["summary"] = summary;
            }
            visible.push(row);
        }
    }
    if let Some(fields) = properties {
        *fields = task_properties(s, &mut visible, &a["customFields"])?;
    }
    Ok(days
        .into_iter()
        .map(|day| day.finish(details.then_some(&balances)))
        .collect())
}

// tree.list emits parents before their descendants. Reuse this scoped traversal
// for the closest stage and its project-relative position, including sub-tasks.
fn annotate_stages(rows: &mut [Value]) {
    let mut stages = std::collections::HashMap::new();
    let mut counts = std::collections::HashMap::new();
    for row in rows {
        if row["kind"] == "stage" {
            let index = counts.entry(row["project"].clone()).or_insert(0usize);
            stages.insert(
                row["id"].clone(),
                json!({"id":row["id"],"name":row["name"],"index":*index}),
            );
            *index += 1;
        } else if row["kind"] == "task"
            && let Some(stage) = stages.get(&row["parent"]).cloned()
        {
            stages.insert(row["id"].clone(), stage.clone());
            row["stage"] = stage;
        }
    }
}

// Keep one entry per visible task, even across a six-week month. Reuse the
// Gantt comparison so rollups, legacy baselines and date offsets agree.
fn task_properties(s: &Store, rows: &mut [Value], requested: &Value) -> Result<Value, Fault> {
    let projects: std::collections::BTreeSet<_> = rows
        .iter()
        .filter_map(|row| row["project"].as_str())
        .collect();
    let mut definitions = std::collections::BTreeMap::new();
    if !requested.is_null() {
        for k in requested.as_array().ok_or_else(Fault::invalid)? {
            let id = k.as_str().ok_or_else(Fault::invalid)?;
            match crate::fields::definition(s, id) {
                Ok(d)
                    if d["archived"] != true
                        && d["project"].as_str().is_none_or(|p| projects.contains(p)) =>
                {
                    definitions.insert(id, d);
                }
                Ok(_) => (),
                Err(e) if e.code == "NOT_FOUND" => (),
                Err(e) => return Err(e),
            }
        }
    }
    crate::baseline::annotate(s, &json!(projects), rows, &Value::Null)?;
    let mut result = json!({});
    for r in rows {
        let id = r["id"].as_str().ok_or_else(Fault::storage)?;
        let range = &r["summary"]["range"];
        let (start, end) = if r["summary"]["hasChildren"] == true || !r["parentRange"].is_null() {
            (&range[0], &range[1])
        } else {
            (&r["start"], &r["end"])
        };
        let priority = crate::fields::resolve(s, r, "priority")?;
        result[id] = json!({"start":start,"end":end,"baseline":r["baseline"],"delta":r["delta"],
            "priority":priority["raw"],"stage":r["stage"],
            "status":r["status"],"owner":r["owner"],"progress":r["summary"]["progress"]});
        for (&key, def) in &definitions {
            if !def["project"].is_null() && def["project"] != r["project"] {
                continue;
            }
            let value = crate::fields::resolve(s, r, key)?;
            // Attachments are opened in task details. Never project a local path.
            let display = if def["type"] == "attachment" && !value["value"].is_null() {
                json!("已添加")
            } else {
                value["value"].clone()
            };
            result[id]["custom"][key] =
                json!({"name":def["name"],"type":def["type"],"value":display});
        }
    }
    Ok(result)
}

pub fn agenda(s: &Store, req: &Value) -> Result<Value, Fault> {
    let count = match req["args"].get("count") {
        None => 1,
        Some(n) => n
            .as_i64()
            .filter(|n| (1..=42).contains(n))
            .ok_or_else(Fault::invalid)?,
    };
    let tx = s.db.unchecked_transaction()?;
    let revision = s.revision()?;
    let mut result = json!({"revision":revision});
    let fields = (req["args"]["properties"] == true).then(|| &mut result["properties"]);
    let days = aggregate(s, req, &Calendar::load(s)?, count, true, fields)?;
    tx.commit()?;
    result["days"] = Value::Array(days);
    Ok(result)
}

// Materialize new estimates once. Reading a later day must not redistribute history.
fn prepare(row: &mut Value, cal: &Calendar, now: time::Date) -> Result<(), Fault> {
    if !row["manual"].is_null()
        || (row["reserved"].is_null() && (!row["minutes"].is_null() || !row["locks"].is_null()))
    {
        recompute(row, cal, now)?;
    }
    Ok(())
}
pub fn daily(s: &Store, req: &Value) -> Result<Value, Fault> {
    let a = &req["args"];
    let now = today(req)?;
    let cal = Calendar::load(s)?;
    if req["op"] == "daily" && a.get("id").is_none() {
        return aggregate(s, req, &cal, 1, a["details"] == true, None)?
            .pop()
            .ok_or_else(Fault::storage);
    }
    let id = a["id"].as_str().ok_or_else(Fault::invalid)?;
    let old = s.get(id)?;
    if !valid(&old) {
        return Err(Fault::invalid());
    }
    let mut row = old.clone();
    prepare(&mut row, &cal, now)?;
    let result = match req["op"].as_str() {
        Some(op @ ("complete" | "reopen")) => {
            if op == "complete" {
                if row["completed"] != true {
                    row["previousProgress"] = row["progress"].clone();
                    row["previousStatus"] = row["status"].clone();
                    row["closedOn"] = json!(now.to_string());
                    row["actualEnd"] = json!(now.to_string());
                }
                if a.get("actualEnd").is_some() && a.get("date").is_some() {
                    return Err(Fault::parameter("date", "date 与 actualEnd 只可提供一个"));
                }
                if let Some(end) = a
                    .get("actualEnd")
                    .or_else(|| a.get("date"))
                    .filter(|v| !v.is_null())
                {
                    row["actualEnd"] = json!(date(end)?.to_string())
                }
                row["completed"] = json!(true);
                row["progress"] = json!(100);
                row["status"] = json!("done");
            } else if row["completed"] == true || row["progress"] == 100 {
                if let Some(start) = row["closedOn"].as_str().map(str::to_owned)
                    && (now - date(&json!(start))?).whole_days() > 1
                {
                    if row["missed"].is_null() {
                        row["missed"] = json!([])
                    }
                    row["missed"]
                        .as_array_mut()
                        .ok_or_else(Fault::invalid)?
                        .push(json!([start, now.to_string()]));
                }
                row["closedOn"] = Value::Null;
                row["completed"] = json!(false);
                row["progress"] = json!(
                    row["previousProgress"]
                        .as_i64()
                        .filter(|p| *p < 100)
                        .unwrap_or(0)
                );
                row["status"] = row["previousStatus"].clone();
            }
            json!({"id":id,"completed":row["completed"],"progress":row["progress"],"actualEnd":row["actualEnd"]})
        }
        Some(op) => {
            let day = date(&a["date"])?;
            let d = day.to_string();
            match op {
                "daily" => return entry(&row, &d),
                "daily.check" => {
                    row["checks"][&d] = json!(match a.get("checked") {
                        None => row["checks"][&d] != true,
                        Some(v) => v.as_bool().ok_or_else(Fault::invalid)?,
                    })
                }
                "block.set" => {
                    if !crate::allocation::in_bounds(&row, day)? {
                        return Err(Fault::invalid());
                    }
                    let n = duration(&a["slots"])?;
                    if n == 0 {
                        return Err(Fault::invalid());
                    }
                    row["blocks"][&d] = a["slots"].clone();
                    row["locks"][&d] = json!(n.max(row["reserved"][&d].as_i64().unwrap_or(0)));
                    recompute(&mut row, &cal, now)?;
                }
                "block.remove" => {
                    if let Some(blocks) = row["blocks"].as_object_mut() {
                        blocks.remove(&d);
                    }
                }
                _ => return Err(Fault::invalid()),
            }
            entry(&row, &d)?
        }
        None => return Err(Fault::invalid()),
    };
    Ok(json!({"before":[old],"after":[row],"affected":[id],"result":result}))
}
