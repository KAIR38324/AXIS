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
    } else {
        row["reserved"][d].clone()
    };
    let slots = if hidden || row["blocks"][d].is_null() {
        json!([])
    } else {
        row["blocks"][d].clone()
    };
    let scheduled = duration(&slots)?;
    let project = if row["kind"] == "project" {
        &row["id"]
    } else {
        &row["project"]
    };
    Ok(
        json!({"id":row["id"],"project":project,"name":row["name"],"priority":row["priority"],"date":d,"min":min,"slots":slots,"scheduled":scheduled,"remaining":min.as_i64().unwrap_or(0)-scheduled,"checked":row["checks"][d]==true,"completed":row["completed"]==true}),
    )
}
fn valid(row: &Value) -> bool {
    row["deleted"] != true && matches!(row["kind"].as_str(), Some("task" | "project" | "stage"))
}
fn aggregate(s: &Store, req: &Value, cal: &Calendar) -> Result<Value, Fault> {
    let a = &req["args"];
    let d = date(&a["date"])?.to_string();
    let now = today(req)?;
    let mut items = vec![];
    let (mut total, mut scheduled) = (0i64, 0i64);
    let mut stmt = s.db.prepare(
        "SELECT data FROM objects WHERE data->>'kind' IN ('task','stage','project') ORDER BY id",
    )?;
    for data in stmt.query_map([], |r| r.get::<_, String>(0))? {
        let mut row: Value = serde_json::from_str(&data?).map_err(|_| Fault::storage())?;
        if !valid(&row) || row["archived"] == true {
            continue;
        }
        let project = if row["kind"] == "project" {
            &row["id"]
        } else {
            &row["project"]
        };
        if req["allowed"]
            .as_array()
            .is_some_and(|ids| !ids.iter().any(|p| p == "*" || p == project))
            || (!a["project"].is_null() && a["project"] != *project)
        {
            continue;
        }
        prepare(&mut row, cal, now)?;
        let item = entry(&row, &d)?;
        if item["min"].as_i64().unwrap_or(0) == 0
            && !(item["min"].is_null() && row["checks"].get(&d).is_some())
        {
            continue;
        }
        total = total
            .checked_add(item["min"].as_i64().unwrap_or(0))
            .ok_or_else(Fault::invalid)?;
        scheduled = scheduled
            .checked_add(item["scheduled"].as_i64().unwrap_or(0))
            .ok_or_else(Fault::invalid)?;
        items.push(item);
    }
    Ok(
        json!({"date":d,"items":items,"min":total,"total":total,"scheduled":scheduled,"remaining":total-scheduled}),
    )
}
// Materialize new estimates once. Reading a later day must not redistribute history.
fn prepare(row: &mut Value, cal: &Calendar, now: time::Date) -> Result<(), Fault> {
    if !row["manual"].is_null() || (row["reserved"].is_null() && !row["minutes"].is_null()) {
        recompute(row, cal, now)?;
    }
    Ok(())
}
pub fn daily(s: &Store, req: &Value) -> Result<Value, Fault> {
    let a = &req["args"];
    let now = today(req)?;
    let cal = Calendar::load(s)?;
    if req["op"] == "daily" && a.get("id").is_none() {
        return aggregate(s, req, &cal);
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
                if !a["actualEnd"].is_null() {
                    row["actualEnd"] = json!(date(&a["actualEnd"])?.to_string())
                }
                row["completed"] = json!(true);
                row["progress"] = json!(100);
                row["status"] = json!("done");
            } else if row["completed"] == true || row["progress"] == 100 {
                if let Some(start) = row["closedOn"].as_str().map(str::to_owned) {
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
                    if !row["start"].is_null()
                        && (day < date(&row["start"])? || day > date(&row["end"])?)
                    {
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
