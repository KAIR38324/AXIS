//! One fixed launch lease per installation, one writer lease per data root.
//! The location file is the only commit point. Never create a replacement
//! workspace when a previously selected drive is missing.
use crate::{Host, backup, lifecycle, restore, storage};
use axis_core::{Fault, Store, attachments};
use rusqlite::{Connection, OpenFlags};
use serde_json::{Value, json};
use std::{
    fs::{self, File},
    io::{self, Write},
    path::{Path, PathBuf},
};
use time::{OffsetDateTime, format_description::well_known::Rfc3339};
use uuid::Uuid;

fn unavailable() -> Fault {
    Fault::new(
        "LOCATE_WORKSPACE",
        "工作区不可用。请连接原磁盘，或重新选择已有的工作区目录。",
    )
}
fn failed() -> Fault {
    Fault::new(
        "MOVE_FAILED",
        "迁移未完成，仍使用原目录。请检查磁盘、附件和权限，然后选择新的空目录。",
    )
}
fn disk<T>(r: io::Result<T>) -> Result<T, Fault> {
    r.map_err(|_| failed())
}

pub(crate) struct Installation {
    location: PathBuf,
    _launch: File,
}

impl Installation {
    fn publish(&self, root: &Path) -> Result<(), Fault> {
        let mut pointer = disk(tempfile::NamedTempFile::new_in(
            self.location.parent().ok_or_else(failed)?,
        ))?;
        disk(pointer.write_all(root.to_str().ok_or_else(failed)?.as_bytes()))?;
        disk(pointer.as_file().sync_all())?;
        pointer.persist(&self.location).map_err(|_| failed())?;
        Ok(())
    }
}

impl Host {
    pub fn open_installation(default: &Path, selected: Option<&Path>) -> Result<Self, Fault> {
        let mut host = Self::open_installation_with_clock(default, selected, || {
            OffsetDateTime::now_local().unwrap_or_else(|_| OffsetDateTime::now_utc())
        })?;
        host.set_local_offset(|instant| {
            time::UtcOffset::local_offset_at(instant)
                .map_err(|_| Fault::new("CLOCK", "无法读取本地时区"))
        });
        Ok(host)
    }

    /// The default workspace's parent is the fixed, private installation home.
    /// A user-selected existing root must pass verification before re-pointing.
    pub fn open_installation_with_clock(
        default: &Path,
        selected: Option<&Path>,
        clock: impl Fn() -> OffsetDateTime + Send + 'static,
    ) -> Result<Self, Fault> {
        let home = default.parent().ok_or_else(storage)?;
        fs::create_dir_all(home).map_err(|_| storage())?;
        let install = Installation {
            _launch: Self::lease(&home.join("axis-launch.lock"))?,
            location: home.join("axis-location"),
        };
        let marker = home.join("axis-configured");
        let initialized = marker.try_exists().map_err(|_| unavailable())?;
        let (root, existing) = match selected {
            Some(path) => (path.to_owned(), true),
            None => match fs::read_to_string(&install.location) {
                Ok(p) => (PathBuf::from(p), true),
                Err(e) if e.kind() == io::ErrorKind::NotFound && !initialized => (
                    default.to_owned(),
                    default
                        .join("axis.lock")
                        .try_exists()
                        .map_err(|_| unavailable())?,
                ),
                Err(_) => return Err(unavailable()),
            },
        };
        if !root.is_absolute() {
            return Err(unavailable());
        }
        let mut host =
            Self::open_root(&root, clock, existing, selected.map(|_| home)).map_err(|e| {
                if e.code == "ALREADY_OPEN" {
                    e
                } else {
                    unavailable()
                }
            })?;
        if selected.is_some() {
            // A drive letter or a folder name may have changed.
            attachments::rebind_managed(&mut host.store).map_err(|_| unavailable())?;
        }
        #[cfg(windows)]
        {
            host.activation = crate::activation::Activation::new(&install._launch)?;
        }
        if !initialized || selected.is_some() {
            install.publish(&root).map_err(|_| unavailable())?;
        }
        if !initialized {
            File::create_new(marker)
                .and_then(|f| f.sync_all())
                .map_err(|_| unavailable())?;
        }
        host.installation = Some(install);
        Ok(host)
    }
}

pub(crate) fn check_database(dir: &Path) -> Result<(), Fault> {
    let file = dir.join("axis.sqlite");
    if restore::plain(&file, false)? == 0 {
        return Err(unavailable());
    }
    let db = Connection::open_with_flags(file, OpenFlags::SQLITE_OPEN_READ_ONLY)?;
    db.execute_batch("PRAGMA trusted_schema=OFF;")?;
    if db.query_row("PRAGMA user_version", [], |r| r.get::<_, i64>(0))? != 1
        || db.query_row(
            "SELECT count(*) FROM workspace WHERE revision>=1",
            [],
            |r| r.get::<_, i64>(0),
        )? != 1
        || db.query_row("PRAGMA quick_check", [], |r| r.get::<_, String>(0))? != "ok"
        || db.prepare("PRAGMA foreign_key_check")?.exists([])?
    {
        return Err(unavailable());
    }
    Ok(())
}

// Inventory before writing, accounting for default manual and daily packages.
// Walk only real directories, never reparse points or manifest-provided names.
fn backup_inventory(root: &Path, bytes: &mut u64) -> Result<Vec<(PathBuf, bool)>, Fault> {
    let mut entries = vec![];
    let backups = PathBuf::from("backups");
    if !disk(root.join(&backups).try_exists())? {
        return Ok(entries);
    }
    let mut dirs = vec![backups];
    while let Some(dir) = dirs.pop() {
        let path = root.join(&dir);
        restore::plain(&path, true)?;
        entries.push((dir.clone(), true));
        for entry in disk(fs::read_dir(path))? {
            let entry = disk(entry)?;
            let member = dir.join(entry.file_name());
            if disk(entry.file_type())?.is_dir() {
                dirs.push(member);
            } else {
                *bytes = bytes.saturating_add(restore::plain(&entry.path(), false)?);
                entries.push((member, false));
            }
        }
    }
    Ok(entries)
}

