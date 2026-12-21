//! A package is one atomically published directory. Only the workspace writer
//! can prepare it. Never copy a live DB, sidecars or the workspace tree.
use crate::{Fault, Host, lifecycle};
use axis_core::{Store, attachments::managed_index};
use rusqlite::{Connection, OpenFlags};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::{
    fs::{self, File},
    io::{Read, Write},
    path::{Path, PathBuf},
};
use time::{OffsetDateTime, format_description::well_known::Rfc3339};
use uuid::Uuid;

fn invalid() -> Fault {
    Fault::new("INVALID_BACKUP", "备份校验失败，请检查文件和磁盘后重试")
}
fn bad_args() -> Fault {
    Fault::new("INVALID", "请检查备份类型、目录或保留天数")
}
fn io<T>(r: std::io::Result<T>) -> Result<T, Fault> {
    r.map_err(|_| Fault::new("BACKUP_IO", "无法读写备份，请检查空间及权限"))
}
fn db(path: &Path) -> Result<Connection, Fault> {
    Ok(Connection::open_with_flags(
        path.join("axis.sqlite"),
        OpenFlags::SQLITE_OPEN_READ_ONLY,
    )?)
}

fn snapshot(host: &Host, path: &Path) -> Result<(), Fault> {
    // Build the current schema in a fresh file to exclude free pages, temporary
    // work, running timers and local authorization tables, including future ones.
    drop(Store::open(path)?);
    let mut target = Connection::open(path.join("axis.sqlite"))?;
    target.execute_batch("PRAGMA foreign_keys=OFF; PRAGMA synchronous=FULL;")?;
    target.execute(
        "ATTACH DATABASE ? AS src",
        [host
            .data_dir()
            .join("axis.sqlite")
            .to_str()
            .ok_or_else(bad_args)?],
    )?;
    let tx = target.transaction()?;
    tx.execute_batch("DELETE FROM main.workspace;")?;
    for table in [
        "workspace",
        "objects",
        "events",
        "receipts",
        "snapshots",
        "link_locations",
        "calendar",
        "saved_views",
        "field_defs",
        "templates",
        "outlines",
    ] {
        let fields = if table == "objects" { "id,data" } else { "*" };
        tx.execute_batch(&format!(
            "INSERT INTO main.{table} SELECT {fields} FROM src.{table}"
        ))?;
    }
    tx.commit()?;
    Ok(())
}

fn checksum(mut input: File, mut output: impl Write) -> Result<String, Fault> {
    let mut hash = Sha256::new();
    let mut buf = [0; 65536];
    loop {
        let n = io(input.read(&mut buf))?;
        if n == 0 {
            break;
        }
        hash.update(&buf[..n]);
        io(output.write_all(&buf[..n]))?;
    }
    use std::fmt::Write;
    let mut hex = String::new();
    for byte in hash.finalize() {
        write!(hex, "{byte:02x}").unwrap();
    }
    Ok(hex)
}
pub(crate) fn digest(path: &Path) -> Result<String, Fault> {
    if !io(path.symlink_metadata())?.is_file() {
        return Err(invalid());
    }
    checksum(io(File::open(path))?, std::io::sink())
}

fn describe(root: &Path, stamp: &str, kind: &str, files: Value) -> Result<Value, Fault> {
    let conn = db(root)?;
    let (schema, rev) = conn.query_row(
        "SELECT user_version,revision FROM pragma_user_version,workspace",
        [],
        |r| Ok((r.get::<_, i64>(0)?, r.get::<_, i64>(1)?)),
    )?;
    let mut counts = json!({});
    let mut q = conn.prepare("SELECT data->>'kind',count(*) FROM objects GROUP BY 1")?;
    let mut rows = q.query([])?;
    while let Some(row) = rows.next()? {
        counts[row.get::<_, String>(0)?] = json!(row.get::<_, i64>(1)?);
    }
    let mut q = conn.prepare("SELECT file_id,path FROM link_locations ORDER BY token")?;
    let external = q
        .query_map([], |r| {
            Ok(json!({"id":r.get::<_,String>(0)?,"path":r.get::<_,String>(1)?}))
        })?
        .collect::<Result<Vec<_>, _>>()?;
    Ok(
        json!({"format":1,"schema":schema,"revision":rev,"createdAt":stamp,"kind":kind,"counts":counts,"external":external,"externalNote":"外链只保留路径及描述，不含文件内容","sha256":files}),
    )
}

fn manifest(path: &Path) -> Result<Value, Fault> {
    serde_json::from_slice(&io(fs::read(path.join("manifest.json")))?).map_err(|_| invalid())
}

