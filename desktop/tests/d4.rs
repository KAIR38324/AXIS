mod support;
use axis_desktop::Host;
use rusqlite::Connection;
use serde_json::{Value, json};
use std::{fs, path::Path};
use support::Rig;

fn backup(r: &mut Rig) -> Value {
    let b = r.call("backup", json!({"kind":"manual"}));
    assert_eq!(b["created"], 1, "{b}");
    b["path"].clone()
}
fn preview(r: &mut Rig, path: &Value) -> Value {
    let p = r.call("restore.preview", json!({"path":path}));
    assert!(p["token"].is_string(), "{p}");
    p
}
fn confirm(r: &mut Rig, path: &Value, preview: &Value) -> Value {
    r.call(
        "restore.confirm",
        json!({"path":path,"token":preview["token"]}),
    )
}
#[test]
fn d4() {
    let mut r = Rig::demo();
    let before = r.call("status", json!({}))["workspace"].clone();
    assert_eq!(
        r.call("restore.preview", json!({"fixture":"broken"}))["code"],
        "INVALID_BACKUP"
    );
    assert!(before.is_string());
    let path = backup(&mut r);
    let dir = Path::new(path.as_str().unwrap());
    fs::write(dir.join("attachments/SHARED"), b"broken").unwrap();
    assert_eq!(
        r.call("restore.preview", json!({"path":path}))["code"],
        "INVALID_BACKUP"
    );
    assert_eq!(r.call("status", json!({}))["workspace"], before);
    assert_eq!(r.call("get", json!({"id":"T2"}))["name"], "设备选型");
}

#[test]
fn switches_and_reopens_with_old_and_new_attachments_and_reusable_rollback() {
    let mut r = Rig::demo();
    let src = r.path().join("external.txt");
    fs::write(&src, b"managed bytes").unwrap();
    let add = r.call(
        "attachment.add",
        json!({"id":"E","mode":"managed","path":src}),
    );
    let link = r.call("attachment.add", json!({"id":"E","mode":"link","path":src}));
    fs::remove_file(&src).unwrap();
    let path = backup(&mut r);
    let created = r.call("project.create", json!({"name":"恢复前"}));
    let old = r.call("status", json!({}));
    let p = preview(&mut r, &path);
    assert_eq!(p["missing"].as_array().unwrap().len(), 1);
    assert_eq!(p["missing"][0]["id"], link["ref"]);
    assert_eq!(p["managed"], 3);
    assert_eq!(p["current"]["revision"], created["revision"]);
    assert_eq!(p["manifest"]["revision"], link["revision"]);
    assert!(p["requiredBytes"].as_u64().unwrap() > 0);
    let result = confirm(&mut r, &path, &p);
    assert_eq!(result["restored"], true, "{result}");
    let state = r.call("status", json!({}));
    assert_ne!(state["session"], old["session"]);
    assert_ne!(state["workspace"], old["workspace"]);
    assert_eq!(
        r.host().dispatch(
            json!({"op":"project.create","session":old["session"],"args":{"name":"旧页面"}})
        )["code"],
        "STALE_SESSION"
    );
    assert_eq!(
        r.call("get", json!({"id":created["id"]}))["code"],
        "NOT_FOUND"
    );
    assert_eq!(r.call("attachment.list", json!({"id":"E"}))["missing"], 1);
    assert_eq!(r.call("attachment.list", json!({"id":"E"}))["available"], 2);
    let root = Path::new(state["data"].as_str().unwrap());
    assert_eq!(
        fs::read(root.join("attachments").join(add["ref"].as_str().unwrap())).unwrap(),
        b"managed bytes"
    );
    assert!(Host::open(root).is_err());
    assert!(!src.exists());
    r.restart();
    assert_eq!(r.call("status", json!({}))["workspace"], state["workspace"]);
    assert_eq!(r.call("attachment.list", json!({"id":"E"}))["missing"], 1);
    fs::write(&src, b"original").unwrap();
    assert_eq!(r.call("attachment.list", json!({"id":"E"}))["missing"], 0);
    let again = backup(&mut r);
    assert!(axis_desktop::backup::verify(Path::new(again.as_str().unwrap())).is_ok());
    let rollback = &result["rollback"];
    let p = preview(&mut r, rollback);
    assert_eq!(confirm(&mut r, rollback, &p)["restored"], true);
    assert_eq!(r.call("get", json!({"id":created["id"]}))["name"], "恢复前");
    assert_eq!(fs::read(src).unwrap(), b"original");
}

