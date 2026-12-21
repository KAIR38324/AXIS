use crate::Fault;
use rusqlite::{Connection, OptionalExtension};
use serde_json::Value;
use std::path::Path;

pub type LocalOffset = fn(time::OffsetDateTime) -> Result<time::UtcOffset, Fault>;
pub struct Store {
    pub(crate) local_offset: Option<LocalOffset>,
    pub(crate) session: String,
    pub(crate) change: Option<Value>,
    pub(crate) root: std::path::PathBuf,
    pub(crate) db: Connection,
}

impl Store {
    pub fn open(dir: &Path) -> Result<Store, Fault> {
        std::fs::create_dir_all(dir).map_err(|_| Fault::storage())?;
        let mut db = Connection::open(dir.join("axis.sqlite"))?;
        db.execute_batch("PRAGMA foreign_keys=ON; PRAGMA recursive_triggers=ON;")?;
        let tx = db.transaction()?;
        match tx.query_row("PRAGMA user_version", [], |r| r.get::<_, i64>(0))? {
            0 => tx.execute_batch(include_str!("../migrations/001.sql"))?,
            1 => (),
            _ => return Err(Fault::new("SCHEMA", "无法打开此版本的工作区")),
        }
        crate::trash::migrate_cleanup(&tx)?;
        tx.execute_batch(
            "CREATE TABLE IF NOT EXISTS link_locations(
            token TEXT PRIMARY KEY, file_id TEXT NOT NULL REFERENCES objects(id) ON DELETE CASCADE,
            path TEXT NOT NULL) STRICT",
        )?;
        tx.execute_batch("CREATE TABLE IF NOT EXISTS calendar(slot TEXT PRIMARY KEY,data TEXT NOT NULL CHECK(json_valid(data))) STRICT")?;
        tx.execute_batch("CREATE TABLE IF NOT EXISTS active_timer(slot INTEGER PRIMARY KEY CHECK(slot=1), data TEXT NOT NULL CHECK(json_valid(data))) STRICT")?;
        tx.execute_batch("CREATE TABLE IF NOT EXISTS saved_views(id TEXT PRIMARY KEY,data TEXT NOT NULL CHECK(json_valid(data))) STRICT")?;
        tx.execute_batch("CREATE TABLE IF NOT EXISTS field_defs(id TEXT PRIMARY KEY,data TEXT NOT NULL CHECK(json_valid(data))) STRICT")?;
        tx.execute_batch("CREATE TABLE IF NOT EXISTS templates(id TEXT PRIMARY KEY,data TEXT NOT NULL CHECK(json_valid(data))) STRICT")?;
        tx.execute_batch("CREATE TABLE IF NOT EXISTS outlines(
            date TEXT NOT NULL, project TEXT NOT NULL, data TEXT NOT NULL CHECK(json_type(data)='array'),
            PRIMARY KEY(date,project)) STRICT")?;
        let session = tx.query_row("SELECT hex(randomblob(16))", [], |r| r.get(0))?;
        tx.commit()?;
        let store = Self {
            session,
            local_offset: None,
            change: None,
            db,
            root: dir.canonicalize().map_err(|_| Fault::storage())?,
        };
        let _ = crate::trash::cleanup(&store);
        Ok(store)
    }
    /// Change produced by the last execute call. Replays, reads and errors produce none.
    pub fn take_change(&mut self) -> Option<Value> {
        self.change.take()
    }
    pub fn set_local_offset(&mut self, resolve: LocalOffset) {
        self.local_offset = Some(resolve);
    }
    pub fn revision(&self) -> Result<i64, Fault> {
        Ok(self
            .db
            .query_row("SELECT revision FROM workspace", [], |r| r.get(0))?)
    }
    pub fn get(&self, id: &str) -> Result<Value, Fault> {
        let data: String = self
            .db
            .query_row("SELECT data FROM objects WHERE id=?", [id], |r| r.get(0))
            .optional()?
            .ok_or(Fault::new("NOT_FOUND", "对象不存在"))?;
        serde_json::from_str(&data).map_err(|_| Fault::storage())
    }
}
