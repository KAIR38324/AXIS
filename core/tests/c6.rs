mod support;
use serde_json::{Value, json};
use support::Lab;

#[test]
fn c6() {
    let mut h = Lab::demo();
    h.call("trash", json!({"id":"P"}));
    assert_eq!(
        h.call("purge", json!({"id":"P"}))["code"],
        "CONFIRM_REQUIRED"
    );
    h.call("restore", json!({"id":"P"}));
    assert_eq!(h.call("get", json!({"id":"D4"}))["depth"], 4);
}

fn purge(h: &mut Lab, id: &str) -> Value {
    let preview = h.call("purge", json!({"id":id}));
    assert!(preview["token"].is_string(), "{preview}");
    h.call("purge", json!({"id":id,"confirm":preview["token"]}))
}
#[test]
fn active_and_detached() {
    let mut h = Lab::demo();
    h.call("archive", json!({"id":"A"}));
    assert_eq!(h.call("tree.list", json!({}))["projects"], json!(["B"]));
    h.call("unarchive", json!({"id":"A"}));
    h.call("trash", json!({"id":"D3"}));
    h.call("trash", json!({"id":"P"}));
    assert_eq!(h.call("get", json!({"id":"D4"}))["deleted"], true);
    assert!(h.call("tree.move", json!({"id":"D4","parent":"A"}))["code"].is_string());
    assert!(purge(&mut h, "P")["revision"].is_number());
    assert_eq!(
        h.call("restore", json!({"id":"D3"}))["code"],
        "PARENT_REQUIRED"
    );
    h.call("restore", json!({"id":"D3","parent":"A"}));
    assert_eq!(h.call("get", json!({"id":"D4"}))["depth"], 2);
}
#[test]
fn local_confirm_and_redaction() {
    let mut h = Lab::demo();
    h.call("rename", json!({"id":"T2","name":"secret","key":"old"}));
    h.call("trash", json!({"id":"P"}));
    let token = h.call("purge", json!({"id":"P"}))["token"].clone();
    h.context.origin = "mcp".into();
    assert_eq!(
        h.call("purge", json!({"id":"P","confirm":token}))["code"],
        "FORBIDDEN"
    );
    h.context.origin = "ui".into();
    assert!(h.call("purge", json!({"id":"D2","confirm":token}))["code"].is_string());
    let result = h.call("purge", json!({"id":"P","confirm":token}));
    h.reopen();
    assert_eq!(h.call("get", json!({"id":"D4"}))["code"], "NOT_FOUND");
    assert!(!h.call("history", json!({})).to_string().contains("secret"));
    assert_eq!(
        h.call("rename", json!({"id":"T2","name":"secret","key":"old"}))["code"],
        "KEY_REUSE"
    );
    assert_eq!(
        h.call("undo", json!({"opId":result["opId"]}))["code"],
        "IRREVERSIBLE"
    );
}
#[test]
fn managed() {
    let mut h = Lab::demo();
    let path = h.file("SHARED");
    h.call("trash", json!({"id":"R"}));
    purge(&mut h, "R");
    assert!(path.exists());
    h.call("trash", json!({"id":"E"}));
    let token = h.call("purge", json!({"id":"E"}))["token"].clone();
    h.fail_next("receipt");
    assert_eq!(
        h.call("purge", json!({"id":"E","confirm":token}))["code"],
        "WRITE_FAILED"
    );
    assert!(path.exists());
    purge(&mut h, "E");
    assert!(!path.exists());
}
#[test]
fn cancel_expire_and_revoke() {
    let mut h = Lab::demo();
    h.call("trash", json!({"id":"P"}));
    let t = h.call("purge", json!({"id":"P"}))["token"].clone();
    assert_eq!(
        h.call("purge", json!({"id":"P","cancel":t}))["cancelled"],
        true
    );
    assert_eq!(
        h.call("purge", json!({"id":"P","confirm":t}))["code"],
        "CONFLICT"
    );
    let t = h.call("purge", json!({"id":"P"}))["token"].clone();
    h.context.now = "2026-12-21T08:05:00+08:00".into();
    assert_eq!(
        h.call("purge", json!({"id":"P","confirm":t}))["code"],
        "CONFLICT"
    );
    let t = h.call("purge", json!({"id":"P"}))["token"].clone();
    h.context.scopes = vec!["write".into()];
    assert_eq!(
        h.call("purge", json!({"id":"P","confirm":t}))["code"],
        "FORBIDDEN"
    );
}
#[test]
fn project_and_group_scope() {
    let mut h = Lab::demo();
    h.call("trash", json!({"id":"B"}));
    h.context.projects = vec!["B".into()];
    assert_eq!(h.call("purge", json!({"id":"B"}))["code"], "FORBIDDEN");
    h.context.projects = vec!["*".into()];
    assert!(purge(&mut h, "B")["revision"].is_number());
    assert_eq!(h.call("get", json!({"id":"G1"}))["projects"], json!(["A"]));
    assert_eq!(h.call("get", json!({"id":"B-task"}))["code"], "NOT_FOUND");
    assert_eq!(h.call("get", json!({"id":"P"}))["id"], "P");
}
#[test]
fn external_and_baseline() {
    let mut h = Lab::demo();
    let path = h.file("B-file");
    let root = path.parent().unwrap().parent().unwrap();
    let original = root.parent().unwrap().join("B-file");
    std::fs::write(&original, b"original").unwrap();
    let db = rusqlite::Connection::open(root.join("axis.sqlite")).unwrap();
    db.execute(
        "UPDATE objects SET data=json_set(data,'$.path',?) WHERE id='B-file'",
        [original.to_str().unwrap()],
    )
    .unwrap();
    h.call("trash", json!({"id":"B-task"}));
    assert!(purge(&mut h, "B-task")["revision"].is_number());
    assert_eq!(std::fs::read(original).unwrap(), b"original");
    assert!(path.exists());
    h.call("rename", json!({"id":"T2","name":"SECRET"}));
    h.call("trash", json!({"id":"T2"}));
    assert!(purge(&mut h, "T2")["revision"].is_number());
    assert_eq!(
        db.query_row(
            "SELECT data->>'end' FROM snapshots WHERE baseline='B0' AND object_id='T2'",
            [],
            |r| r.get::<_, String>(0)
        )
        .unwrap(),
        "2026-12-05"
    );
    assert_eq!(db.query_row("SELECT count(*) FROM receipts WHERE request LIKE '%SECRET%' OR response LIKE '%SECRET%'",[],|r|r.get::<_,i64>(0)).unwrap(),0);
}
#[test]
fn existing_bin_entries() {
    let mut h = Lab::demo();
    assert!(h.call("trash", json!({"id":"A"}))["revision"].is_number());
    assert!(h.call("restore", json!({"id":"A"}))["revision"].is_number());
    assert_eq!(h.call("get", json!({"id":"TRASH"}))["deleted"], true);
    assert_eq!(h.call("get", json!({"id":"D4"}))["deleted"], false);
    h.call("trash", json!({"id":"A"}));
    assert!(purge(&mut h, "A")["revision"].is_number());
    assert_eq!(h.call("get", json!({"id":"TRASH"}))["code"], "NOT_FOUND");
    assert_eq!(h.call("get", json!({"id":"B-task"}))["id"], "B-task");
}
#[cfg(windows)]
#[test]
fn locked_file_retries() {
    use std::os::windows::fs::OpenOptionsExt;
    let mut h = Lab::demo();
    let file = h.file("B-file");
    let lock = std::fs::OpenOptions::new()
        .read(true)
        .share_mode(1)
        .open(&file)
        .unwrap();
    h.call("trash", json!({"id":"B-task"}));
    assert_eq!(purge(&mut h, "B-task")["cleanupPending"], true);
    drop(lock);
    h.reopen();
    assert!(!file.exists());
}

