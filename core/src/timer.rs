//! Use host-provided local dates when available, otherwise retain the workspace offset.

use crate::{Context, Fault, Store, calendar, commit};
use rusqlite::OptionalExtension;
use serde_json::{Value, json};
use time::{OffsetDateTime, format_description::well_known::Rfc3339};

fn current(s: &Store) -> Result<Value, Fault> {
    let row: Option<String> =
        s.db.query_row("SELECT data FROM active_timer WHERE slot=1", [], |r| {
            r.get(0)
        })
        .optional()?;
    match row {
        Some(data) => serde_json::from_str(&data).map_err(|_| Fault::storage()),
        None => Ok(Value::Null),
    }
}

pub(crate) fn authorize(s: &Store, c: &Context) -> Result<(), Fault> {
    let active = current(s)?;
    if !active.is_null() {
        if active["workspace"] != c.workspace {
            return Err(Fault::new("FORBIDDEN", "没有访问权限"));
        }
        commit::check_object(c, &task(s, &active["id"])?)?;
    }
    Ok(())
}

// C4 calls this after staging object changes, within the same transaction.
pub(crate) fn stage(s: &Store, change: &Value) -> Result<(), Fault> {
    let mut active = current(s)?;
    if let Some(delta) = change.get("timer") {
        if delta["before"] != active {
            return Err(Fault::new("CONFLICT", "计时状态已变化"));
        }
        active = delta["after"].clone();
        s.db.execute("DELETE FROM active_timer", [])?;
        if !active.is_null() {
            s.db.execute("INSERT INTO active_timer VALUES(1,?)", [active.to_string()])?;
        }
    }
    if !active.is_null() && task(s, &active["id"]).is_err() {
        return Err(Fault::new("TIMER_ACTIVE", "请先结束当前计时"));
    }
    Ok(())
}

fn task(s: &Store, id: &Value) -> Result<Value, Fault> {
    let row = s.get(id.as_str().ok_or_else(Fault::invalid)?)?;
    if !matches!(row["kind"].as_str(), Some("task" | "stage" | "project"))
        || row["deleted"] == true
        || row["archived"] == true
    {
        return Err(Fault::invalid());
    }
    Ok(row)
}

fn entries(row: &mut Value) -> Result<&mut Vec<Value>, Fault> {
    if row.get("actual").is_none() {
        row["actual"] = json!([])
    }
    row["actual"].as_array_mut().ok_or_else(Fault::storage)
}

fn manual(s: &Store, req: &Value) -> Result<Value, Fault> {
    let a = &req["args"];
    let before = task(s, &a["id"])?;
    let mut row = before.clone();
    let minutes = a["minutes"]
        .as_i64()
        .filter(|n| *n >= 0)
        .ok_or_else(Fault::invalid)?;
    let list = entries(&mut row)?;
    let id = if req["op"] == "actual.add" {
        let day = calendar::date(&a["date"])?;
        let id = format!("actual-{}", s.revision()? + 1);
        list.push(json!({"entryId":id,"date":day.to_string(),"minutes":minutes,"source":"manual"}));
        json!(id)
    } else {
        let entry = list
            .iter_mut()
            .find(|v| v["entryId"] == a["entryId"])
            .ok_or_else(Fault::invalid)?;
        entry["minutes"] = json!(minutes);
        entry["entryId"].clone()
    };
    Ok(
        json!({"before":[before],"after":[row],"affected":[a["id"]],"result":{"entryId":id,"minutes":minutes}}),
    )
}

fn timestamp(v: &Value) -> Result<OffsetDateTime, Fault> {
    OffsetDateTime::parse(v.as_str().ok_or_else(Fault::invalid)?, &Rfc3339)
        .map_err(|_| Fault::invalid())
}

