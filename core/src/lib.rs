pub mod store;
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
    let args = &req["args"];
    match req["op"].as_str() {
        Some("get") => s.get(args["id"].as_str().ok_or_else(Fault::invalid)?),
        Some("project.create") => apply(s, c, req, create_project(s, args)?),
        _ => Err(Fault::new("UNKNOWN_OP", "未知操作")),
    }
}

fn create_project(s: &Store, args: &Value) -> Result<Value, Fault> {
    let name = args["name"]
        .as_str()
        .filter(|n| !n.trim().is_empty())
        .ok_or_else(Fault::invalid)?;
    let id: String =
        s.db.query_row("SELECT lower(hex(randomblob(16)))", [], |r| r.get(0))?;
    let project = json!({"id":id,"kind":"project","name":name});
    Ok(json!({"before":[],"after":[project],"affected":[id],"result":project}))
}

// C1 only inserts new projects. C4 will centralize batch validation and receipts.
fn apply(s: &mut Store, c: &Context, req: &Value, draft: Value) -> Result<Value, Fault> {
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
    let project = &draft["after"][0];
    tx.execute(
        "INSERT INTO objects(id,data) VALUES (?,?)",
        params![project["id"].as_str(), project.to_string()],
    )?;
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
