use axis_core::{Context, Fault};
use rusqlite::{Connection, OptionalExtension, params};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::path::Path;
use uuid::Uuid;

pub struct Grants {
    pub(super) db: Connection,
    pub channel: Uuid,
}
pub const SCOPES: &[&str] = &[
    "read",
    "write",
    "calendar",
    "structure",
    "baseline",
    "files",
    "history",
    "maintenance",
    "window",
];
fn invalid() -> Fault {
    Fault::new("INVALID", "请选择客户端、项目和权限")
}
fn denied() -> Fault {
    Fault::new("UNAUTHORIZED", "客户端未授权或授权已撤销")
}
fn list(v: &Value) -> Result<Vec<String>, Fault> {
    let values: Vec<String> = serde_json::from_value(v.clone()).map_err(|_| invalid())?;
    if values.is_empty() || values.iter().any(|v| v.trim().is_empty()) {
        return Err(invalid());
    }
    Ok(values)
}
fn fingerprint(token: &str) -> Vec<u8> {
    Sha256::digest(token.as_bytes()).to_vec()
}
impl Grants {
    pub fn open(home: &Path) -> Result<Self, Fault> {
        std::fs::create_dir_all(home).map_err(|_| Fault::new("STORAGE", "无法打开授权目录"))?;
        let db = Connection::open(home.join("access.sqlite"))?;
        db.execute_batch("CREATE TABLE IF NOT EXISTS grants(client TEXT PRIMARY KEY,principal TEXT NOT NULL UNIQUE,hash BLOB NOT NULL UNIQUE,workspace TEXT NOT NULL,projects TEXT NOT NULL,scopes TEXT NOT NULL);
         CREATE TABLE IF NOT EXISTS transport(id INTEGER PRIMARY KEY,channel TEXT NOT NULL);
         CREATE TABLE IF NOT EXISTS decisions(actor TEXT, keyhash BLOB, request BLOB, result TEXT, PRIMARY KEY(actor,keyhash));")?;
        db.execute(
            "INSERT OR IGNORE INTO transport VALUES(1,?)",
            [Uuid::new_v4().to_string()],
        )?;
        let channel: String =
            db.query_row("SELECT channel FROM transport WHERE id=1", [], |r| r.get(0))?;
        Ok(Self {
            db,
            channel: channel.parse().map_err(|_| invalid())?,
        })
    }
    pub fn local(&self, op: &str, args: &Value, local: &Context) -> Result<Value, Fault> {
        if local.origin != "ui" {
            return Err(denied());
        }
        if op == "clients" {
            let mut stmt = self.db.prepare(
                "SELECT client,projects,scopes FROM grants WHERE workspace=? ORDER BY client",
            )?;
            let mut rows = stmt.query([&local.workspace])?;
            let mut clients = Vec::new();
            while let Some(row) = rows.next()? {
                let read = |i: usize| -> Result<Value, Fault> {
                    serde_json::from_str(&row.get::<_, String>(i)?).map_err(|_| invalid())
                };
                clients.push(
                    json!({"client":row.get::<_,String>(0)?,"projects":read(1)?,"scopes":read(2)?}),
                );
            }
            return Ok(json!({"clients":clients}));
        }
        let name = args["client"]
            .as_str()
            .map(str::trim)
            .filter(|n| !n.is_empty() && n.len() <= 180 && !n.chars().any(char::is_control))
            .ok_or_else(invalid)?;
        if op == "revoke" {
            let count = self.db.execute(
                "DELETE FROM grants WHERE client=? AND workspace=?",
                params![name, local.workspace],
            )?;
            return Ok(json!({"revoked":count==1}));
        }
        if op != "grant" {
            return Err(invalid());
        }
        let scopes = list(&args["scopes"])?;
        let projects = list(&args["projects"])?;
        if scopes.iter().any(|s| !SCOPES.contains(&s.as_str()))
            || !scopes.iter().any(|s| s == "read")
        {
            return Err(invalid());
        }
        let token = format!("{}{}", Uuid::new_v4().simple(), Uuid::new_v4().simple());
        let principal = format!("mcp:{}:{}", name, Uuid::new_v4());
        self.db.execute(
            "INSERT OR REPLACE INTO grants VALUES(?,?,?,?,?,?)",
            params![
                name,
                principal,
                fingerprint(&token),
                local.workspace,
                json!(projects).to_string(),
                json!(scopes).to_string()
            ],
        )?;
        Ok(json!({"client":name,"token":token,"channel":self.channel.to_string()}))
    }
    pub fn authorize(&self, token: &str, scope: &str, local: &Context) -> Result<Context, Fault> {
        self.authorize_bound(token, scope, &local.workspace, &local.now)
    }

    // Only for protocol discovery while the desktop is absent. This context must
    // never authorize workspace operations. The live host checks its own workspace.
    #[cfg(windows)]
    pub(super) fn discovery(home: &Path, channel: Uuid, token: &str) -> Result<Context, Fault> {
        let db = Connection::open_with_flags(
            home.join("access.sqlite"),
            rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY,
        )?;
        db.busy_timeout(std::time::Duration::from_millis(250))?;
        let workspace: String = db
            .query_row(
                "SELECT workspace FROM grants WHERE hash=? AND EXISTS
             (SELECT 1 FROM transport WHERE id=1 AND channel=?)",
                params![fingerprint(token), channel.to_string()],
                |r| r.get(0),
            )
            .optional()?
            .ok_or_else(denied)?;
        Self { db, channel }.authorize_bound(token, "read", &workspace, "")
    }

    fn authorize_bound(
        &self,
        token: &str,
        scope: &str,
        workspace: &str,
        now: &str,
    ) -> Result<Context, Fault> {
        if token.len() != 64 {
            return Err(denied());
        }
        let (actor, projects, scopes): (String, String, String) = self
            .db
            .query_row(
                "SELECT principal,projects,scopes FROM grants WHERE hash=? AND workspace=?",
                params![fingerprint(token), workspace],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
            )
            .optional()?
            .ok_or_else(denied)?;
        let scopes = list(&serde_json::from_str(&scopes).map_err(|_| denied())?)?;
        if !scopes.iter().any(|s| s == scope) {
            return Err(Fault::new("FORBIDDEN", "没有访问权限"));
        }
        Ok(Context {
            actor,
            origin: "mcp".into(),
            workspace: workspace.rsplit('|').next().unwrap_or_default().to_owned(),
            now: now.to_owned(),
            scopes,
            projects: list(&serde_json::from_str(&projects).map_err(|_| denied())?)?,
        })
    }
}
