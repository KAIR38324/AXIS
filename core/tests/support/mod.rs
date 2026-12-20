#![allow(dead_code)]
use axis_core::{Context, Store, execute};
use serde_json::{Value, json};
use std::path::{Path, PathBuf};
use tempfile::TempDir;

pub struct Lab {
    store: Option<Store>,
    pub context: Context,
    dir: PathBuf,
    _root: TempDir,
    serial: u64,
    fail_receipt: bool,
}

fn component(name: &str) -> &str {
    assert!(Path::new(name).file_name() == Some(name.as_ref()) && !name.contains(':'));
    name
}
impl Lab {
    pub fn at(dir: &str) -> Self {
        let root = tempfile::tempdir().unwrap();
        let path = root.path().join(component(dir));
        Self {
            store: Some(Store::open(&path).unwrap()),
            context: Context {
                actor: "local".into(),
                workspace: dir.into(),
                scopes: vec!["*".into()],
                projects: vec!["*".into()],
                now: "2026-12-21T08:00:00+08:00".into(),
                origin: "ui".into(),
            },
            dir: path,
            _root: root,
            serial: 0,
            fail_receipt: false,
        }
    }
    pub fn into_fixture(self) -> (TempDir, PathBuf) {
        (self._root, self.dir)
    }

    pub fn reopen(&mut self) {
        drop(self.store.take());
        self.store = Some(Store::open(&self.dir).unwrap())
    }
    pub fn file(&self, name: &str) -> PathBuf {
        let path = self.dir.join("attachments").join(component(name));
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(&path, b"synthetic attachment").unwrap();
        path
    }

    pub(crate) fn fixture_db(&self) -> rusqlite::Connection {
        let db = rusqlite::Connection::open(self.dir.join("axis.sqlite")).unwrap();
        db.execute_batch("PRAGMA foreign_keys=ON; PRAGMA recursive_triggers=ON;")
            .unwrap();
        db
    }
    pub fn fail_next(&mut self, point: &str) {
        assert_eq!(point, "receipt");
        self.fail_receipt = true;
    }
    pub fn call(&mut self, op: &str, mut args: Value) -> Value {
        let fail = std::mem::take(&mut self.fail_receipt);
        if fail {
            self.fixture_db().execute_batch("CREATE TRIGGER fail_receipt BEFORE INSERT ON receipts BEGIN SELECT RAISE(ABORT, 'receipt'); END;").unwrap();
        }
        let store = self.store.as_mut().unwrap();
        self.serial += 1;
        let key = args
            .as_object_mut()
            .and_then(|a| a.remove("key"))
            .unwrap_or_else(|| json!(format!("lab-{}", self.serial)));
        let revision = args
            .as_object_mut()
            .and_then(|a| a.remove("revision"))
            .unwrap_or_else(|| json!(store.revision().unwrap()));
        let reply = execute(
            store,
            &self.context,
            json!({"op":op,"args":args,"key":key,"revision":revision}),
        );
        if fail {
            self.fixture_db()
                .execute_batch("DROP TRIGGER fail_receipt")
                .unwrap();
        }
        reply
    }
    pub fn demo() -> Self {
        let h = Self::at("样本");
        let mut db = h.fixture_db();
        let tx = db.transaction().unwrap();
        let objects = json!([
        {"id":"A","kind":"project","name":"A","priority":"high"},
        {"id":"B","kind":"project","name":"B独有"},
        {"id":"G1","kind":"group","projects":["A","B"]},
        {"id":"G2","kind":"group","projects":["A"]},
        {"id":"P","priority":"high"},
        {"id":"T2","parent":"P","name":"设备选型","priority":"medium","start":"2026-12-04","end":"2026-12-06","progress":0},
        {"id":"DONE","parent":"P","end":"2026-12-09","actualEnd":"2026-12-08","progress":100},
        {"id":"D2","parent":"P"},
        {"id":"D3","parent":"D2"},
        {"id":"D4","parent":"D3","progress":50},
        {"id":"MB","kind":"milestone","parent":"P","bind":"T2","edge":"end","end":"2026-12-06","minutes":0},
        {"id":"MF","kind":"milestone","parent":"P","end":"2026-12-10","minutes":0},
        {"id":"M3","kind":"milestone","minutes":0},
        {"id":"R","manual":{"2026-12-21":60}},
        {"id":"K","parent":"R","start":"2026-12-22","end":"2026-12-23","files":["SHARED"]},
        {"id":"E","start":"2026-12-21","end":"2026-12-23","minutes":240,"progress":0,"tags":["一","二"],"files":["SHARED"]},
        {"id":"Y","reserved":{"2026-12-20":120},"minutes":240},
        {"id":"OFF","start":"2026-12-27","end":"2026-12-27"},
        {"id":"X","end":"2026-12-31"},
        {"id":"ONE","start":"2026-12-21","end":"2026-12-21"},
        {"id":"N","start":"2026-12-22","end":"2026-12-23"},
        {"id":"LONG","name":format!("{}尾部标识","长标题".repeat(40)),"archived":true},
        {"id":"TRASH","deleted":true},
        {"id":"B-task","project":"B","start":"2026-12-22","end":"2026-12-22","files":["B-file"]},
        {"id":"B-file","kind":"file","project":"B","path":h.file("B-file")},
        {"id":"SHARED","kind":"file","project":"A","path":h.file("SHARED")},
        {"id":"calendar","kind":"calendar","weeks":{"2026-12-21":[1,2,3,4,5,6],"2026-12-28":[1,2,3,4,5]},"capacity":{"2026-12-21":300}}
        ]);
        for mut row in objects.as_array().unwrap().iter().cloned() {
            if row["kind"].is_null() {
                row["kind"] = json!("task");
            }
            if matches!(row["kind"].as_str(), Some("task" | "milestone"))
                && row["project"].is_null()
            {
                row["project"] = json!("A");
            }
            if row["name"].is_null() {
                row["name"] = row["id"].clone();
            }
            tx.execute(
                "INSERT INTO objects(id,data) VALUES (?,?)",
                rusqlite::params![row["id"].as_str(), row.to_string()],
            )
            .unwrap();
        }
        for (baseline, id, data) in [
            ("B0", "T2", json!({"start":"2026-12-03","end":"2026-12-05"})),
            ("B1", "T2", json!({"start":"2026-12-04","end":"2026-12-06"})),
            ("B0", "DONE", json!({"end":"2026-12-05"})),
        ] {
            tx.execute(
                "INSERT INTO snapshots(baseline,object_id,data) VALUES (?,?,?)",
                rusqlite::params![baseline, id, data.to_string()],
            )
            .unwrap();
        }
        tx.execute(
            "INSERT INTO calendar(slot,data) VALUES ('2026-12-21',?)",
            [json!({"available":300}).to_string()],
        )
        .unwrap();
        tx.commit().unwrap();
        h
    }
}
