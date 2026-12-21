//! Restore publishes a single pointer only after the next Store has opened.
//! The workspace lease, backup directory and local settings never move.
use crate::{Host, backup, lifecycle, storage};
use axis_core::{Fault, Store, attachments};
use rusqlite::{Connection, OpenFlags};
use serde_json::{Value, json};
use std::{
    fs::{self, File},
    io::{self, Write},
    path::{Path, PathBuf},
};
use tempfile::TempDir;
use time::OffsetDateTime;
use uuid::Uuid;

const CURRENT: &str = "axis-current";
const PREFIX: &str = "data-";
const LAYOUT: &str = "axis-generations";

fn invalid() -> Fault {
    Fault::new("INVALID_BACKUP", "备份不完整、版本不兼容或成员路径无效")
}

fn confirmation() -> Fault {
    Fault::new("CONFIRM_REQUIRED", "请重新预览备份并确认覆盖范围")
}

fn failed() -> Fault {
    Fault::new("RESTORE_FAILED", "无法切换工作区，请检查目标磁盘和权限")
}

pub(crate) fn plain(path: &Path, dir: bool) -> Result<u64, Fault> {
    let m = fs::symlink_metadata(path).map_err(|_| invalid())?;
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        use windows_sys::Win32::Storage::FileSystem::FILE_ATTRIBUTE_REPARSE_POINT;
        if m.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT != 0 {
            return Err(invalid());
        }
    }
    if (dir && !m.is_dir()) || (!dir && !m.is_file()) {
        return Err(invalid());
    }
    Ok(m.len())
}

pub(crate) fn active(root: &Path) -> Result<(String, PathBuf), Fault> {
    // A data generation may only be opened under its parent workspace lease.
    let absolute = root.canonicalize().map_err(|_| storage())?;
    if absolute
        .file_name()
        .and_then(|n| n.to_str())
        .is_some_and(generation)
        && absolute
            .parent()
            .is_some_and(|p| p.join("axis.lock").exists())
    {
        return Err(storage());
    }
    let current = root.join(CURRENT);
    match current.symlink_metadata() {
        Err(e) if e.kind() == io::ErrorKind::NotFound => {
            // Missing pointer after conversion must not resurrect the original store.
            if root.join(LAYOUT).try_exists().map_err(|_| storage())? {
                return Err(storage());
            }
            return Ok(("local".into(), root.into()));
        }
        Err(_) => return Err(storage()),
        Ok(_) => (),
    }
    plain(&current, false).map_err(|_| storage())?;
    let id = fs::read_to_string(current).map_err(|_| storage())?;
    if id == "local" && plain(&root.join("axis.sqlite"), false).is_ok_and(|len| len > 0) {
        return Ok((id, root.into()));
    }
    if !generation(&id) {
        return Err(storage());
    }
    let dir = root.join(&id);
    plain(&dir, true).map_err(|_| storage())?;
    if plain(&dir.join("axis.sqlite"), false).map_err(|_| storage())? == 0 {
        return Err(storage());
    }
    plain(&dir.join("attachments"), true).map_err(|_| storage())?;
    Ok((id, dir))
}

fn generation(name: &str) -> bool {
    name.strip_prefix(PREFIX)
        .is_some_and(|s| Uuid::parse_str(s).is_ok_and(|id| id.to_string() == s))
}

#[cfg(windows)]
pub(crate) fn check_space(target: &Path, need: u64) -> Result<(), Fault> {
    use std::os::windows::ffi::OsStrExt;
    use windows_sys::Win32::Storage::FileSystem::GetDiskFreeSpaceExW;
    let path: Vec<u16> = target.as_os_str().encode_wide().chain([0]).collect();
    let mut free = 0;
    // SAFETY: NUL terminated path and one writable u64. Other outputs are optional.
    if unsafe {
        GetDiskFreeSpaceExW(
            path.as_ptr(),
            &mut free,
            std::ptr::null_mut(),
            std::ptr::null_mut(),
        )
    } == 0
    {
        return Err(failed());
    }
    if free < need {
        return Err(Fault::new(
            "NO_SPACE",
            "空间不足，请为恢复和回退副本腾出空间",
        ));
    }
    Ok(())
}

