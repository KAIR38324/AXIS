use crate::{Fault, Store};
use rusqlite::params;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::collections::BTreeMap;
use time::{
    Date,
    macros::{date, format_description},
};

pub fn date(v: &Value) -> Result<Date, Fault> {
    let raw = v
        .as_str()
        .filter(|s| s.len() == 10)
        .ok_or_else(Fault::invalid)?;
    Date::parse(raw, format_description!("[year]-[month]-[day]")).map_err(|_| Fault::invalid())
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Day {
    pub work: bool,
    pub available: Option<i64>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Pattern {
    week_start: u8,
    anchor: Value,
    anchor_week: String,
    big: [Day; 7],
    small: [Day; 7],
}

pub struct Calendar {
    anchor: Date,
    offset: i64,
    weeks: [[Day; 7]; 2],
    overrides: BTreeMap<Date, Value>,
}

impl Default for Calendar {
    fn default() -> Self {
        let week = |n| {
            std::array::from_fn(|i| Day {
                work: i < n,
                available: None,
            })
        };
        Self {
            anchor: date!(2026 - 12 - 21),
            offset: 0,
            weeks: [week(6), week(5)],
            overrides: BTreeMap::new(),
        }
    }
}

impl Calendar {
    pub fn load(s: &Store) -> Result<Self, Fault> {
        let mut cal = Self::default();
        let mut stmt = s.db.prepare("SELECT slot,data FROM calendar")?;
        let mut rows = stmt.query([])?;
        while let Some(row) = rows.next()? {
            let slot: String = row.get(0)?;
            let value =
                serde_json::from_str(&row.get::<_, String>(1)?).map_err(|_| Fault::storage())?;
            cal.apply(&slot, value).map_err(|_| Fault::storage())?;
        }
        Ok(cal)
    }

    fn apply(&mut self, slot: &str, value: Value) -> Result<(), Fault> {
        if slot == "pattern" {
            let p: Pattern = serde_json::from_value(value).map_err(|_| Fault::invalid())?;
            if !(1..=7).contains(&p.week_start)
                || p.big
                    .iter()
                    .chain(&p.small)
                    .any(|d| d.available.is_some_and(|m| m < 0))
            {
                return Err(Fault::invalid());
            }
            self.anchor = date(&p.anchor)?;
            // Offset from the configured week start, even if the anchor is midweek.
            self.offset = (i64::from(self.anchor.weekday().number_from_monday())
                - i64::from(p.week_start))
            .rem_euclid(7);
            self.weeks = match p.anchor_week.as_str() {
                "big" => [p.big, p.small],
                "small" => [p.small, p.big],
                _ => return Err(Fault::invalid()),
            };
        } else {
            let day = date(&json!(slot))?;
            let fields = value.as_object().ok_or_else(Fault::invalid)?;
            if fields.is_empty()
                || fields.iter().any(|(key, v)| match key.as_str() {
                    "work" => !v.is_boolean(),
                    "available" => !v.is_null() && v.as_i64().is_none_or(|m| m < 0),
                    _ => true,
                })
            {
                return Err(Fault::invalid());
            }
            self.overrides.insert(day, value);
        }
        Ok(())
    }

    fn pattern_day(&self, d: Date) -> Day {
        let n = ((d - self.anchor).whole_days() + self.offset).rem_euclid(14) as usize;
        self.weeks[n / 7][n % 7]
    }
    pub fn day(&self, d: Date) -> Day {
        let mut day = self.pattern_day(d);
        if let Some(patch) = self.overrides.get(&d) {
            if let Some(work) = patch["work"].as_bool() {
                day.work = work;
            }
            if let Some(m) = patch.get("available") {
                day.available = m.as_i64();
            }
        }
        day
    }
}

fn duration(s: &Store, a: &Value) -> Result<Value, Fault> {
    let end = date(&a["end"])?;
    let milestone = match a.get("kind").map(Value::as_str) {
        None | Some(Some("task")) => false,
        Some(Some("milestone")) => true,
        _ => return Err(Fault::invalid()),
    };
    let start = if milestone && a.get("start").is_none() {
        end
    } else {
        date(&a["start"])?
    };
    if end < start || (milestone && start != end) {
        return Err(Fault::invalid());
    }
    let natural = if milestone {
        0
    } else {
        (end - start).whole_days() + 1
    };
    match a.get("mode").and_then(Value::as_str).unwrap_or("calendar") {
        "calendar" => Ok(json!({"days":natural})),
        "work" => {
            let cal = Calendar::load(s)?;
            // Count whole two-week cycles once, then adjust only explicit exceptions.
            let cycle = cal.weeks.iter().flatten().filter(|d| d.work).count() as i64;
            let mut count = natural / 14 * cycle;
            let tail = natural % 14;
            for i in 0..tail {
                count += i64::from(cal.day(start + time::Duration::days(i)).work);
            }
            if natural >= 14 {
                let first = start + time::Duration::days(tail);
                for (&day, patch) in cal.overrides.range(first..=end) {
                    if let Some(work) = patch["work"].as_bool() {
                        count += i64::from(work) - i64::from(cal.pattern_day(day).work);
                    }
                }
            }
            Ok(json!({"days":count,"calendarDays":natural,"mode":"work"}))
        }
        _ => Err(Fault::parameter("mode", "calendar 或 work")),
    }
}

fn current(s: &Store, slot: &str) -> Result<Value, Fault> {
    let raw: Option<String> = s.db.query_row(
        "SELECT (SELECT data FROM calendar WHERE slot=?)",
        [slot],
        |r| r.get(0),
    )?;
    serde_json::from_str(raw.as_deref().unwrap_or("null")).map_err(|_| Fault::storage())
}

pub fn calendar(s: &Store, req: &Value) -> Result<Value, Fault> {
    let a = &req["args"];
    if req["op"] == "duration" {
        return duration(s, a);
    }
    let mut cal = Calendar::load(s)?;
    let (slot, before, after, result) = match req["op"].as_str() {
        Some("day") => {
            let mut d = date(&a["date"])?;
            if a["settings"] == true {
                let mut out = json!(cal.day(d));
                out["exception"] = current(s, &d.to_string())?;
                let saved = current(s, "pattern")?;
                out["pattern"] = if saved.is_null() {
                    json!({"anchor":cal.anchor.to_string(),"anchorWeek":"big","weekStart":1,
                        "big":cal.weeks[0],"small":cal.weeks[1]})
                } else {
                    saved
                };
                return Ok(out);
            }
            let Some(count) = a.get("count") else {
                return Ok(json!(cal.day(d)));
            };
            let count = count
                .as_u64()
                .filter(|n| (1..=366).contains(n))
                .ok_or_else(Fault::invalid)?;
            let mut days = vec![cal.day(d)];
            for _ in 1..count {
                d = d.next_day().ok_or_else(Fault::invalid)?;
                days.push(cal.day(d));
            }
            return Ok(json!({"days":days}));
        }
        Some("calendar.set") => {
            cal.apply("pattern", a.clone())?;
            ("pattern", current(s, "pattern")?, a.clone(), a.clone())
        }
        Some("override") => {
            let d = date(&a["date"])?;
            let slot = a["date"].as_str().ok_or_else(Fault::invalid)?;
            let before = current(s, slot)?;
            let mut after = before.clone();
            let mut patch = a.as_object().ok_or_else(Fault::invalid)?.clone();
            patch.remove("date");
            if patch.is_empty() {
                return Err(Fault::invalid());
            }
            if patch.len() == 1 && patch.get("reset") == Some(&Value::Bool(true)) {
                cal.overrides.remove(&d);
                after = Value::Null;
            } else {
                for (k, v) in patch {
                    after[k] = v;
                }
                cal.apply(slot, after.clone())?;
            }
            (slot, before, after, json!(cal.day(d)))
        }
        _ => return Err(Fault::invalid()),
    };
    let mut change = json!({"before":[],"after":[],"affected":[],"calendar":{"slot":slot,"before":before,"after":after},"result":result});
    crate::allocation::calendar_change(s, &cal, crate::allocation::today(req)?, &mut change)?;
    Ok(change)
}

// Called only within C4. Compare the same slot on undo to protect later edits.
pub(crate) fn stage(s: &Store, delta: &Value) -> Result<(), Fault> {
    let slot = delta["slot"].as_str().ok_or_else(Fault::storage)?;
    if current(s, slot)? != delta["before"] {
        return Err(Fault::new("CONFLICT", "日历已变化"));
    }
    if delta["after"].is_null() {
        s.db.execute("DELETE FROM calendar WHERE slot=?", [slot])?;
    } else {
        s.db.execute("INSERT INTO calendar(slot,data) VALUES (?,?) ON CONFLICT(slot) DO UPDATE SET data=excluded.data",params![slot,delta["after"].to_string()])?;
    }
    Ok(())
}
