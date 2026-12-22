mod approval;
mod catalog;
mod grants;
#[cfg(windows)]
mod pipe;
mod query;
mod window;
mod write;
use axis_core::{Context, Fault, Store, execute};
use grants::Grants;
#[cfg(windows)]
pub use pipe::{Dispatch, Listener, serve, stdio};
use serde_json::{Value, json};
use std::path::Path;

#[derive(Clone, Copy)]
pub struct LocalConfig(pub uuid::Uuid);
pub struct Service {
    grants: Grants,
    pending: std::cell::RefCell<Vec<approval::Ticket>>,
}
pub trait Runtime {
    fn store(&mut self) -> &mut Store;
    fn action(&mut self, _op: &str, _args: &Value) -> Result<Value, Fault> {
        Err(Fault::new("UNAVAILABLE", "需要桌面宿主"))
    }
}
impl Runtime for Store {
    fn store(&mut self) -> &mut Store {
        self
    }
}
fn fail(e: Fault) -> Value {
    json!({"code":e.code})
}
fn rpc_error(id: &Value, code: i32, message: &str) -> Value {
    json!({"jsonrpc":"2.0","id":id,"error":{"code":code,"message":message}})
}
fn discovery_result(method: &str, auth: &Context) -> Option<Value> {
    match method {
        "initialize" => Some(
            json!({"protocolVersion":"2025-06-18","serverInfo":{"name":"axis","version":env!("CARGO_PKG_VERSION")},"capabilities":{"tools":{}}}),
        ),
        "ping" => Some(json!({})),
        "tools/list" => Some(json!({"tools":catalog::catalog(auth)})),
        _ => None,
    }
}
impl Service {
    pub fn open(home: &Path) -> Result<Self, Fault> {
        Ok(Self {
            grants: Grants::open(home)?,
            pending: Default::default(),
        })
    }
    pub fn config(&self) -> LocalConfig {
        LocalConfig(self.grants.channel)
    }
    pub fn local(&self, op: &str, args: Value, ctx: &Context) -> Value {
        self.grants
            .local(op, &args, ctx)
            .unwrap_or_else(|e| json!({"code":e.code,"message":e.message}))
    }
    pub fn rpc(&self, token: &str, msg: Value, ctx: &Context, store: &mut dyn Runtime) -> Value {
        let id = &msg["id"];
        if msg["jsonrpc"] != "2.0"
            || !msg["method"].is_string()
            || !(id.is_null() || id.is_string() || id.is_number())
        {
            return rpc_error(id, -32600, "Invalid Request");
        }
        if id.is_null() {
            return Value::Null;
        }
        let auth = self.grants.authorize(token, "read", ctx);
        if auth.is_err() && msg["method"] != "tools/call" {
            return rpc_error(id, -32001, "Unauthorized");
        }
        let p = &msg["params"];
        let result = match msg["method"].as_str().unwrap() {
            "tools/call" => {
                if !p["name"].is_string() || p.get("arguments").is_some_and(|v| !v.is_object()) {
                    return rpc_error(id, -32602, "Invalid params");
                }
                let data = auth
                    .and_then(|c| {
                        self.call(
                            store,
                            &c,
                            p["name"].as_str().unwrap(),
                            p.get("arguments").cloned().unwrap_or_else(|| json!({})),
                        )
                    })
                    .unwrap_or_else(fail);
                json!({"content":[{"type":"text","text":data.to_string()}],"structuredContent":data,"isError":data.get("code").is_some()})
            }
            method => match discovery_result(method, auth.as_ref().unwrap()) {
                Some(result) => result,
                None => return rpc_error(id, -32601, "Method not found"),
            },
        };
        json!({"jsonrpc":"2.0","id":id,"result":result})
    }
    fn call(
        &self,
        s: &mut dyn Runtime,
        c: &Context,
        name: &str,
        args: Value,
    ) -> Result<Value, Fault> {
        let tool = catalog::TOOLS
            .iter()
            .find(|t| t.name == name)
            .ok_or_else(|| Fault::new("UNKNOWN_TOOL", "未知能力"))?;
        if !tool.allowed(c) {
            return Err(denied());
        }
        if args.as_object().unwrap().keys().any(|k| {
            matches!(
                k.as_str(),
                "path"
                    | "location"
                    | "actor"
                    | "scopes"
                    | "workspace"
                    | "allowed"
                    | "origin"
                    | "session"
                    | "token"
            )
        }) {
            return Err(invalid());
        }
        let mut args = args;
        if (tool.op == "shift"
            || (tool.op == "preview" && args.get("action").is_none_or(|a| a == "shift")))
            && let Some(id) = args.as_object_mut().unwrap().remove("id")
        {
            if args.get("ids").is_some() {
                return Err(invalid());
            }
            args["ids"] = json!([id]);
        }
        match tool.kind {
            catalog::Kind::Read => query::query(s.store(), c, tool.op, args),
            catalog::Kind::Write => write::write(s.store(), c, tool, args),
            catalog::Kind::Approve | catalog::Kind::Backup => self.propose(s, c, tool.op, args),
            catalog::Kind::Window => window::navigate(s, c, args),
        }
    }
}
fn denied() -> Fault {
    Fault::new("FORBIDDEN", "没有访问权限")
}
fn invalid() -> Fault {
    Fault::new("INVALID", "参数无效")
}