fn migrate(host: &mut Host, root: &Path) -> Result<Value, Fault> {
    let install = host.installation.as_ref().ok_or_else(failed)?;
    if !root.is_absolute()
        || root
            .components()
            .any(|c| c == std::path::Component::ParentDir)
        || restore::active(&host.root)?.0 != host.workspace
        || disk(fs::read_to_string(&install.location))? != host.root.to_str().ok_or_else(failed)?
        || disk(root.canonicalize())?.starts_with(disk(host.root.canonicalize())?)
        || disk(fs::read_dir(root))?.next().is_some()
    {
        return Err(failed());
    }
    restore::plain(root, true)?;
    let mut bytes = restore::plain(&host.data_dir().join("axis.sqlite"), false)?.saturating_mul(2);
    for (_, file) in attachments::managed_index(&host.store)? {
        bytes = bytes.saturating_add(restore::plain(&file, false)?);
    }
    let backups = backup_inventory(&host.root, &mut bytes)?;
    restore::check_space(root, bytes.saturating_add(1024 * 1024))?;
    // Fence the new root until every copy, rebind and verification succeeds.
    // Never recursively remove a directory chosen by the user on failure.
    let fence = root.join("axis-incomplete");
    disk(disk(File::create_new(&fence))?.sync_all())?;
    let lease = Host::lease(&root.join("axis.lock"))?;
    let data = if host.workspace == "local" {
        root.to_owned()
    } else {
        let next = root.join(&host.workspace);
        disk(fs::create_dir(&next))?;
        next
    };
    for name in ["axis-current", "axis-generations", "backup-days"] {
        let from = host.root.join(name);
        if disk(from.try_exists())? {
            restore::copy(&from, &root.join(name))?;
        }
    }
    for (member, is_dir) in backups {
        let src = host.root.join(&member);
        let dst = root.join(member);
        if is_dir {
            disk(fs::create_dir(dst))?;
        } else {
            restore::copy(&src, &dst)?;
            if backup::digest(&src)? != backup::digest(&dst)? {
                return Err(failed());
            }
        }
    }
    let stamp = (host.clock)().format(&Rfc3339).map_err(|_| failed())?;
    let stage = disk(tempfile::TempDir::new_in(root))?;
    let snapshot = backup::write_snapshot(host, stage.path(), &stamp, "manual")?;
    for name in ["axis.sqlite", "attachments"] {
        let dest = data.join(name);
        if disk(dest.try_exists())? {
            return Err(failed());
        }
        disk(fs::rename(stage.path().join(name), dest))?;
    }
    disk(stage.close())?;
    let mut store = Store::open(&data)?;
    attachments::rebind_managed(&mut store)?;
    if let Some(offset) = host.local_offset {
        store.set_local_offset(offset)
    }
    check_database(&data)?;
    let revision = store.revision()?;
    if snapshot["revision"] != revision
        || restore::active(root)? != (host.workspace.clone(), data.clone())
    {
        return Err(failed());
    }
    let session = Uuid::new_v4().to_string();
    let reply = json!({"moved":true,"root":root,"previous":host.root,"data":data,"workspace":host.workspace,
        "session":session,"revision":revision});
    disk(fs::remove_file(fence))?;
    install.publish(root)?;
    host.store = store;
    host._lease = lease;
    host.data = data;
    host.root = root.to_owned();
    host.restore_preview = None;
    host.session = session;
    host.last_daily = None;
    Ok(reply)
}

pub fn preferences(host: &mut Host, req: &Value) -> Result<Value, Fault> {
    if host.lifecycle.closed {
        return Err(Fault::new("CLOSED", "工作区已退出"));
    }
    if req.get("origin").is_some_and(|v| v != "ui") {
        return Err(Fault::new("FORBIDDEN", "设置仅供本机窗口使用"));
    }
    match req["op"].as_str() {
        Some("settings") => {
            let days = backup::settings(host, &json!({}))?;
            Ok(
                json!({"root":host.root,"data":host.data,"days":days["days"],"login":host.login_enabled(),
                "version":env!("CARGO_PKG_VERSION")}),
            )
        }
        Some("storage.move") => {
            let status = lifecycle::transition(host, "status")?;
            if status["draft"] == true {
                return Err(Fault::new("UNSAVED", "请先保存或清空未提交的输入"));
            }
            if status["timer"] != "idle" {
                return Err(Fault::new("TIMER_ACTIVE", "请先结束或核对计时"));
            }
            lifecycle::flush(host)?;
            let root = Path::new(req["args"]["to"].as_str().ok_or_else(failed)?);
            migrate(host, root).map_err(|e| {
                if e.code == "NO_SPACE" {
                    Fault::new("NO_SPACE", "目标空间不足，请为数据、附件和备份腾出空间")
                } else {
                    failed()
                }
            })
        }
        // Q1 supplies a release source. Never infer "latest" while offline.
        Some("update.check") => Ok(
            json!({"status":"unavailable","installed":false,"version":env!("CARGO_PKG_VERSION"),
            "message":"尚未配置更新源，可继续离线使用。"}),
        ),
        _ => Err(Fault::new("INVALID", "未知设置项")),
    }
}