#[cfg(not(windows))]
pub(crate) fn check_space(_: &Path, _: u64) -> Result<(), Fault> {
    // All actual copies, syncs and verification still precede publication.
    Ok(())
}

fn inventory(path: &Path) -> Result<(Vec<PathBuf>, u64), Fault> {
    if !path.is_absolute()
        || path
            .components()
            .any(|c| c == std::path::Component::ParentDir)
    {
        return Err(invalid());
    }
    plain(path, true)?;
    let assets = path.join("attachments");
    plain(&assets, true)?;
    if fs::read_dir(path).map_err(|_| invalid())?.count() != 3 {
        return Err(invalid());
    }
    // Only use directory entries. A manifest key or a stored path never selects a source.
    let mut names = vec![PathBuf::from("axis.sqlite"), PathBuf::from("manifest.json")];
    for entry in fs::read_dir(&assets).map_err(|_| invalid())? {
        let name = entry.map_err(|_| invalid())?.file_name();
        if !name.to_str().is_some_and(|id| {
            !id.is_empty()
                && id
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')
        }) {
            return Err(invalid());
        }
        names.push(Path::new("attachments").join(name));
    }
    let mut bytes = 0u64;
    for name in &names {
        bytes = bytes.saturating_add(plain(&path.join(name), false)?);
    }
    Ok((names, bytes))
}

pub(crate) fn copy(source: &Path, dest: &Path) -> Result<(), Fault> {
    let mut opts = File::options();
    opts.read(true);
    #[cfg(windows)]
    {
        use std::os::windows::fs::OpenOptionsExt;
        use windows_sys::Win32::Storage::FileSystem::*;
        opts.share_mode(FILE_SHARE_READ)
            .custom_flags(FILE_FLAG_OPEN_REPARSE_POINT);
    }
    let mut input = opts.open(source).map_err(|_| invalid())?;
    #[cfg(windows)]
    {
        use std::os::windows::io::AsRawHandle;
        use windows_sys::Win32::Storage::FileSystem::*;
        let mut info = BY_HANDLE_FILE_INFORMATION::default();
        // SAFETY: live file handle and correctly sized output.
        if unsafe { GetFileInformationByHandle(input.as_raw_handle(), &mut info) } == 0
            || info.nNumberOfLinks != 1
            || info.dwFileAttributes & FILE_ATTRIBUTE_REPARSE_POINT != 0
        {
            return Err(invalid());
        }
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt;
        if input.metadata().map_err(|_| invalid())?.nlink() != 1 {
            return Err(invalid());
        }
    }
    let mut output = File::create_new(dest).map_err(|_| failed())?;
    io::copy(&mut input, &mut output).map_err(|_| failed())?;
    output.sync_all().map_err(|_| failed())
}

fn readonly(dir: &Path) -> Result<Connection, Fault> {
    let db =
        Connection::open_with_flags(dir.join("axis.sqlite"), OpenFlags::SQLITE_OPEN_READ_ONLY)?;
    db.execute_batch("PRAGMA trusted_schema=OFF;")?;
    Ok(db)
}

fn schema(db: &Connection) -> Result<Vec<(String, String, Option<String>)>, Fault> {
    Ok(db
        .prepare("SELECT type,name,sql FROM sqlite_schema ORDER BY type,name")?
        .query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?
        .collect::<Result<_, _>>()?)
}

pub(crate) fn verified_schema(
    dir: &Path,
    target: &Path,
    relocated: bool,
) -> Result<Connection, Fault> {
    // Never run Store::open (migrations and retryable cleanup) against an
    // untrusted schema or untrusted pending cleanup queue.
    let reference = TempDir::new_in(target).map_err(|_| failed())?;
    drop(Store::open(reference.path())?);
    let db = readonly(dir)?;
    // A live workspace can have an empty deferred-cleanup table after a purge.
    // A backup must never bring this table, and relocation cannot run queued deletes.
    if relocated
        && db
            .prepare("SELECT 1 FROM sqlite_schema WHERE type='table' AND name='pending_cleanup'")?
            .exists([])?
    {
        Connection::open(reference.path().join("axis.sqlite"))?.execute_batch(
            "CREATE TABLE pending_cleanup(id TEXT PRIMARY KEY, identity TEXT) STRICT",
        )?;
        if db.prepare("SELECT 1 FROM pending_cleanup")?.exists([])? {
            return Err(invalid());
        }
    }
    // Earlier workspaces predate daily outlines. Compare their exact schema
    // against a fresh reference without this table, never migrate the source.
    if !db
        .prepare("SELECT 1 FROM sqlite_schema WHERE type='table' AND name='outlines'")?
        .exists([])?
    {
        Connection::open(reference.path().join("axis.sqlite"))?
            .execute_batch("DROP TABLE outlines")?;
    }
    if schema(&db)? != schema(&readonly(reference.path())?)? {
        return Err(invalid());
    }
    Ok(db)
}