#[test]
fn imported_history_is_readable_but_no_old_undo_or_receipt_or_grant_can_cross() {
    let mut r = Rig::demo();
    let args = json!({"name":"独立项目","key":"same"});
    let first = r.call("project.create", args.clone());
    let db = Connection::open(r.path().join("axis.sqlite")).unwrap();
    db.execute_batch(
        "CREATE TABLE credentials(secret TEXT); INSERT INTO credentials VALUES('old');",
    )
    .unwrap();
    drop(db);
    let path = backup(&mut r);
    let p = preview(&mut r, &path);
    assert_eq!(confirm(&mut r, &path, &p)["restored"], true);
    r.restart();
    let status = r.call("status", json!({}));
    let db =
        Connection::open(Path::new(status["data"].as_str().unwrap()).join("axis.sqlite")).unwrap();
    assert!(db.prepare("SELECT * FROM credentials").is_err());
    assert_eq!(
        r.call("history", json!({}))["events"][0]["opId"],
        first["opId"]
    );
    assert_eq!(
        r.call("undo", json!({"opId":first["opId"]}))["code"],
        "IRREVERSIBLE"
    );
    let new = r.call("project.create", args);
    assert_eq!(new["revision"], 3, "{new}");
    assert!(r.call("undo", json!({"opId":new["opId"]}))["code"].is_null());
}

#[test]
fn requires_current_one_time_local_approval_and_rechecks_package() {
    let mut r = Rig::demo();
    let path = backup(&mut r);
    assert_eq!(
        r.call("restore.confirm", json!({"path":path,"confirmed":true}))["code"],
        "CONFIRM_REQUIRED"
    );
    let p = preview(&mut r, &path);
    assert_eq!(
        r.call("restore.cancel", json!({"token":p["token"]}))["cancelled"],
        true
    );
    assert_eq!(confirm(&mut r, &path, &p)["code"], "CONFIRM_REQUIRED");
    let p = preview(&mut r, &path);
    r.advance_days(1);
    assert_eq!(confirm(&mut r, &path, &p)["code"], "CONFIRM_REQUIRED");
    let p = preview(&mut r, &path);
    let committed = r.call("project.create", json!({"name":"新变更"}));
    assert_eq!(confirm(&mut r, &path, &p)["code"], "CONFIRM_REQUIRED");
    let p = preview(&mut r, &path);
    fs::write(
        Path::new(path.as_str().unwrap()).join("axis.sqlite"),
        b"broken",
    )
    .unwrap();
    assert_eq!(confirm(&mut r, &path, &p)["code"], "INVALID_BACKUP");
    assert_eq!(
        r.call("get", json!({"id":committed["id"]}))["name"],
        "新变更"
    );
}

#[test]
fn pending_inputs_timer_and_shutdown_fence_the_switch() {
    let mut r = Rig::demo();
    let path = backup(&mut r);
    let p = preview(&mut r, &path);
    r.call("ui.draft", json!({"dirty":true}));
    assert_eq!(confirm(&mut r, &path, &p)["code"], "UNSAVED");
    r.call("ui.draft", json!({"dirty":false}));
    let draft = json!({"id":"E","blocks":[{"type":"heading","text":"待保存"}]});
    r.call("document.stage", draft.clone());
    r.fail("flush");
    assert_eq!(
        r.call("restore.preview", json!({"path":path}))["code"],
        "UNSAVED"
    );
    assert_eq!(r.call("status", json!({}))["pending"], true);
    let p = preview(&mut r, &path);
    assert_eq!(
        r.call("document.get", json!({"id":"E"}))["blocks"],
        draft["blocks"]
    );
    r.call("timer.start", json!({"id":"E"}));
    assert_eq!(confirm(&mut r, &path, &p)["code"], "TIMER_ACTIVE");
    assert_eq!(r.call("status", json!({}))["timer"], "running");
    r.restart();
    assert_eq!(
        r.call("restore.preview", json!({"path":path}))["code"],
        "TIMER_ACTIVE"
    );
    assert_eq!(r.call("quit", json!({}))["alive"], false);
    assert_eq!(
        r.call("restore.preview", json!({"path":path}))["code"],
        "CLOSED"
    );
}

#[test]
fn pointer_publication_failure_leaves_previous_store_live() {
    let mut r = Rig::demo();
    let path = backup(&mut r);
    let keep = r.call("project.create", json!({"name":"不能丢失"}));
    let p = preview(&mut r, &path);
    let pointer = r.path().join("axis-current");
    fs::create_dir(&pointer).unwrap();
    assert_eq!(confirm(&mut r, &path, &p)["code"], "RESTORE_FAILED");
    assert_eq!(r.call("get", json!({"id":keep["id"]}))["name"], "不能丢失");
    fs::remove_dir(pointer).unwrap();
    r.restart();
    assert_eq!(r.call("get", json!({"id":keep["id"]}))["name"], "不能丢失");
}

