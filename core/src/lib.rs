pub mod baseline;
pub mod store;
pub mod tree;
use rusqlite::params;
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
    dispatch(s, c, &req).unwrap_or_else(|e| json!({"code":e.code,"message":e.message}))
}
fn dispatch(s: &mut Store, c: &Context, req: &Value) -> Result<Value, Fault> {
    match req["op"].as_str() {
        Some("get" | "tree.list") => tree::tree(s, req),
        Some("compare") => baseline::baseline(s, req),
        Some("freeze" | "snapshot" | "supplement") => apply(s, c, req, baseline::baseline(s, req)?),
        _ => apply(s, c, req, tree::tree(s, req)?),
    }
}

// C4 will centralize batch validation and receipts.
fn apply(s: &mut Store, c: &Context, req: &Value, mut draft: Value) -> Result<Value, Fault> {
    let expected = req["revision"].as_i64().ok_or_else(Fault::invalid)?;
    let key = req["key"]
        .as_str()
        .filter(|k| !k.is_empty())
        .ok_or_else(Fault::invalid)?;
    let tx = s.db.transaction()?;
    if tx.execute(
        "UPDATE workspace SET revision=revision+1 WHERE revision=?",
        [expected],
    )? != 1
    {
        return Err(Fault::new("CONFLICT", "版本已变化"));
    }
    let revision = expected + 1;
    let op_id = format!("op-{revision}");
    for object in draft["after"].as_array().ok_or_else(Fault::invalid)? {
        tx.execute(
            "INSERT INTO objects(id,data) VALUES (?,?) ON CONFLICT(id) DO UPDATE SET data=excluded.data",
            params![object["id"].as_str(), object.to_string()],
        )?;
    }
    if draft.get("snapshots").is_some() {
        baseline::append(&tx, c, &mut draft)?;
    }
    let event = json!({"actor":c.actor,"now":c.now,"origin":c.origin,"key":key,"op":req["op"],"draft":draft});
    tx.execute(
        "INSERT INTO events(revision,op_id,data) VALUES (?,?,?)",
        params![revision, op_id, event.to_string()],
    )?;
    tx.commit()?;
    let mut result = draft["result"].clone();
    result["opId"] = json!(op_id);
    result["revision"] = json!(revision);
    Ok(result)
}
