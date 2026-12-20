mod support;
use axis_desktop::Host;
use serde_json::json;
use std::fs;
use support::Rig;

#[test]
fn d5() {
    let mut r = Rig::demo();
    let old = r.call("settings", json!({}))["root"].clone();
    r.fail("copy");
    assert_eq!(
        r.call("storage.move", json!({"to":"second"}))["code"],
        "MOVE_FAILED"
    );
    assert_eq!(r.call("settings", json!({}))["root"], old);
    assert!(old.is_string());
    r.restart();
    assert_eq!(r.call("get", json!({"id":"T2"}))["name"], "设备选型");
}

#[test]
fn restored_generation_moves_with_backups_and_restarts_without_original() {
    let mut r = Rig::demo();
    let old = r.path().to_owned();
    let target = old.with_file_name("第二个工作区");
    fs::create_dir(&target).unwrap();
    let source = old.join("input");
    fs::write(&source, b"managed").unwrap();
    let file = r.call(
        "attachment.add",
        json!({"id":"E","mode":"managed","path":source}),
    );
    r.call("backup.settings", json!({"days":47}));
    let b = r.call("backup", json!({"kind":"manual"}));
    let p = r.call("restore.preview", json!({"path":b["path"]}));
    let restored = r.call(
        "restore.confirm",
        json!({"path":b["path"],"token":p["token"]}),
    );
    assert_eq!(restored["restored"], true);
    let request = json!({"name":"恢复后","key":"created"});
    let created = r.call("project.create", request.clone());
    let moved = r.call("storage.move", json!({"to":target}));
    assert_eq!(moved["moved"], true, "{moved}");
    assert_eq!(moved["root"], json!(target));
    assert_eq!(moved["workspace"], restored["workspace"]);
    assert_ne!(moved["session"], restored["session"]);
    assert_eq!(
        r.host().dispatch(
            json!({"op":"project.create","args":{"name":"stale"},"session":restored["session"]})
        )["code"],
        "STALE_SESSION"
    );
    assert_eq!(r.call("host.launch", json!({}))["writers"], 1);
    assert!(matches!(Host::open(&target),Err(e) if e.code=="ALREADY_OPEN"));
    assert_eq!(
        fs::read(
            r.host()
                .data_dir()
                .join("attachments")
                .join(file["ref"].as_str().unwrap())
        )
        .unwrap(),
        b"managed"
    );
    assert!(old.join("axis.sqlite").is_file());
    fs::rename(&old, old.with_file_name("离线")).unwrap();
    r.restart();
    assert!(!old.exists());
    assert_eq!(r.call("settings", json!({}))["root"], json!(target));
    assert_eq!(r.call("backup.list", json!({}))["manual"], 2);
    assert_eq!(r.call("settings", json!({}))["days"], 47);
    assert_eq!(r.call("project.create", request), created);
    assert_eq!(r.call("get", json!({"id":created["id"]}))["name"], "恢复后");
    assert_eq!(r.call("backup", json!({"kind":"manual"}))["created"], 1);
}

#[test]
fn blocked_moves_leave_sources_inputs_and_unrelated_files_intact() {
    let mut r = Rig::demo();
    let target = r.path().with_file_name("target");
    fs::create_dir(&target).unwrap();
    let args = json!({"to":target});
    r.call("ui.draft", json!({"dirty":true}));
    assert_eq!(r.call("storage.move", args.clone())["code"], "UNSAVED");
    assert_eq!(r.call("status", json!({}))["draft"], true);
    r.call("ui.draft", json!({"dirty":false}));
    let existing = target.join("axis.sqlite");
    fs::write(&existing, b"other").unwrap();
    assert_eq!(r.call("storage.move", args.clone())["code"], "MOVE_FAILED");
    assert_eq!(fs::read(&existing).unwrap(), b"other");
    assert_eq!(
        r.host()
            .dispatch(json!({"op":"storage.move","args":args,"origin":"mcp"}))["code"],
        "FORBIDDEN"
    );
    r.call("document.stage", json!({"id":"E","blocks":[]}));
    r.fail("flush");
    assert_eq!(r.call("storage.move", args)["code"], "UNSAVED");
    assert_eq!(r.call("status", json!({}))["pending"], true);
}

#[test]
fn local_settings_and_offline_update() {
    let mut r = Rig::demo();
    let settings = r.call("settings", json!({}));
    assert_eq!(settings["login"], false);
    assert_eq!(settings["days"], 30);
    let result = r.call("update.check", json!({}));
    assert_eq!(result["status"], "unavailable");
    assert_eq!(result["installed"], false);
    assert_eq!(r.call("get", json!({"id":"T2"}))["name"], "设备选型");
}