#[test]
fn portable_restore_into_empty_root_and_missing_target_fails_closed() {
    let mut r = Rig::demo();
    let path = backup(&mut r);
    let empty = tempfile::tempdir().unwrap();
    let mut host = Host::open(empty.path()).unwrap();
    let p = host.dispatch(json!({"op":"restore.preview","args":{"path":path}}));
    let response =
        host.dispatch(json!({"op":"restore.confirm","args":{"path":path,"token":p["token"]}}));
    assert_eq!(response["restored"], true, "{response}");
    assert_eq!(
        host.dispatch(json!({"op":"get","args":{"id":"T2"}}))["name"],
        "设备选型"
    );
    let state = host.dispatch(json!({"op":"status","args":{}}));
    drop(host);
    let data = Path::new(state["data"].as_str().unwrap());
    fs::rename(data, empty.path().join("offline")).unwrap();
    assert!(Host::open(empty.path()).is_err());
    assert!(!data.exists());
}
#[test]
fn rejects_unsafe_members_and_rehashed_schema_or_process_data() {
    let mut r = Rig::demo();
    let path = backup(&mut r);
    let dir = Path::new(path.as_str().unwrap());
    let manifest = dir.join("manifest.json");
    let mut m: Value = serde_json::from_slice(&fs::read(&manifest).unwrap()).unwrap();
    m["sha256"]["../axis.sqlite"] = json!("invalid");
    fs::write(&manifest, m.to_string()).unwrap();
    assert_eq!(
        r.call("restore.preview", json!({"path":path}))["code"],
        "INVALID_BACKUP"
    );
    for sql in [
        "CREATE TRIGGER evil AFTER INSERT ON objects BEGIN DELETE FROM objects; END",
        "DROP TABLE receipts",
        "CREATE TABLE pending_cleanup(id TEXT PRIMARY KEY,identity TEXT) STRICT; INSERT INTO pending_cleanup VALUES('SHARED','test')",
        "INSERT INTO active_timer VALUES(1,'{}')",
        "DELETE FROM objects WHERE id='SHARED'",
    ] {
        let path = backup(&mut r);
        let dir = Path::new(path.as_str().unwrap());
        let file = dir.join("axis.sqlite");
        Connection::open(&file).unwrap().execute_batch(sql).unwrap();
        use sha2::{Digest, Sha256};
        let manifest = dir.join("manifest.json");
        let mut m: Value = serde_json::from_slice(&fs::read(&manifest).unwrap()).unwrap();
        m["sha256"]["axis.sqlite"] = json!(
            Sha256::digest(fs::read(file).unwrap())
                .iter()
                .map(|b| format!("{b:02x}"))
                .collect::<String>()
        );
        if sql.starts_with("DELETE") {
            fs::remove_file(dir.join("attachments/SHARED")).unwrap();
            m["counts"]["file"] = json!(1);
            m["sha256"]
                .as_object_mut()
                .unwrap()
                .remove("attachments/SHARED");
        }
        fs::write(manifest, m.to_string()).unwrap();
        assert_eq!(
            r.call("restore.preview", json!({"path":path}))["code"],
            "INVALID_BACKUP",
            "{sql}"
        );
    }
    assert_eq!(r.call("attachment.list", json!({"id":"E"}))["available"], 1);
}

#[test]
fn rejects_external_approval_and_shared_package_members() {
    let mut r = Rig::demo();
    let path = backup(&mut r);
    let p = preview(&mut r, &path);
    let external = r.host().dispatch(
        json!({"origin":"mcp","op":"restore.confirm","args":{"path":path,"token":p["token"]}}),
    );
    assert_eq!(external["code"], "FORBIDDEN");
    let copy = Path::new(path.as_str().unwrap()).join("attachments/SHARED");
    let outside = r.path().join("outside");
    fs::hard_link(&copy, &outside).unwrap();
    assert_eq!(
        r.call("restore.preview", json!({"path":path}))["code"],
        "INVALID_BACKUP"
    );
    assert_eq!(fs::read(outside).unwrap(), b"synthetic attachment");
}

#[test]
fn does_not_revert_to_retired_database_when_pointer_is_lost() {
    let mut r = Rig::demo();
    let path = backup(&mut r);
    let p = preview(&mut r, &path);
    assert_eq!(confirm(&mut r, &path, &p)["restored"], true);
    let root = r.path().to_owned();
    let temp = tempfile::tempdir().unwrap();
    let replacement = Host::open(temp.path()).unwrap();
    *r.host() = replacement;
    fs::rename(root.join("axis-current"), root.join("pointer-offline")).unwrap();
    assert!(Host::open(&root).is_err());
}
