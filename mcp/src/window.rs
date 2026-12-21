use super::{Context, Fault, Runtime, Value, catalog::has, denied, invalid, json, query};

pub fn navigate(host: &mut dyn Runtime, c: &Context, mut target: Value) -> Result<Value, Fault> {
    if target
        .as_object()
        .ok_or_else(invalid)?
        .iter()
        .any(|(k, v)| !matches!(k.as_str(), "date" | "project" | "view" | "id") || !v.is_string())
    {
        return Err(invalid());
    }
    if let Some(date) = target.get("date") {
        axis_core::calendar::date(date)?;
    }
    let view = target["view"].as_str().unwrap_or("gantt");
    if !matches!(view, "gantt" | "table" | "milestones" | "day" | "month") {
        return Err(invalid());
    }
    let calendar_view = matches!(view, "day" | "month");
    if calendar_view && !has(c, "calendar") {
        return Err(denied());
    }
    if let Some(id) = target["id"].as_str() {
        let row = query::query(host.store(), c, "get", json!({"id":id}))?;
        if !matches!(row["kind"].as_str(), Some("stage" | "task" | "milestone"))
            || row["deleted"] == true
            || row["archived"] == true
        {
            return Err(denied());
        }
        if target.get("project").is_some_and(|p| p != &row["project"]) {
            return Err(denied());
        }
        if calendar_view || (view == "milestones" && row["kind"] != "milestone") {
            return Err(invalid());
        }
        target["project"] = row["project"].clone()
    }
    if let Some(project) = target["project"].as_str() {
        let row = query::query(host.store(), c, "get_project", json!({"id":project}))?;
        if row["kind"] != "project" || row["deleted"] == true || row["archived"] == true {
            return Err(denied());
        }
    }
    host.action("navigate", &target)
}
