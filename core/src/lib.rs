pub mod allocation;
pub mod attachments;
pub mod baseline;
pub mod calendar;
pub mod commit;
pub mod content;
pub mod daily;
mod demo;
pub mod fields;
pub mod history;
pub mod links;
mod outline;
pub mod rollup;
pub mod shift;
pub mod store;
pub mod templates;
pub mod timer;
pub mod trash;
pub mod tree;
pub mod views;
use serde_json::{Value, json};
pub use store::Store;

#[derive(Clone, Debug)]
pub struct Context {
    pub actor: String,
    pub workspace: String,
    pub scopes: Vec<String>,
    pub projects: Vec<String>,
    pub now: String,
    pub origin: String,
}

#[derive(Debug)]
pub struct Fault {
    pub code: &'static str,
    pub message: &'static str,
    pub field: Option<String>,
}
impl Fault {
    pub fn new(code: &'static str, message: &'static str) -> Self {
        Self {
            code,
            message,
            field: None,
        }
    }
    pub fn parameter(field: impl Into<String>, expected: &'static str) -> Self {
        Self {
            code: "INVALID",
            message: expected,
            field: Some(field.into()),
        }
    }
    fn storage() -> Self {
        Self::new("STORAGE", "无法读写工作区")
    }
    fn invalid() -> Self {
        Self::new("INVALID", "参数无效")
    }
}
impl From<rusqlite::Error> for Fault {
    fn from(_: rusqlite::Error) -> Self {
        Self::storage()
    }
}

pub fn execute(s: &mut Store, c: &Context, req: Value) -> Value {
    s.change = None;
    dispatch(s, c, &req).unwrap_or_else(|e| {
        if e.code == "FORBIDDEN" {
            json!({"code":e.code})
        } else {
            let mut result = json!({"code":e.code,"message":e.message});
            if let Some(field) = e.field {
                result["field"] = json!(field);
                result["expected"] = json!(e.message);
            }
            result
        }
    })
}

fn dispatch(s: &mut Store, c: &Context, req: &Value) -> Result<Value, Fault> {
    match req["op"].as_str() {
        Some("attachment.list" | "search" | "reference.list" | "document.get") => {
            let tx = s.db.unchecked_transaction()?;
            commit::authorize(s, c, req, "read")?;
            let result = if req["op"] == "attachment.list" {
                attachments::attachments(s, req)?
            } else {
                content::command(s, c, req)?
            };
            tx.commit()?;
            Ok(result)
        }
        Some("trash.preview") => trash::preview(s, c, req),
        Some("move.preview") => {
            let tx = s.db.unchecked_transaction()?;
            commit::authorize(s, c, req, "read")?;
            let change = draft(s, c, req)?;
            commit::check_impact(c, &change)?;
            let result = templates::preview(s, c, req, &change)?;
            tx.commit()?;
            Ok(result)
        }
        Some("view.list" | "view.read") => {
            commit::authorize(s, c, req, "read")?;
            views::command(s, c, req)
        }
        Some("template.list") => {
            commit::authorize(s, c, req, "read")?;
            templates::list(s, c)
        }
        Some("field.list" | "value.get" | "color.resolve") => {
            commit::authorize(s, c, req, "read")?;
            fields::fields(s, req)
        }
        Some("preview") => {
            commit::authorize(s, c, req, "read")?;
            let mut command = req.clone();
            command["op"] = match req["args"]["action"].as_str().unwrap_or("shift") {
                action @ ("shift" | "resize" | "unschedule") => json!(action),
                _ => return Err(Fault::invalid()),
            };
            let data = draft(s, c, &command)?;
            commit::check_impact(c, &data)?;
            Ok(data["result"].clone())
        }
        Some("get" | "tree.list" | "compare" | "history") => {
            commit::authorize(s, c, req, "read")?;
            match req["op"].as_str() {
                Some("tree.list") if req["args"]["catalog"] == true => {
                    commit::require_all(c)?;
                    tree::catalog(s)
                }
                Some("compare") => baseline::baseline(s, req),
                Some("history") => {
                    commit::require_all(c)?;
                    let data = history::history(s, req)?;
                    for event in data["events"].as_array().ok_or_else(Fault::storage)? {
                        commit::check_impact(c, &event["draft"])?;
                    }
                    Ok(data)
                }
                _ => {
                    let mut data = tree::tree(s, req)?;
                    if data["kind"] == "file" {
                        for key in ["path", "location", "identity"] {
                            data.as_object_mut().ok_or_else(Fault::storage)?.remove(key);
                        }
                    }
                    if data["kind"] == "milestone" {
                        data["date"] = data["end"].clone();
                    }
                    commit::check_object(c, &data)?;
                    Ok(data)
                }
            }
        }
        Some("timer.resumeCheck") => {
            commit::authorize(s, c, req, "read")?;
            let tx = s.db.unchecked_transaction()?;
            timer::authorize(s, c)?;
            let state = timer::timer(s, &timed(c, req))?;
            tx.commit()?;
            Ok(state)
        }
        Some("node.list") => {
            commit::authorize(s, c, req, "read")?;
            links::links(s, req)
        }
        Some("rollup") => {
            commit::authorize(s, c, req, "read")?;
            rollup::rollup(s, req)
        }
        Some("outline.get") => {
            let tx = s.db.unchecked_transaction()?;
            commit::authorize(s, c, req, "read")?;
            let result = outline::get(s, c, &req["args"])?;
            tx.commit()?;
            Ok(result)
        }
        Some("daily" | "agenda") => {
            commit::authorize(s, c, req, "read")?;
            let mut command = timed(c, req);
            command["allowed"] = json!(c.projects);
            if req["op"] == "agenda" {
                daily::agenda(s, &command)
            } else {
                daily::daily(s, &command)
            }
        }
        Some("allocation") => {
            commit::authorize(s, c, req, "read")?;
            allocation::allocation(s, &timed(c, req))
        }
        Some("day" | "duration") => {
            commit::authorize(s, c, req, "read")?;
            calendar::calendar(s, req)
        }
        _ => commit::commit(s, c, req, &Value::Null),
    }
}

