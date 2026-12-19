pub mod baseline;
pub mod commit;
pub mod store;
pub mod tree;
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
}
impl Fault {
    pub fn new(code: &'static str, message: &'static str) -> Self {
        Self { code, message }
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
    dispatch(s, c, &req).unwrap_or_else(|e| {
        if e.code == "FORBIDDEN" {
            json!({"code":e.code})
        } else {
            json!({"code":e.code,"message":e.message})
        }
    })
}

fn dispatch(s: &mut Store, c: &Context, req: &Value) -> Result<Value, Fault> {
    match req["op"].as_str() {
        Some("get" | "tree.list" | "compare" | "history") => {
            commit::authorize(s, c, req, "read")?;
            match req["op"].as_str() {
                Some("compare") => baseline::baseline(s, req),
                Some("history") => {
                    commit::require_all(c)?;
                    let count: i64 =
                        s.db.query_row("SELECT count(*) FROM events", [], |row| row.get(0))?;
                    Ok(json!({"count":count}))
                }
                _ => {
                    let data = tree::tree(s, req)?;
                    commit::check_object(c, &data)?;
                    Ok(data)
                }
            }
        }
        _ => commit::commit(s, c, req, &Value::Null),
    }
}

// Resolve commands only after checking for a durable receipt.
fn draft(s: &Store, req: &Value) -> Result<Value, Fault> {
    match req["op"].as_str() {
        Some("freeze" | "snapshot" | "supplement") => baseline::baseline(s, req),
        Some("get" | "tree.list" | "compare" | "history" | "batch") => Err(Fault::invalid()),
        _ => tree::tree(s, req),
    }
}