#[test]
fn missing_target_requires_explicit_existing_workspace_and_never_falls_back() {
    let mut r = Rig::demo();
    let old = r.path().to_owned();
    let target = old.with_file_name("迁移");
    let actual = old.with_file_name("移动后");
    let empty = old.with_file_name("空目录");
    fs::create_dir(&target).unwrap();
    fs::create_dir(&empty).unwrap();
    assert_eq!(r.call("storage.move", json!({"to":target}))["moved"], true);
    let change = r.call("project.create", json!({"name":"迁移后"}));
    r.stop();
    fs::rename(&target, &actual).unwrap();
    assert!(matches!(Host::open_installation(&old,None),Err(e) if e.code=="LOCATE_WORKSPACE"));
    assert!(
        matches!(Host::open_installation(&old,Some(&empty)),Err(e) if e.code=="LOCATE_WORKSPACE")
    );
    assert!(!target.exists() && empty.read_dir().unwrap().next().is_none());
    assert!(Host::open_installation(&old, None).is_err());
    let db = rusqlite::Connection::open(actual.join("axis.sqlite")).unwrap();
    db.execute_batch("CREATE TABLE pending_cleanup(id TEXT PRIMARY KEY, identity TEXT) STRICT; INSERT INTO pending_cleanup VALUES ('other','unverified');").unwrap();
    assert!(
        matches!(Host::open_installation(&old,Some(&actual)),Err(e) if e.code=="LOCATE_WORKSPACE")
    );
    db.execute_batch("DELETE FROM pending_cleanup").unwrap();
    drop(db);
    drop(Host::open_installation(&old, Some(&actual)).unwrap());
    r.restart();
    assert_eq!(r.call("settings", json!({}))["root"], json!(actual));
    assert_eq!(r.call("get", json!({"id":change["id"]}))["name"], "迁移后");
    assert_eq!(r.call("backup", json!({"kind":"manual"}))["created"], 1);
    r.stop();
    fs::remove_file(actual.join("axis.sqlite")).unwrap();
    assert!(matches!(Host::open_installation(&old,None),Err(e) if e.code=="LOCATE_WORKSPACE"));
    assert!(!actual.join("axis.sqlite").exists());
}

#[cfg(windows)]
#[test]
fn failed_atomic_publication_keeps_original_even_after_restart() {
    let mut r = Rig::demo();
    use std::os::windows::fs::OpenOptionsExt;
    let old = r.path().to_owned();
    let target = old.with_file_name("target");
    fs::create_dir(&target).unwrap();
    let hold = fs::File::options()
        .read(true)
        .share_mode(1)
        .open(old.with_file_name("axis-location"))
        .unwrap();
    let session = r.call("status", json!({}))["session"].clone();
    assert_eq!(
        r.call("storage.move", json!({"to":target}))["code"],
        "MOVE_FAILED"
    );
    assert!(target.join("axis.sqlite").is_file());
    assert_eq!(r.call("status", json!({}))["session"], session);
    let change = r.call("project.create", json!({"name":"继续工作"}));
    drop(hold);
    r.restart();
    assert_eq!(r.call("settings", json!({}))["root"], json!(old));
    assert_eq!(
        r.call("get", json!({"id":change["id"]}))["name"],
        "继续工作"
    );
}

#[test]
fn relocation_refuses_unknown_schema_before_any_write() {
    let mut r = Rig::demo();
    let old = r.path().to_owned();
    let other = old.with_file_name("untrusted");
    drop(Host::open(&other).unwrap());
    let db = rusqlite::Connection::open(other.join("axis.sqlite")).unwrap();
    db.execute_batch("CREATE TRIGGER extra AFTER UPDATE ON objects BEGIN SELECT 1; END;")
        .unwrap();
    drop(db);
    r.stop();
    assert!(
        matches!(Host::open_installation(&old,Some(&other)),Err(e) if e.code=="LOCATE_WORKSPACE")
    );
    r.restart();
    assert_eq!(r.call("get", json!({"id":"T2"}))["name"], "设备选型");
}

#[test]
fn timer_blocks_and_only_the_final_move_remains_current() {
    let mut r = Rig::demo();
    let a = r.path().with_file_name("一");
    let b = r.path().with_file_name("二");
    fs::create_dir(&a).unwrap();
    fs::create_dir(&b).unwrap();
    r.call("timer.start", json!({"id":"E"}));
    assert_eq!(
        r.call("storage.move", json!({"to":a}))["code"],
        "TIMER_ACTIVE"
    );
    r.advance_days(1);
    r.call("timer.stop", json!({}));
    let first = r.call("storage.move", json!({"to":a}));
    assert_eq!(first["moved"], true, "{first}");
    let second = r.call("storage.move", json!({"to":b}));
    assert_eq!(second["moved"], true, "{second}");
    let latest = r.call("project.create", json!({"name":"最新"}));
    fs::rename(&a, a.with_file_name("旧")).unwrap();
    r.restart();
    assert_eq!(r.call("settings", json!({}))["root"], json!(b));
    assert_eq!(r.call("get", json!({"id":latest["id"]}))["name"], "最新");
}

#[cfg(windows)]
#[test]
fn interrupted_backup_copy_fences_partial_target_and_preserves_old_workspace() {
    let mut r = Rig::demo();
    use std::os::windows::fs::OpenOptionsExt;
    let old = r.path().to_owned();
    let target = old.with_file_name("中断");
    fs::create_dir(&target).unwrap();
    let b = r.call("backup", json!({"kind":"manual"}));
    let busy = std::path::Path::new(b["path"].as_str().unwrap()).join("manifest.json");
    let hold = fs::File::options()
        .read(true)
        .share_mode(0)
        .open(busy)
        .unwrap();
    let interrupted = r.call("storage.move", json!({"to":target}));
    assert_eq!(interrupted["code"], "MOVE_FAILED");
    assert!(target.join("axis-incomplete").is_file());
    assert!(!target.join("axis.sqlite").exists());
    drop(hold);
    r.stop();
    assert!(
        matches!(Host::open_installation(&old,Some(&target)),Err(e) if e.code=="LOCATE_WORKSPACE")
    );
    r.restart();
    assert_eq!(r.call("settings", json!({}))["root"], json!(old));
    assert_eq!(r.call("backup.list", json!({}))["manual"], 1);
    assert_eq!(r.call("get", json!({"id":"T2"}))["name"], "设备选型");
}
