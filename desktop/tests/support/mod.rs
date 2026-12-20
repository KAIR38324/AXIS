#![allow(dead_code)]
#[path = "../../../core/tests/support/mod.rs"]
mod core_fixture;

use axis_desktop::Host;
use serde_json::{Value, json};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use time::{OffsetDateTime, format_description::well_known::Rfc3339};

pub struct Rig {
    hosts: Vec<Host>,
    path: PathBuf,
    now: Arc<Mutex<OffsetDateTime>>,
    fail_receipt: bool,
    fail_verify: bool,
    fail_copy: bool,
    _root: tempfile::TempDir,
}

impl Rig {
    pub fn demo() -> Self {
        let (root, path) = core_fixture::Lab::demo().into_fixture();
        Self::start(root, path)
    }
    pub fn empty() -> Self {
        let root = tempfile::tempdir().unwrap();
        let path = root.path().join("empty");
        Self::start(root, path)
    }
    fn start(root: tempfile::TempDir, path: PathBuf) -> Self {
        let now = Arc::new(Mutex::new(
            OffsetDateTime::parse("2026-12-21T08:00:00+08:00", &Rfc3339).unwrap(),
        ));
        let mut r = Self {
            hosts: vec![],
            path,
            now,
            fail_receipt: false,
            fail_verify: false,
            fail_copy: false,
            _root: root,
        };
        r.launch();
        r
    }
    pub fn path(&self) -> &Path {
        &self.path
    }
    pub fn host(&mut self) -> &mut Host {
        &mut self.hosts[0]
    }
    fn launch(&mut self) {
        let clock = self.now.clone();
        match Host::open_installation_with_clock(&self.path, None, move || *clock.lock().unwrap()) {
            Ok(host) => self.hosts.push(host),
            Err(e) => assert_eq!(e.code, "ALREADY_OPEN"),
        }
    }
    pub fn stop(&mut self) {
        self.hosts.clear();
    }
    pub fn restart(&mut self) {
        self.hosts.clear();
        self.launch();
    }
    pub fn advance_days(&mut self, n: u32) {
        *self.now.lock().unwrap() += time::Duration::days(n.into());
    }
    pub fn fail(&mut self, point: &str) {
        if point == "copy" {
            self.fail_copy = true;
            return;
        }
        if point == "backup.verify" {
            self.fail_verify = true;
            return;
        }
        assert!(matches!(point, "receipt" | "flush"));
        self.fail_receipt = true;
    }
    pub fn call(&mut self, op: &str, mut args: Value) -> Value {
        if op == "storage.move" && args["to"] == "second" {
            let target = self.path.with_file_name("second");
            std::fs::create_dir(&target).unwrap();
            args["to"] = json!(target);
        }
        // Make a managed file disappear for the duration of the copy.
        let missing = std::mem::take(&mut self.fail_copy).then(|| {
            let path = self.host().data_dir().join("attachments/SHARED");
            std::fs::rename(&path, path.with_extension("hidden")).unwrap();
            path
        });
        if op == "host.launch" {
            self.launch();
            return json!({"workspace":self.path,"writers":self.hosts.len()});
        }
        let inject = std::mem::take(&mut self.fail_receipt).then(|| {
            let db = rusqlite::Connection::open(self.host().data_dir().join("axis.sqlite")).unwrap();
            db.execute_batch("CREATE TRIGGER fail_receipt BEFORE INSERT ON receipts BEGIN SELECT RAISE(ABORT, 'receipt'); END;").unwrap();
            db
        });
        let mut req = json!({"op":op});
        for field in ["key", "revision"] {
            if let Some(value) = args.as_object_mut().and_then(|a| a.remove(field)) {
                req[field] = value;
            }
        }
        req["args"] = args;
        // Introduce a dangling link in this isolated database. The snapshot
        // must fail its real foreign_key_check before the old backup is pruned.
        let broken=std::mem::take(&mut self.fail_verify).then(||{
 let db=rusqlite::Connection::open(self.host().data_dir().join("axis.sqlite")).unwrap();
 db.execute_batch("PRAGMA foreign_keys=OFF; INSERT INTO link_locations VALUES('broken','absent','missing');").unwrap();
 db
});
        let result = self.host().dispatch(req);
        if let Some(path) = missing {
            std::fs::rename(path.with_extension("hidden"), path).unwrap();
        }
        if let Some(db) = broken {
            db.execute("DELETE FROM link_locations WHERE token='broken'", [])
                .unwrap();
        }
        if let Some(db) = inject {
            db.execute_batch("DROP TRIGGER fail_receipt").unwrap();
        }
        result
    }
}
