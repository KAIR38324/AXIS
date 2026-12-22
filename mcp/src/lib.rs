mod approval;
mod catalog;
mod grants;
mod inputs;
#[cfg(windows)]
mod pipe;
mod query;
mod validate;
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
    diagnostics: std::cell::RefCell<std::collections::VecDeque<Value>>,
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
            diagnostics: Default::default(),
            grants: Grants::open(home)?,
            pending: Default::default(),
        })
    }
    pub fn config(&self) -> LocalConfig {
        LocalConfig(self.grants.channel)
    }
    pub fn local(&self, op: &str, args: Value, ctx: &Context) -> Value {
        if op == "diagnostics" {
            return json!({"entries":*self.diagnostics.borrow()});
        }
        self.grants
            .local(op, &args, ctx)
            .unwrap_or_else(|e| json!({"code":e.code,"message":e.message}))
    }
    pub fn rpc(&self, token: &str, msg: Value, ctx: &Context, store: &mut dyn Runtime) -> Value {
        let start = std::time::Instant::now();
        let result = self.dispatch(token, &msg, ctx, store);
        // Never retain caller-provided text, arguments, payloads or credentials.
        let method = match msg["method"].as_str() {
            Some("tools/call") => catalog::TOOLS
                .iter()
                .find(|t| t.name == msg["params"]["name"])
                .map_or("unknown", |t| t.name),
            Some(m @ ("initialize" | "ping" | "tools/list")) => m,
            _ => "unknown",
        };
        let code = if let Some(n) = result["error"]["code"].as_i64() {
            n.to_string()
        } else {
            result["result"]["structuredContent"]["code"]
                .as_str()
                .unwrap_or("OK")
                .to_owned()
        };
        let mut entries = self.diagnostics.borrow_mut();
        if entries.len() >= 100 {
            entries.pop_back();
        }
        entries.push_front(
            json!({"time":ctx.now,"method":method,"code":code,"ms":start.elapsed().as_millis()}),
        );
        result
    }
    fn dispatch(&self, token: &str, msg: &Value, ctx: &Context, store: &mut dyn Runtime) -> Value {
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
        if let Err(problem) = validate::validate(tool, c, &args) {
            return Ok(problem);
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
        let revision = args.get("revision").cloned();
        let output = match tool.kind {
            catalog::Kind::Read => query::query(s.store(), c, tool.op, args),
            catalog::Kind::Write => write::write(s.store(), c, tool, args),
            catalog::Kind::Approve | catalog::Kind::Backup => self.propose(s, c, tool.op, args),
            catalog::Kind::Window => window::navigate(s, c, args),
        };
        let mut result = match output {
            Ok(v) => v,
            Err(e) if matches!(e.code, "INVALID" | "CONFLICT" | "KEY_REUSE") => {
                json!({"code":e.code,"message":e.message})
            }
            Err(e) => return Err(e),
        };
        match result["code"].as_str() {
            Some("CONFLICT") if revision.is_some() => {
                let now = s.store().revision()?;
                if revision != Some(json!(now)) {
                    result["field"] = json!("revision");
                    result["expected"] = json!("重新读取当前版本，核对变更后再提交");
                    result["currentRevision"] = json!(now);
                    result["message"] = json!(format!(
                        "revision 已过期，当前版本 {now}，请重新读取后再提交"
                    ));
                }
            }
            Some("KEY_REUSE") => {
                result["field"] = json!("key");
                result["expected"] = json!("每个新操作使用新 key，仅原请求重试时复用");
            }
            Some("INVALID") => {
                if let Some(path) = result["field"].as_str() {
                    let expected = result["expected"]
                        .as_str()
                        .unwrap_or("检查条目状态和参数组合");
                    result["message"] = json!(format!("{path}：{expected}"));
                } else {
                    return Ok(validate::fallback(tool.op));
                }
            }
            _ => {}
        }
        Ok(result)
    }
}
fn denied() -> Fault {
    Fault::new("FORBIDDEN", "没有访问权限")
}
fn invalid() -> Fault {
    Fault::new("INVALID", "参数无效")
}