#[test]
fn unverifiable_file_blocks_purge() {
    let mut h = Lab::demo();
    let file = h.file("B-file");
    let moved = file.with_extension("original");
    std::fs::rename(&file, &moved).unwrap();
    std::fs::create_dir(&file).unwrap();
    h.call("trash", json!({"id":"B-task"}));
    assert_eq!(
        h.call("purge", json!({"id":"B-task"}))["code"],
        "ASSET_UNVERIFIED"
    );
    assert_eq!(h.call("get", json!({"id":"B-file"}))["id"], "B-file");
    std::fs::remove_dir(&file).unwrap();
    assert!(purge(&mut h, "B-task")["revision"].is_number());
    assert!(moved.exists());
}

#[test]
fn replacement_invalidates_preview() {
    let mut h = Lab::demo();
    let file = h.file("B-file");
    h.call("trash", json!({"id":"B-task"}));
    let token = h.call("purge", json!({"id":"B-task"}))["token"].clone();
    std::fs::rename(&file, file.with_extension("original")).unwrap();
    h.file("B-file");
    assert_eq!(
        h.call("purge", json!({"id":"B-task","confirm":token}))["code"],
        "CONFLICT"
    );
    assert!(file.exists());
}

#[cfg(windows)]
#[test]
fn replacement_survives_retry() {
    use std::os::windows::fs::OpenOptionsExt;
    let mut h = Lab::demo();
    let file = h.file("B-file");
    let lock = std::fs::OpenOptions::new()
        .read(true)
        .share_mode(1)
        .open(&file)
        .unwrap();
    h.call("trash", json!({"id":"B-task"}));
    assert_eq!(purge(&mut h, "B-task")["cleanupPending"], true);
    drop(lock);
    std::fs::rename(&file, file.with_extension("original")).unwrap();
    h.file("B-file");
    h.reopen();
    assert_eq!(h.call("history", json!({}))["cleanupPending"], true);
    assert!(file.exists());
}

#[cfg(windows)]
#[test]
fn exclusive_lock_blocks_purge() {
    use std::os::windows::fs::OpenOptionsExt;
    let mut h = Lab::demo();
    let file = h.file("B-file");
    let lock = std::fs::OpenOptions::new()
        .read(true)
        .share_mode(0)
        .open(&file)
        .unwrap();
    h.call("trash", json!({"id":"B-task"}));
    assert_eq!(
        h.call("purge", json!({"id":"B-task"}))["code"],
        "ASSET_UNVERIFIED"
    );
    drop(lock);
    assert!(purge(&mut h, "B-task")["revision"].is_number());
    assert!(!file.exists());
}

#[test]
fn review_legacy_cleanup() {
    let mut h = Lab::demo();
    let file = h.file("legacy");
    let db =
        rusqlite::Connection::open(file.parent().unwrap().parent().unwrap().join("axis.sqlite"))
            .unwrap();
    db.execute_batch("CREATE TABLE pending_cleanup(id TEXT PRIMARY KEY) STRICT; INSERT INTO pending_cleanup VALUES('legacy')").unwrap();
    h.reopen();
    assert_eq!(std::fs::read(file).unwrap(), b"synthetic attachment");
    assert!(
        db.query_row(
            "SELECT identity IS NULL FROM pending_cleanup WHERE id='legacy'",
            [],
            |r| r.get::<_, bool>(0)
        )
        .unwrap()
    );
}
