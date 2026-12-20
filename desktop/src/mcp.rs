use crate::{Fault, Host, Store, Value, backup, json, restore};
use std::path::Path;

fn backup_id(path: &Value) -> Result<String, Fault> {
    path.as_str()
        .and_then(|s| Path::new(s).file_name())
        .and_then(|n| n.to_str())
        .map(String::from)
        .ok_or_else(|| Fault::new("INVALID", "无法识别备份"))
}

impl axis_mcp::Runtime for Host {
    fn store(&mut self) -> &mut Store {
        &mut self.store
    }
    fn action(&mut self, op: &str, a: &Value) -> Result<Value, Fault> {
        match op {
            "backup.list" => {
                let mut items = backup::list(self)?;
                for item in items["items"].as_array_mut().ok_or_else(crate::storage)? {
                    item["backupId"] = json!(backup_id(&item["path"])?);
                    item.as_object_mut().unwrap().remove("path");
                }
                items["revision"] = json!(self.store.revision()?);
                Ok(items)
            }
            "backup" => {
                let result = backup::backup(self, "manual")?;
                Ok(
                    json!({"backupId":backup_id(&result["path"])?,"created":result["created"],"revision":self.store.revision()?}),
                )
            }
            "restore_backup" => {
                let list = backup::list(self)?;
                let item = list["items"]
                    .as_array()
                    .ok_or_else(crate::storage)?
                    .iter()
                    .find(|v| backup_id(&v["path"]).is_ok_and(|id| a["backupId"] == id))
                    .ok_or_else(|| Fault::new("NOT_FOUND", "找不到这份备份"))?;
                let mut result =
                    restore::local(self, "restore.preview", &json!({"path":item["path"]}))?;
                result["path"] = item["path"].clone();
                Ok(result)
            }
            "restore.confirm" => restore::local(self, op, a),
            "navigate" => {
                if self.lifecycle.draft {
                    return Err(Fault::new("UNSAVED", "请先保存正在编辑的内容"));
                }
                let revision = self.store.revision()?;
                crate::lifecycle::transition(self, "reopen")?;
                if let Some(change) = &self.changed {
                    change(json!({"opId":"navigate","target":a,"ids":[],"revision":revision}))
                }
                Ok(json!({"opened":true,"revision":revision,"target":a}))
            }
            _ => Err(Fault::new("FORBIDDEN", "未授权操作")),
        }
    }
}
impl Host {
    pub fn mcp_rpc(&mut self, token: &str, msg: Value) -> Value {
        if self.lifecycle.closed || self.mcp.is_none() {
            return json!({"jsonrpc":"2.0","id":msg["id"],"error":{"code":-32000,"message":"Unavailable"}});
        }
        let Ok(ctx) = self.access_context() else {
            return json!({"jsonrpc":"2.0","id":msg["id"],"error":{"code":-32000,"message":"Unavailable"}});
        };
        let service = self.mcp.take().unwrap();
        let reply = service.rpc(token, msg, &ctx, self);
        self.mcp = Some(service);
        self.notify_change();
        if reply["result"]["structuredContent"]["ticket"].is_string() {
            self.approvals_changed()
        }
        reply
    }
    pub(super) fn approvals_changed(&self) {
        if let Some(change) = &self.changed {
            change(json!({"opId":"approvals","ids":[],"revision":self.store.revision().ok()}))
        }
    }
    pub(super) fn access_decision(&mut self, op: &str, args: Value) -> Result<Value, Fault> {
        let ctx = self.access_context()?;
        let service = self
            .mcp
            .take()
            .ok_or_else(|| Fault::new("UNAVAILABLE", "本机 MCP 不可用"))?;
        let reply = service.decision(op, args, &ctx, self);
        self.mcp = Some(service);
        if op != "pending" {
            self.notify_change();
            self.approvals_changed()
        }
        Ok(reply)
    }
}