// Resolve commands only after checking for a durable receipt.
fn timed(c: &Context, req: &Value) -> Value {
    let mut command = req.clone();
    command["workspace"] = json!(c.workspace);
    command["now"] = json!(c.now);
    command
}
fn draft(s: &Store, c: &Context, req: &Value) -> Result<Value, Fault> {
    if req["args"].get("reason").is_some() {
        let mut command = req.clone();
        command["args"]
            .as_object_mut()
            .ok_or_else(Fault::invalid)?
            .remove("reason");
        return draft(s, c, &command);
    }
    if matches!(
        req["op"].as_str(),
        Some("timer.start" | "timer.stop" | "actual.add" | "actual.correct")
    ) {
        if matches!(req["op"].as_str(), Some("timer.start" | "timer.stop")) {
            timer::authorize(s, c)?;
        }
        return timer::timer(s, &timed(c, req));
    }
    let change = match req["op"].as_str() {
        Some("demo.import") if c.origin == "ui" => {
            return demo::portfolio(s, allocation::today(&timed(c, req))?);
        }
        Some("attachment.add" | "attachment.remove" | "attachment.relink") => {
            return attachments::attachments(s, req);
        }
        Some("move.preview" | "move.commit" | "template.save" | "template.apply") => {
            return templates::templates(s, req);
        }
        Some("outline.save" | "outline.promote") => return outline::draft(s, req),
        Some("document.save" | "log.append") => return content::command(s, c, req),
        Some("view.save" | "view.copy" | "view.delete") => return views::command(s, c, req),
        Some("field.define" | "field.edit" | "field.archive" | "field.convert" | "value.set") => {
            return fields::fields(s, req);
        }
        Some("shift" | "resize" | "unschedule") => shift::shift(s, &timed(c, req)),
        Some("node.create" | "node.bind" | "node.detach" | "node.move" | "dependency.set") => {
            links::links(s, req)
        }
        Some("archive" | "unarchive" | "trash" | "restore" | "purge") => trash::trash(s, req),
        Some("undo" | "redo" | "history.clear") => history::history(s, req),
        Some("freeze" | "snapshot" | "supplement") => baseline::baseline(s, req),
        Some("get" | "tree.list" | "compare" | "history" | "batch") => Err(Fault::invalid()),
        Some("calendar.set" | "override") => calendar::calendar(s, &timed(c, req)),
        Some("block.set" | "block.remove" | "daily.check" | "complete" | "reopen") => {
            daily::daily(s, &timed(c, req))
        }
        Some("override.parent" | "clear.parent") => rollup::rollup(s, req),
        Some("allocate" | "lock" | "unlock") => allocation::allocation(s, &timed(c, req)),
        Some("day" | "duration") => Err(Fault::invalid()),
        _ => tree::tree(s, req),
    }?;
    match req["op"].as_str() {
        Some(
            "undo" | "redo" | "purge" | "history.clear" | "archive" | "unarchive"
            | "dependency.set",
        ) => Ok(change),
        Some("shift" | "resize" | "unschedule") => Ok(change),
        _ => links::refresh(s, change),
    }
}
