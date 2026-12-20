use super::{Context, Fault, Runtime, Service, Value, denied, execute, fail, invalid, json, write};
use rusqlite::{OptionalExtension, params};
use sha2::{Digest, Sha256};
use time::{Duration, OffsetDateTime, format_description::well_known::Rfc3339};
use uuid::Uuid;

pub(super) struct Ticket {
    id: String,
    client: Context,
    request: Value,
    preview: Value,
    issued: OffsetDateTime,
    expires: OffsetDateTime,
}
fn now(c: &Context) -> Result<OffsetDateTime, Fault> {
    OffsetDateTime::parse(&c.now, &Rfc3339).map_err(|_| invalid())
}
fn digest(v: &Value) -> Vec<u8> {
    Sha256::digest(v.to_string().as_bytes()).to_vec()
}
fn conflict() -> Fault {
    Fault::new("CONFLICT", "内容已经改变")
}
fn expired() -> Fault {
    Fault::new("EXPIRED", "申请已过期")
}
fn unavailable() -> Fault {
    Fault::new("UNAVAILABLE", "无法记录申请")
}
impl Ticket {
    fn current(&self, time: OffsetDateTime) -> bool {
        time >= self.issued && time < self.expires
    }
    fn brief(&self) -> Value {
        json!({"code":"CONFIRM_REQUIRED","ticket":self.id,"expiresAt":self.expires.format(&Rfc3339).ok(),"revision":self.request["revision"]})
    }
    fn display(&self) -> Value {
        let p = &self.preview;
        let mut v = self.brief();
        v["operation"] = self.request["op"].clone();
        v["client"] = json!(
            self.client
                .actor
                .strip_prefix("mcp:")
                .and_then(|a| a.rsplit_once(':'))
                .map(|a| a.0)
        );
        v["count"] = p["count"].clone();
        v["irreversible"] = p["irreversible"].clone();
        match self.request["op"].as_str() {
            Some("purge") => {
                let rows = p["before"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .filter(|r| p["remove"].as_array().is_some_and(|a| a.contains(&r["id"])))
                    .map(|r| json!({"id":r["id"],"name":r["name"]}))
                    .collect::<Vec<_>>();
                v["rows"] = json!(rows);
                v["history"] = json!(p["retired"].as_array().map(Vec::len));
                v["assets"] = json!(p["assets"].as_array().map(Vec::len));
            }
            Some("history.clear") => {
                v["assets"] = json!(p["detachedFiles"].as_array().map(Vec::len));
            }
            Some("restore_backup") => {
                v["path"] = p["path"].clone();
                v["preview"] = p.clone();
                v["preview"].as_object_mut().unwrap().remove("token");
            }
            _ => {
                v["definition"] = self.request["args"].clone();
                v["impact"] = p.clone();
                v["impact"].as_object_mut().unwrap().remove("preview");
            }
        }
        v
    }
}
impl Service {
    fn still_granted(&self, local: &Context, t: &Ticket) -> Result<bool, Fault> {
        Ok(self.grants.db.query_row(
            "SELECT EXISTS(SELECT 1 FROM grants WHERE principal=? AND workspace=?)",
            params![t.client.actor, local.workspace],
            |r| r.get(0),
        )?)
    }
    fn remember(&self, c: &Context, req: &Value, result: &Value) -> Result<(), Fault> {
        self.grants.db.execute("INSERT INTO decisions VALUES(?,?,?,?) ON CONFLICT(actor,keyhash) DO UPDATE SET result=excluded.result",params![c.actor,digest(&req["key"]),digest(req),result.to_string()])?;
        Ok(())
    }
    pub(super) fn propose(
        &self,
        host: &mut dyn Runtime,
        c: &Context,
        op: &str,
        mut args: Value,
    ) -> Result<Value, Fault> {
        if op == "backup.list" {
            return host.action(op, &json!({}));
        }
        let now = now(c)?;
        let rev = host.store().revision()?;
        if op != "backup" {
            let fields = args.as_object_mut().ok_or_else(invalid)?;
            fields
                .entry("key")
                .or_insert_with(|| json!(Uuid::new_v4().to_string()));
            fields.entry("revision").or_insert(json!(rev));
        }
        let req = write::envelope(op, args)?;
        let a = &req["args"];
        if a.get("confirm").is_some() || a.get("cancel").is_some() || a.get("ticket").is_some() {
            return Err(invalid());
        }
        let saved: Option<(Vec<u8>, String)> = self
            .grants
            .db
            .query_row(
                "SELECT request,result FROM decisions WHERE actor=? AND keyhash=?",
                params![c.actor, digest(&req["key"])],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .optional()?;
        if let Some((hash, data)) = saved {
            if hash != digest(&req) {
                return Err(Fault::new("KEY_REUSE", "同一键对应不同申请"));
            }
            let result: Value = serde_json::from_str(&data).map_err(|_| unavailable())?;
            if result["code"] == "CONFIRM_REQUIRED"
                && !self
                    .pending
                    .borrow()
                    .iter()
                    .any(|t| result["ticket"] == t.id && t.current(now))
            {
                return Err(expired());
            }
            return Ok(result);
        }
        if req["revision"] != rev {
            return Err(conflict());
        }
        if op == "backup" {
            self.remember(c, &req, &json!({"code":"UNAVAILABLE"}))?;
            let result = host.action(op, &json!({})).unwrap_or_else(fail);
            self.remember(c, &req, &result)?;
            return Ok(result);
        }
        if self.pending.borrow().iter().any(|t| {
            t.request["op"] == op
                && t.current(now)
                && self
                    .grants
                    .db
                    .query_row(
                        "SELECT EXISTS(SELECT 1 FROM grants WHERE principal=?)",
                        [&t.client.actor],
                        |r| r.get::<_, bool>(0),
                    )
                    .unwrap_or(true)
        }) {
            return Err(Fault::new("PENDING", "已有同类申请等待处理"));
        }
        // Confirmation uses a local-only preview. Retain the grant identity and project restrictions.
        let mut client = c.clone();
        client.origin = "ui".to_string();
        client.scopes.push(op.to_string());
        let preview = if op == "restore_backup" {
            if !a["backupId"].is_string() || a.as_object().unwrap().len() != 1 {
                return Err(invalid());
            }
            host.action(op, a)?
        } else {
            let mut p = execute(host.store(), &client, req.clone());
            if let Some(code) = p["code"].as_str()
                && code != "CONFIRM_REQUIRED"
            {
                return Ok(json!({"code":code}));
            }
            if op == "field.convert" {
                if !p["preview"].is_string() {
                    return Err(invalid());
                }
            } else if !p["token"].is_string() {
                return Err(invalid());
            }
            p.as_object_mut().ok_or_else(invalid)?.remove("events");
            p
        };
        if host.store().revision()? != rev {
            return Err(conflict());
        }
        let ticket = Ticket {
            id: Uuid::new_v4().to_string(),
            client,
            request: req,
            preview,
            issued: now,
            expires: now + Duration::minutes(5),
        };
        let result = ticket.brief();
        self.remember(c, &ticket.request, &result)?;
        let mut queue = self.pending.borrow_mut();
        queue.retain(|t| t.request["op"] != op && t.current(now));
        queue.push(ticket);
        Ok(result)
    }
    pub fn decision(
        &self,
        op: &str,
        args: Value,
        local: &Context,
        host: &mut dyn Runtime,
    ) -> Value {
        self.decide(op, &args, local, host).unwrap_or_else(fail)
    }
    fn decide(
        &self,
        op: &str,
        args: &Value,
        local: &Context,
        host: &mut dyn Runtime,
    ) -> Result<Value, Fault> {
        if local.origin != "ui" {
            return Err(denied());
        }
        let time = now(local)?;
        let mut queue = self.pending.borrow_mut();
        if op == "pending" {
            let mut items = vec![];
            for t in queue.iter() {
                if t.current(time) && self.still_granted(local, t)? {
                    items.push(t.display())
                }
            }
            return Ok(json!({"items":items}));
        }
        let index = queue
            .iter()
            .position(|t| args["ticket"] == t.id)
            .ok_or_else(expired)?;
        let restore = queue[index].request["op"] == "restore_backup";
        if op != "reject" && op != if restore { "restore" } else { "approve" } {
            return Err(denied());
        }
        let mut t = queue.remove(index);
        if !self.still_granted(local, &t)? {
            return Err(denied());
        }
        if !t.current(time) {
            return Err(expired());
        }
        let result = if op == "reject" {
            json!({"code":"REJECTED"})
        } else if host.store().revision()? != t.request["revision"] {
            fail(conflict())
        } else if restore {
            host.action("restore.confirm", &t.preview)
                .unwrap_or_else(fail)
        } else {
            let mut req = t.request.clone();
            req["args"]["confirm"] = if req["op"] == "field.convert" {
                t.preview["preview"].clone()
            } else {
                t.preview["token"].clone()
            };
            t.client.now = local.now.clone();
            execute(host.store(), &t.client, req)
        };
        // Keep the session, rollback paths and internal preview opaque to assistants.
        let mut receipt = json!({});
        for key in [
            "code",
            "opId",
            "revision",
            "restored",
            "purged",
            "cleared",
            "cleanupPending",
        ] {
            if let Some(v) = result.get(key) {
                receipt[key] = v.clone()
            }
        }
        self.remember(&t.client, &t.request, &receipt)?;
        Ok(result)
    }
}