// Integrity verification for the generated package. D4 must still validate
// untrusted imports, schema, space, paths and rebind managed file identities.
pub fn verify(path: &Path) -> Result<Value, Fault> {
    let base = io(path.canonicalize())?;
    if io(path.join("attachments").canonicalize())? != base.join("attachments")
        || !io(path.join("manifest.json").symlink_metadata())?.is_file()
        || io(fs::read_dir(path))?.count() != 3
    {
        return Err(invalid());
    }
    let m = manifest(path)?;
    let stamp = m["createdAt"].as_str().ok_or_else(invalid)?;
    OffsetDateTime::parse(stamp, &Rfc3339).map_err(|_| invalid())?;
    let kind = m["kind"].as_str().ok_or_else(invalid)?;
    if !matches!(kind, "manual" | "daily")
        || m["schema"] != 1
        || m["sha256"]["axis.sqlite"] != digest(&path.join("axis.sqlite"))?
    {
        return Err(invalid());
    }
    let conn = db(path)?;
    if conn.query_row("PRAGMA integrity_check", [], |r| r.get::<_, String>(0))? != "ok"
        || conn.prepare("PRAGMA foreign_key_check")?.exists([])?
    {
        return Err(invalid());
    }
    let mut files = json!({"axis.sqlite":m["sha256"]["axis.sqlite"]});
    let mut q=conn.prepare("SELECT id FROM objects WHERE data->>'kind'='file' AND coalesce(data->>'mode','managed')!='link' AND coalesce(data->>'external',0)!=1 AND coalesce(data->>'managed',1)!=0")?;
    for row in q.query_map([], |r| r.get::<_, String>(0))? {
        let id = row?;
        if id.is_empty()
            || !id
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
        {
            return Err(invalid());
        }
        let name = format!("attachments/{id}");
        files[&name] = json!(digest(&path.join(&name))?);
    }
    if io(fs::read_dir(path.join("attachments")))?.count() + 1 != files.as_object().unwrap().len()
        || describe(path, stamp, kind, files)? != m
    {
        return Err(invalid());
    }
    Ok(m)
}

fn days(h: &Host) -> Result<u32, Fault> {
    match fs::read_to_string(h.root.join("backup-days")) {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(30),
        other => io(other)?
            .parse()
            .ok()
            .filter(|n| *n > 0)
            .ok_or_else(bad_args),
    }
}
pub(crate) fn settings(h: &Host, args: &Value) -> Result<Value, Fault> {
    if let Some(n) = args.get("days") {
        let n = n
            .as_u64()
            .filter(|n| (1..=u32::MAX as u64).contains(n))
            .ok_or_else(bad_args)?;
        let mut f = io(tempfile::NamedTempFile::new_in(&h.root))?;
        io(write!(f, "{n}"))?;
        io(f.as_file().sync_all())?;
        io(f.persist(h.root.join("backup-days")).map_err(|e| e.error))?;
    }
    Ok(json!({"days":days(h)?}))
}

fn directory(host: &Host) -> Result<PathBuf, Fault> {
    let root = host.root.join("backups");
    io(fs::create_dir_all(&root))?;
    if io(root.canonicalize())? != io(host.root.canonicalize())?.join("backups") {
        return Err(invalid());
    }
    Ok(root)
}
fn entries(dir: &Path) -> Result<Vec<(PathBuf, OffsetDateTime, String)>, Fault> {
    let mut packages = vec![];
    for entry in io(fs::read_dir(dir))? {
        let entry = io(entry)?;
        let path = entry.path();
        if !io(entry.file_type())?.is_dir() {
            continue;
        }
        let Ok(m) = manifest(&path) else { continue };
        let Some(kind @ ("manual" | "daily")) = m["kind"].as_str() else {
            continue;
        };
        let Ok(at) = OffsetDateTime::parse(m["createdAt"].as_str().unwrap_or(""), &Rfc3339) else {
            continue;
        };
        let prefix = format!("{kind}-{}-", at.date());
        if m["format"] == 1
            && entry
                .file_name()
                .to_string_lossy()
                .strip_prefix(&prefix)
                .is_some_and(|id| Uuid::parse_str(id).is_ok())
        {
            packages.push((path, at, kind.to_owned()));
        }
    }
    packages.sort_by_key(|p| std::cmp::Reverse(p.1));
    Ok(packages)
}

pub(crate) fn list(h: &Host) -> Result<Value, Fault> {
    let mut result = json!({"manual":0,"daily":0,"items":[],"days":days(h)?});
    for (path, at, kind) in entries(&directory(h)?)? {
        result[&kind] = json!(result[&kind].as_u64().unwrap() + 1);
        result["items"].as_array_mut().unwrap().push(
            json!({"path":path,"kind":kind,"createdAt":at.format(&Rfc3339).map_err(|_|invalid())?}),
        );
    }
    Ok(result)
}