fn validate(dir: &Path, target: &Path) -> Result<Value, Fault> {
    let db = verified_schema(dir, target, false)?;
    if db.prepare("SELECT 1 FROM active_timer")?.exists([])?
        || db.prepare("SELECT 1 FROM workspace WHERE revision != (SELECT count(*)+1 FROM events)
            OR revision != coalesce((SELECT max(revision) FROM events),1)
            OR revision != (SELECT count(*)+1 FROM receipts)")?.exists([])?
        || db.prepare("SELECT 1 FROM events WHERE op_id != 'op-'||revision
            OR (data!='null' AND (json_type(data)!='object' OR json_type(data,'$.draft') IS NOT 'object'))")?.exists([])?
    {
        return Err(invalid());
    }
    backup::verify(dir)
}

struct Prepared {
    store: Store,
    dir: TempDir,
    summary: Value,
}

fn prepare(host: &Host, path: &Path) -> Result<Prepared, Fault> {
    let (names, bytes) = inventory(path)?;
    let mut rollback = plain(&host.data_dir().join("axis.sqlite"), false)?;
    for (_, source) in attachments::managed_index(&host.store)? {
        rollback = rollback.saturating_add(plain(&source, false)?);
    }
    // Allow another DB for the rebinding journal and filesystem overhead.
    let required = bytes
        .saturating_add(rollback)
        .saturating_add(plain(&path.join("axis.sqlite"), false)?)
        .saturating_add(1024 * 1024);
    check_space(&host.root, required)?;
    let name = format!("{PREFIX}{}", Uuid::new_v4());
    let dir = tempfile::Builder::new()
        .prefix(&name)
        .rand_bytes(0)
        .tempdir_in(&host.root)
        .map_err(|_| failed())?;
    let to = dir.path();
    fs::create_dir(to.join("attachments")).map_err(|_| failed())?;
    for member in &names {
        copy(&path.join(member), &to.join(member))?;
    }
    let manifest = validate(to, &host.root).map_err(|_| invalid())?;
    fs::remove_file(to.join("manifest.json")).map_err(|_| failed())?;
    let mut store = Store::open(to).map_err(|_| invalid())?;
    attachments::rebind_managed(&mut store).map_err(|_| invalid())?;
    if let Some(resolve) = host.local_offset {
        store.set_local_offset(resolve);
    }
    let current = readonly(host.data_dir())?;
    let mut counts = json!({});
    let mut q = current.prepare("SELECT data->>'kind',count(*) FROM objects GROUP BY 1")?;
    let mut rows = q.query([])?;
    while let Some(row) = rows.next()? {
        counts[row.get::<_, String>(0)?] = json!(row.get::<_, i64>(1)?);
    }
    let db = readonly(to)?;
    let mut missing = Vec::new();
    let mut q=db.prepare("SELECT o.id,l.path FROM objects o JOIN link_locations l
        ON o.id=l.file_id AND o.data->>'location'=l.token WHERE o.data->>'mode'='link' ORDER BY o.id")?;
    let mut rows = q.query([])?;
    while let Some(row) = rows.next()? {
        let path = row.get::<_, String>(1)?;
        if !Path::new(&path).is_file() {
            missing.push(json!({"id":row.get::<_,String>(0)?,"path":path}));
        }
    }
    let summary = json!({"manifest":manifest,"managed":names.len()-2, "missing":missing,
        "current":{"revision":host.store.revision()?,"counts":counts,"data":host.data_dir()},
        "requiredBytes":required,"retainedBytes":rollback,
        "impact":"整库替换，原数据目录与恢复前手工备份均保留并占用磁盘。旧授权、待确认请求和撤销栈失效，须通过回退副本恢复。"});
    Ok(Prepared {
        store,
        dir,
        summary,
    })
}

pub(crate) struct Preview {
    path: PathBuf,
    token: String,
    at: OffsetDateTime,
    summary: Value,
}

pub(crate) fn local(host: &mut Host, op: &str, args: &Value) -> Result<Value, Fault> {
    if op == "restore.preview" {
        host.restore_preview = None;
        let path = Path::new(args["path"].as_str().ok_or_else(invalid)?);
        return restore(host, path, false);
    }
    if !host
        .restore_preview
        .as_ref()
        .is_some_and(|p| args["token"] == p.token)
    {
        return Err(confirmation());
    }
    if op == "restore.cancel" {
        host.restore_preview = None;
        return Ok(json!({"cancelled":true}));
    }
    let path = Path::new(args["path"].as_str().ok_or_else(confirmation)?);
    restore(host, path, true)
}

/// Only trusted local approval code may call with confirmed=true. A valid
/// preview remains mandatory. External clients must never dispatch local ops.
pub fn restore(host: &mut Host, path: &Path, confirmed: bool) -> Result<Value, Fault> {
    if host.lifecycle.closed {
        return Err(Fault::new("CLOSED", "工作区已退出"));
    }
    let preview = host.restore_preview.take();
    let status = lifecycle::transition(host, "status")?;
    if status["draft"] == true || (confirmed && status["pending"] == true) {
        return Err(Fault::new("UNSAVED", "请先保存或清空待提交的输入"));
    }
    if status["timer"] != "idle" {
        return Err(Fault::new(
            "TIMER_ACTIVE",
            "请先结束计时或核对未结清的计时段",
        ));
    }
    if !confirmed {
        lifecycle::flush(host)?;
        let mut summary = prepare(host, path)?.summary;
        let token = Uuid::new_v4().to_string();
        host.restore_preview = Some(Preview {
            path: path.into(),
            token: token.clone(),
            at: (host.clock)(),
            summary: summary.clone(),
        });
        summary["token"] = json!(token);
        return Ok(summary);
    }
    let preview = preview.ok_or_else(confirmation)?;
    let now = (host.clock)();
    if preview.path != path
        || !(0..300).contains(&(now - preview.at).whole_seconds())
        || preview.summary["current"]["revision"] != host.store.revision()?
    {
        return Err(confirmation());
    }
    let Prepared {
        dir,
        store,
        summary,
    } = prepare(host, path)?;
    if summary != preview.summary {
        return Err(confirmation());
    }
    let rollback = backup::backup(host, "manual")?;
    let revision = store.revision()?;
    let workspace = dir
        .path()
        .file_name()
        .and_then(|n| n.to_str())
        .ok_or_else(failed)?
        .to_owned();
    if active(&host.root).map_err(|_| failed())?.0 != host.workspace {
        return Err(failed());
    }
    let current = host.root.join(CURRENT);
    if !current.try_exists().map_err(|_| failed())? {
        // Establish a recoverable pre-switch state before marking this as a
        // generation-based workspace. Even an interruption here keeps the old DB.
        let mut first = tempfile::NamedTempFile::new_in(&host.root).map_err(|_| failed())?;
        first.write_all(b"local").map_err(|_| failed())?;
        first.as_file().sync_all().map_err(|_| failed())?;
        first.persist_noclobber(&current).map_err(|_| failed())?;
    }
    let marker = host.root.join(LAYOUT);
    if !marker.try_exists().map_err(|_| failed())? {
        File::create_new(marker)
            .and_then(|f| f.sync_all())
            .map_err(|_| failed())?;
    }
    let mut pointer = tempfile::NamedTempFile::new_in(&host.root).map_err(|_| failed())?;
    pointer
        .write_all(workspace.as_bytes())
        .map_err(|_| failed())?;
    pointer.as_file().sync_all().map_err(|_| failed())?;
    // One same-volume replacement is the commit point. No fallible work follows.
    pointer.persist(current).map_err(|_| failed())?;
    host.data = dir.keep();
    host.store = store;
    host.workspace = workspace;
    host.session = Uuid::new_v4().to_string();
    host.last_daily = None;
    Ok(
        json!({"restored":true,"rollback":rollback["path"],"workspace":host.workspace,"session":host.session,
        "revision":revision,"previous":summary["current"]["data"],"data":host.data}),
    )
}
