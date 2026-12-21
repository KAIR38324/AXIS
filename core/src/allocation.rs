use crate::{
    Fault, Store,
    calendar::{Calendar, date},
};
use serde_json::{Value, json};
use std::collections::BTreeMap;
use time::Date;

pub(crate) fn today(req: &Value) -> Result<Date, Fault> {
    date(&json!(req["now"].as_str().and_then(|v| v.get(..10))))
}
fn minutes(v: &Value) -> Result<i64, Fault> {
    v.as_i64().filter(|n| *n >= 0).ok_or_else(Fault::invalid)
}
type Plan = BTreeMap<String, i64>;
fn plan(v: &Value) -> Result<Plan, Fault> {
    if v.is_null() {
        return Ok(Plan::new());
    }
    v.as_object()
        .ok_or_else(Fault::invalid)?
        .iter()
        .map(|(d, n)| {
            date(&json!(d))?;
            Ok((d.clone(), minutes(n)?))
        })
        .collect()
}

// Older rows store explicit days under manual. Convert once before edits
// so that a later unlock cannot resurrect an old value.
pub fn normalize_manual(row: &mut Value) -> Result<(), Fault> {
    if !row["manual"].is_null() {
        let mut days = plan(&row["manual"])?;
        days.extend(plan(&row["locks"])?);
        row["locks"] = json!(days);
        row.as_object_mut()
            .ok_or_else(Fault::invalid)?
            .remove("manual");
    }
    Ok(())
}

pub(crate) fn in_bounds(row: &Value, day: Date) -> Result<bool, Fault> {
    Ok((row["start"].is_null() || day >= date(&row["start"])?)
        && (row["end"].is_null() || day <= date(&row["end"])?))
}

// A single entry per date prevents a past lock from being counted twice.
pub fn recompute(row: &mut Value, cal: &Calendar, today: Date) -> Result<(), Fault> {
    normalize_manual(row)?;
    let mut days = plan(&row["reserved"])?;
    let mut locks = plan(&row["locks"])?;
    // A concrete block keeps the day locked even after a manual unlock.
    if let Some(blocks) = row["blocks"].as_object() {
        for (day, slots) in blocks {
            let floor = crate::daily::duration(slots)?;
            let amount = locks.entry(day.clone()).or_default();
            *amount = (*amount).max(floor);
        }
    }
    // Dated rows may have just been resized. Reclaim removed shares before
    // calculating the floor, including past or manually locked dates.
    // A legacy single boundary permits explicit work but has no finite
    // interval over which to distribute automatic shares.
    let span = if row["start"].is_null() || row["end"].is_null() {
        None
    } else {
        let start = date(&row["start"])?;
        let end = date(&row["end"])?;
        if end < start {
            return Err(Fault::invalid());
        }
        let bounds = start.to_string()..=end.to_string();
        days.retain(|d, _| bounds.contains(d));
        locks.retain(|d, _| bounds.contains(d));
        Some((start, end))
    };
    let cutoff = today.to_string();
    days.retain(|d, _| d < &cutoff);
    days.extend(locks.clone());
    let kept = days.values().try_fold(0i64, |sum, n| {
        sum.checked_add(*n).ok_or_else(Fault::invalid)
    })?;
    let total = if row["minutes"].is_null() {
        kept
    } else {
        minutes(&row["minutes"])?.max(kept)
    };
    // A zero lock on an otherwise unestimated task is local to that day.
    // Moving or resizing the task must not invent a zero estimate.
    if total == 0 && row["minutes"].is_null() {
        row["reserved"] = json!(locks);
        row["locks"] = json!(locks);
        row["unassigned"] = json!(0);
        return Ok(());
    }
    let mut auto = Vec::new();
    if let Some((start, end)) = span {
        let mut d = start.max(today);
        while d <= end {
            let key = d.to_string();
            if let std::collections::btree_map::Entry::Vacant(slot) = days.entry(key) {
                if cal.day(d).work {
                    auto.push(slot.into_key())
                } else {
                    slot.insert(0);
                }
            }
            if d == end {
                break;
            }
            d = d.next_day().ok_or_else(Fault::invalid)?;
        }
    }
    let rem = total - kept;
    let count = auto.len() as i64;
    for (i, d) in auto.into_iter().enumerate() {
        days.insert(d, rem / count + i64::from((i as i64) < rem % count));
    }
    row["minutes"] = json!(total);
    row["reserved"] = json!(days);
    row["locks"] = json!(locks);
    row["unassigned"] = json!(if count == 0 { rem } else { 0 });
    Ok(())
}

pub fn allocation(s: &Store, req: &Value) -> Result<Value, Fault> {
    let a = &req["args"];
    let id = a["id"].as_str().ok_or_else(Fault::invalid)?;
    let old = s.get(id)?;
    if old["deleted"] == true || !matches!(old["kind"].as_str(), Some("task" | "stage" | "project"))
    {
        return Err(Fault::invalid());
    }
    let mut row = old.clone();
    normalize_manual(&mut row)?;
    match req["op"].as_str() {
        Some("allocate") => row["minutes"] = json!(minutes(&a["min"])?),
        Some(op @ ("lock" | "unlock")) => {
            let d = date(&a["date"])?;
            let mut locks = plan(&row["locks"])?;
            if op == "lock" {
                if !in_bounds(&row, d)? {
                    return Err(Fault::invalid());
                }
                locks.insert(d.to_string(), minutes(&a["min"])?);
            } else {
                locks.remove(&d.to_string());
            }
            row["locks"] = json!(locks);
        }
        Some("allocation") => (),
        _ => return Err(Fault::invalid()),
    }
    recompute(&mut row, &Calendar::load(s)?, today(req)?)?;
    let days: Vec<_> = plan(&row["reserved"])?.into_values().collect();
    let result = json!({"id":id,"total":row["minutes"].as_i64().unwrap_or(0),"days":days,"byDate":row["reserved"],"locks":row["locks"],"unassigned":row["unassigned"]});
    if req["op"] == "allocation" {
        return Ok(result);
    }
    Ok(json!({"before":[old],"after":[row],"affected":[id],"result":result}))
}

pub(crate) fn calendar_change(
    s: &Store,
    cal: &Calendar,
    today: Date,
    change: &mut Value,
) -> Result<(), Fault> {
    let previous = Calendar::load(s)?;
    let mut stmt=s.db.prepare("SELECT data FROM objects WHERE data->>'kind' IN ('task','stage','project') AND data->>'minutes' IS NOT NULL AND data->>'start' IS NOT NULL AND data->>'end' >= ? AND COALESCE(data->>'deleted',0)=0 ORDER BY id")?;
    for data in stmt.query_map([today.to_string()], |r| r.get::<_, String>(0))? {
        let old: Value = serde_json::from_str(&data?).map_err(|_| Fault::storage())?;
        let mut before = old.clone();
        let mut after = old.clone();
        recompute(&mut before, &previous, today)?;
        recompute(&mut after, cal, today)?;
        if before != after {
            change["affected"]
                .as_array_mut()
                .ok_or_else(Fault::invalid)?
                .push(old["id"].clone());
            change["before"]
                .as_array_mut()
                .ok_or_else(Fault::invalid)?
                .push(old);
            change["after"]
                .as_array_mut()
                .ok_or_else(Fault::invalid)?
                .push(after);
        }
    }
    Ok(())
}
