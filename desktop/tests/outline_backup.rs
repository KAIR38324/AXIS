mod support;
use rusqlite::Connection;
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::{fs, path::Path, sync::mpsc};
use support::Rig;

#[test]
fn outline_changes_notify_and_survive_backup_restore() {
    let mut r = Rig::demo();
    let (tx, rx) = mpsc::channel();
    r.host().on_change(move |e| tx.send(e).unwrap());
    let rows = json!([{"id":"a","kind":"note","text":"私人笔记","depth":0}]);
    let saved = r.call(
        "outline.save",
        json!({"date":"2026-12-21","project":"","rows":rows}),
    );
    assert!(saved["opId"].is_string(), "{saved}");
    assert_eq!(rx.try_recv().unwrap()["revision"], saved["revision"]);
    let path = r.call("backup", json!({"kind":"manual"}))["path"].clone();
    r.call(
        "outline.save",
        json!({"date":"2026-12-21","project":"","rows":[]}),
    );
    let preview = r.call("restore.preview", json!({"path":path}));
    let restored = r.call(
        "restore.confirm",
        json!({"path":path,"token":preview["token"]}),
    );
    assert_eq!(restored["restored"], true, "{restored}");
    r.restart();
    assert_eq!(
        r.call("outline.get", json!({"date":"2026-12-21"}))["groups"][0]["rows"],
        rows
    );
}

#[test]
fn a_pre_outline_backup_can_still_be_restored() {
    let mut r = Rig::demo();
    let path = r.call("backup", json!({"kind":"manual"}))["path"].clone();
    let dir = Path::new(path.as_str().unwrap());
    let file = dir.join("axis.sqlite");
    Connection::open(&file)
        .unwrap()
        .execute_batch("DROP TABLE IF EXISTS outlines")
        .unwrap();
    let manifest = dir.join("manifest.json");
    let mut m: Value = serde_json::from_slice(&fs::read(&manifest).unwrap()).unwrap();
    m["sha256"]["axis.sqlite"] = json!(
        Sha256::digest(fs::read(file).unwrap())
            .iter()
            .map(|v| format!("{v:02x}"))
            .collect::<String>()
    );
    fs::write(manifest, m.to_string()).unwrap();
    let preview = r.call("restore.preview", json!({"path":path}));
    let restored = r.call(
        "restore.confirm",
        json!({"path":path,"token":preview["token"]}),
    );
    assert_eq!(restored["restored"], true, "{preview} {restored}");
    assert_eq!(
        r.call("outline.get", json!({"date":"2026-12-21"}))["groups"],
        json!([])
    );
}
