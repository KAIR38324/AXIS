mod support;
use serde_json::json;
use support::Rig;

#[test]
fn d3() {
    let mut r = Rig::demo();
    r.call("backup", json!({"kind":"manual"}));
    r.advance_days(33);
    let b = r.call("backup", json!({"kind":"daily"}));
    assert_eq!(b["created"], 1);
    r.restart();
    assert_eq!(r.call("backup", json!({"kind":"daily"}))["created"], 0);
    assert_eq!(r.call("backup.list", json!({}))["manual"], 1);
}
#[test]
fn failed_verify() {
    let mut r = Rig::demo();
    let first = r.call("backup", json!({"kind":"daily"}));
    assert_eq!(first["created"], 1);
    r.advance_days(33);
    r.fail("backup.verify");
    assert!(r.call("backup", json!({"kind":"daily"}))["code"].is_string());
    assert_eq!(r.call("backup.list", json!({}))["daily"], 1);
    let path = std::path::Path::new(first["path"].as_str().unwrap());
    assert!(path.exists());
    assert_eq!(r.call("backup", json!({"kind":"daily"}))["created"], 1);
    assert_eq!(r.call("backup.list", json!({}))["daily"], 1);
    assert!(!path.exists());
}
#[test]
fn exports_only_portable_content() {
    let mut r = Rig::demo();
    let export = tempfile::tempdir().unwrap();
    for mode in ["managed", "link"] {
        let p = r.path().join(mode);
        std::fs::write(&p, mode).unwrap();
        let add = r.call("attachment.add", json!({"id":"E","mode":mode,"path":p}));
        assert!(add["ref"].is_string(), "{add}");
    }
    let db = rusqlite::Connection::open(r.path().join("axis.sqlite")).unwrap();
    db.execute_batch(
        "CREATE TABLE credentials(secret TEXT); INSERT INTO credentials VALUES('secret');",
    )
    .unwrap();
    assert_eq!(
        r.call("timer.start", json!({"id":"E"}))["code"],
        serde_json::Value::Null
    );
    let b = r.call("backup", json!({"kind":"manual","directory":export.path()}));
    assert_eq!(b["created"], 1, "{b}");
    let path = std::path::Path::new(b["path"].as_str().unwrap());
    assert_eq!(
        path.parent().unwrap().canonicalize().unwrap(),
        export.path().canonicalize().unwrap()
    );
    let db = rusqlite::Connection::open(path.join("axis.sqlite")).unwrap();
    assert!(db.prepare("SELECT * FROM credentials").is_err());
    assert_eq!(
        db.query_row("SELECT count(*) FROM active_timer", [], |r| r
            .get::<_, i64>(0))
            .unwrap(),
        0
    );
    assert_eq!(
        db.query_row("SELECT count(*) FROM link_locations", [], |r| r
            .get::<_, i64>(0))
            .unwrap(),
        1
    );
    let files = std::fs::read_dir(path.join("attachments"))
        .unwrap()
        .collect::<Result<Vec<_>, _>>()
        .unwrap();
    assert_eq!(files.len(), 3); // demo includes B-file and SHARED
    assert!(
        files
            .iter()
            .any(|f| std::fs::read(f.path()).unwrap() == b"managed")
    );
    assert!(axis_desktop::backup::verify(path).is_ok());
    std::fs::write(files[0].path(), b"broken").unwrap();
    assert_eq!(
        axis_desktop::backup::verify(path).unwrap_err().code,
        "INVALID_BACKUP"
    );
    assert_eq!(b["manifest"]["external"].as_array().unwrap().len(), 1);
    assert_eq!(r.call("status", json!({}))["timer"], "running");
}
#[test]
fn retention_persists() {
    let mut r = Rig::demo();
    assert_eq!(r.call("backup.settings", json!({"days":2}))["days"], 2);
    r.restart();
    for n in [1, 2, 2] {
        assert_eq!(r.call("backup", json!({"kind":"daily"}))["created"], 1);
        assert_eq!(r.call("backup.list", json!({}))["daily"], n);
        r.advance_days(1);
    }
}

#[test]
fn idle_after_tray_hide_and_resume() {
    let mut r = Rig::demo();
    r.call("hide", json!({}));
    assert_eq!(r.call("backup.idle", json!({}))["created"], 1);
    r.advance_days(33);
    assert_eq!(r.call("backup.idle", json!({}))["created"], 1);
    assert_eq!(r.call("backup.idle", json!({}))["created"], 0);
    r.call("quit", json!({}));
    r.advance_days(1);
    assert_eq!(r.call("backup.idle", json!({}))["code"], "CLOSED");
}
#[test]
fn cleanup_preserves_unrecognized_content() {
    let mut r = Rig::demo();
    let b = r.call("backup", json!({"kind":"daily"}));
    let p = std::path::Path::new(b["path"].as_str().unwrap()).join("personal");
    std::fs::write(&p, b"keep").unwrap();
    r.advance_days(33);
    let next = r.call("backup", json!({"kind":"daily"}));
    assert_eq!(next["created"], 1);
    assert!(p.exists());
}

#[cfg(windows)]
#[test]
fn locked_manifest_never_leaves_a_partial_published_package() {
    let mut r = Rig::demo();
    r.call("backup", json!({"kind":"manual"}));
    let b = r.call("backup", json!({"kind":"daily"}));
    let old = std::path::Path::new(b["path"].as_str().unwrap());
    let manifest = old.join("manifest.json");
    use std::os::windows::fs::OpenOptionsExt;
    let lock = std::fs::File::options()
        .read(true)
        .share_mode(windows_sys::Win32::Storage::FileSystem::FILE_SHARE_READ)
        .open(manifest)
        .unwrap();
    r.advance_days(33);
    let next = r.call("backup", json!({"kind":"daily"}));
    let failed = std::path::Path::new(next["cleanupFailed"][0].as_str().unwrap());
    drop(lock);
    let listed = r.call("backup.list", json!({}));
    assert_eq!(listed["manual"], 1);
    assert_eq!(listed["items"][0]["path"], next["path"]);
    if failed == old {
        // Windows can block the directory rename while a child is open.
        assert!(old.join("axis.sqlite").is_file());
        assert!(old.join("attachments/SHARED").is_file());
        assert_eq!(listed["daily"], 2);
        r.advance_days(1);
        let retry = r.call("backup", json!({"kind":"daily"}));
        assert_eq!(retry["cleanupFailed"], json!([]));
    } else {
        assert_eq!(listed["daily"], 1);
    }
    assert!(!old.exists());
}

#[test]
fn interrupted_prune_is_neither_listed_nor_swept() {
    let mut r = Rig::demo();
    let b = r.call("backup", json!({"kind":"daily"}));
    let old = std::path::Path::new(b["path"].as_str().unwrap());
    let retired = old.with_file_name(format!(".pruning-{}", uuid::Uuid::new_v4()));
    std::fs::rename(old, &retired).unwrap();
    std::fs::remove_file(retired.join("axis.sqlite")).unwrap();
    std::fs::write(retired.join("personal"), b"keep").unwrap();
    r.advance_days(33);
    assert_eq!(r.call("backup", json!({"kind":"daily"}))["created"], 1);
    assert_eq!(r.call("backup.list", json!({}))["daily"], 1);
    assert_eq!(std::fs::read(retired.join("personal")).unwrap(), b"keep");
}