pub fn backup(host: &mut Host, kind: &str) -> Result<Value, Fault> {
    create(host, &json!({"kind":kind}))
}

pub(crate) fn create(host: &mut Host, args: &Value) -> Result<Value, Fault> {
    if host.lifecycle.closed {
        return Err(Fault::new("CLOSED", "工作区已退出"));
    }
    let kind = args["kind"]
        .as_str()
        .filter(|k| matches!(*k, "manual" | "daily"))
        .ok_or_else(bad_args)?;
    let now = (host.clock)();
    let stamp = now.format(&Rfc3339).map_err(|_| invalid())?;
    let dir = match args.get("directory") {
        None => directory(host)?,
        Some(d) if kind == "manual" => {
            let dest = PathBuf::from(d.as_str().ok_or_else(bad_args)?);
            if !dest.is_absolute()
                || !dest.is_dir()
                || io(dest.canonicalize())?.starts_with(io(host.root.canonicalize())?)
            {
                return Err(bad_args());
            }
            dest
        }
        _ => return Err(bad_args()),
    };
    let mut expired = vec![];
    if kind == "daily" {
        let keep = days(host)?;
        for (path, at, k) in entries(&dir)? {
            if k != "daily" {
                continue;
            }
            if at.date() == now.date() && verify(&path).is_ok() {
                return Ok(json!({"created":0,"path":path}));
            }
            if (now.date() - at.date()).whole_days() >= i64::from(keep) {
                expired.push(path)
            }
        }
    }
    lifecycle::flush(host)?;
    let stage = io(tempfile::Builder::new()
        .prefix(".writing-")
        .tempdir_in(&dir))?;
    let p = stage.path();
    let m = write_snapshot(host, p, &stamp, kind)?;
    let path = dir.join(format!("{kind}-{}-{}", now.date(), Uuid::new_v4()));
    io(fs::rename(p, &path))?;
    let _ = stage.keep();
    let mut retained = vec![];
    for mut old in expired {
        if prune(&mut old).is_err() {
            retained.push(old)
        }
    }
    Ok(json!({"created":1,"path":path,"manifest":m,"cleanupFailed":retained}))
}

pub(crate) fn write_snapshot(
    host: &Host,
    p: &Path,
    stamp: &str,
    kind: &str,
) -> Result<Value, Fault> {
    let revision = host.store.revision()?;
    snapshot(host, p)?;
    let mut files = json!({"axis.sqlite":digest(&p.join("axis.sqlite"))?});
    io(fs::create_dir(p.join("attachments")))?;
    for (id, source) in managed_index(&host.store)? {
        let name = format!("attachments/{id}");
        let mut dest = io(File::create_new(p.join(&name)))?;
        let mut opts = File::options();
        opts.read(true);
        #[cfg(windows)]
        {
            use std::os::windows::fs::OpenOptionsExt;
            opts.share_mode(windows_sys::Win32::Storage::FileSystem::FILE_SHARE_READ);
        }
        files[&name] = json!(checksum(io(opts.open(source))?, &mut dest)?);
        io(dest.sync_all())?;
    }
    let m = describe(p, stamp, kind, files)?;
    let mut f = io(File::create_new(p.join("manifest.json")))?;
    io(f.write_all(m.to_string().as_bytes()))?;
    io(f.sync_all())?;
    drop(f);
    if m["revision"] != revision || verify(p)? != m {
        return Err(invalid());
    }
    Ok(m)
}

// Remove only known members. Never recursively delete a user-populated tree.
fn prune(old: &mut PathBuf) -> Result<(), Fault> {
    let m = verify(old)?;
    if m["kind"] != "daily" {
        return Err(invalid());
    }
    // Unpublish atomically. Report the actual location if cleanup is interrupted.
    let retired = old.with_file_name(format!(".pruning-{}", Uuid::new_v4()));
    io(fs::rename(&*old, &retired))?;
    *old = retired;
    if verify(old)? != m {
        return Err(invalid());
    }
    for name in m["sha256"].as_object().ok_or_else(invalid)?.keys() {
        if name.starts_with("attachments/") {
            io(fs::remove_file(old.join(name)))?;
        }
    }
    io(fs::remove_dir(old.join("attachments")))?;
    io(fs::remove_file(old.join("axis.sqlite")))?;
    io(fs::remove_file(old.join("manifest.json")))?;
    io(fs::remove_dir(old))
}