fn settle(s: &Store, row: &mut Value, active: &Value, at: &Value) -> Result<Vec<i64>, Fault> {
    let fixed = timestamp(&active["clock"])?.offset();
    let local = |instant: OffsetDateTime| {
        let offset = match s.local_offset {
            Some(resolve) => resolve(instant)?,
            None => fixed,
        };
        instant.checked_to_offset(offset).ok_or_else(Fault::invalid)
    };
    let start = local(timestamp(&active["start"])?)?;
    let end = local(timestamp(at)?)?;
    if end < start || (end - start).whole_days() > 3660 {
        return Err(Fault::invalid());
    }
    let mut cursor = start;
    let mut segment_start = active["start"].clone();
    let mut credited = 0;
    let mut parts = Vec::new();
    let list = entries(row)?;
    loop {
        let next = if cursor.date() == end.date() {
            end
        } else {
            // Search by instant to handle both repeated and missing local hours.
            // A transition can also move midnight itself.
            let mut low = cursor.unix_timestamp();
            let mut high = end.unix_timestamp();
            while high - low > 1 {
                let mid = low + (high - low) / 2;
                let t = OffsetDateTime::from_unix_timestamp(mid).map_err(|_| Fault::invalid())?;
                if local(t)?.date() == cursor.date() {
                    low = mid;
                } else {
                    high = mid;
                }
            }
            local(OffsetDateTime::from_unix_timestamp(high).map_err(|_| Fault::invalid())?)?
        };
        // Round cumulative elapsed minutes only once.
        let elapsed = (next - start).whole_minutes();
        let minutes = elapsed - credited;
        let entry_id = format!(
            "{}-{}",
            active["segment"].as_str().ok_or_else(Fault::storage)?,
            cursor.date()
        );
        // Preserve outer timestamps and share local midnight between days.
        let segment_end = if next == end {
            at.clone()
        } else {
            let offset = next.offset().whole_minutes();
            let sign = if offset < 0 { '-' } else { '+' };
            let minutes = offset.unsigned_abs();
            json!(format!(
                "{}T{:02}:{:02}:{:02}{sign}{:02}:{:02}",
                next.date(),
                next.hour(),
                next.minute(),
                next.second(),
                minutes / 60,
                minutes % 60
            ))
        };
        list.push(json!({
            "entryId":entry_id,"source":"timer","date":cursor.date().to_string(),
            "minutes":minutes,"start":segment_start,"end":segment_end
        }));
        segment_start = segment_end;
        parts.push(minutes);
        if next == end {
            break;
        }
        cursor = next;
        credited = elapsed;
    }
    Ok(parts)
}

pub fn timer(s: &Store, req: &Value) -> Result<Value, Fault> {
    let a = &req["args"];
    let op = req["op"].as_str().ok_or_else(Fault::invalid)?;
    if matches!(op, "actual.add" | "actual.correct") {
        return manual(s, req);
    }
    let active = current(s)?;
    let running = !active.is_null();
    let pending = running && active["session"] != s.session;
    if op == "timer.resumeCheck" {
        let state = if pending {
            "pending"
        } else if running {
            "running"
        } else {
            "idle"
        };
        return Ok(json!({"state":state,"id":active["id"],"start":active["start"]}));
    }
    let start = op == "timer.start";
    if !start
        && (op != "timer.stop" || !running || a.get("id").is_some_and(|id| id != &active["id"]))
    {
        return Err(Fault::invalid());
    }
    if pending && (start || a["confirm"] != true || a.get("at").is_none()) {
        return Err(Fault::new("CONFIRM_REQUIRED", "请确认实际结束时间"));
    }
    let at = a.get("at").unwrap_or(&req["now"]);
    timestamp(at)?;
    let mut before = Vec::new();
    let mut after = Vec::new();
    let mut minutes = Vec::new();
    if running {
        let mut row = task(s, &active["id"])?;
        before.push(row.clone());
        minutes = settle(s, &mut row, &active, at)?;
        after.push(row);
    }
    let next = if start {
        timestamp(&req["now"])?;
        if !running || active["id"] != a["id"] {
            let row = task(s, &a["id"])?;
            before.push(row.clone());
            after.push(row);
        }
        json!({"id":a["id"],"workspace":req["workspace"],"clock":req["now"],"session":s.session,"start":at,"segment":format!("timer-{}",s.revision()?+1)})
    } else {
        Value::Null
    };
    let affected = before.iter().map(|v| &v["id"]).collect::<Vec<_>>();
    Ok(
        json!({"before":before,"after":after,"affected":affected,"timer":{"before":active,"after":next},"result":{"id":if start{&next["id"]}else{&active["id"]},"minutes":minutes}}),
    )
}
