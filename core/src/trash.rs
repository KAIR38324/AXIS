use crate::{Context, Fault, Store, commit, tree};
use rusqlite::params;
use serde_json::{Value, json};
use std::{fs, path::Path};

fn conflict() -> Fault {
    Fault::new("CONFLICT", "对象状态或确认已失效")
}

// Only containment edges, including legacy project roots. Never follow set membership or bindings.
fn subtree(s: &Store, id: &str) -> Result<Vec<Value>, Fault> {
    let mut stmt = s.db.prepare(
        "WITH RECURSIVE branch(id) AS (
 SELECT ?1
 UNION SELECT id FROM objects WHERE parent IS NULL AND data->>'project'=?1
 AND data->>'kind' IN ('task','stage','milestone') UNION SELECT o.id FROM objects o JOIN branch b ON o.parent=b.id)
 SELECT data FROM objects JOIN branch USING(id) ORDER BY id!=?1,id",
    )?;
    stmt.query_map([id], |r| r.get::<_, String>(0))?
        .map(|r| serde_json::from_str(&r?).map_err(|_| Fault::storage()))
        .collect()
}

// Reuse the actual containment plan, but never stage it. Read all roots and
// relation endpoints under the same revision, including overlapping selections.
pub fn preview(s: &Store, c: &Context, req: &Value) -> Result<Value, Fault> {
    let tx = s.db.unchecked_transaction()?;
    commit::authorize(s, c, req, "read")?;
    let args = &req["args"];
    let ids = match (args.get("id"), args.get("ids")) {
        (Some(id), None) => std::slice::from_ref(id),
        (None, Some(ids)) => ids
            .as_array()
            .filter(|v| !v.is_empty())
            .ok_or_else(Fault::invalid)?
            .as_slice(),
        _ => return Err(Fault::invalid()),
    };
    let mut affected = std::collections::BTreeSet::new();
    let mut rows = vec![];
    for id in ids {
        let sub = json!({"op":"trash","args":{"id":id}});
        commit::authorize(s, c, &sub, "read")?;
        let change = trash(s, &sub)?;
        commit::check_impact(c, &change)?;
        for row in change["before"].as_array().ok_or_else(Fault::invalid)? {
            if affected.insert(row["id"].as_str().ok_or_else(Fault::invalid)?.to_owned()) {
                rows.push(json!({"id":row["id"],"kind":row["kind"],"name":row["name"]}));
            }
        }
    }
    let mut related = vec![];
    {
        let mut q=tx.prepare("WITH selected(id) AS (SELECT value FROM json_each(?1)),
 edges(src,dst,kind) AS (
 SELECT o.id,d.value,'dependency' FROM objects o JOIN json_each(o.data,'$.dependencies') d
 UNION ALL SELECT id,data->>'bind','binding' FROM objects WHERE data->>'kind'='milestone' AND data->>'bind' IS NOT NULL)
 SELECT a.data,b.data,e.kind FROM edges e JOIN objects a ON a.id=e.src JOIN objects b ON b.id=e.dst
 WHERE (e.src IN selected) != (e.dst IN selected)
 AND a.data->>'deleted' IS NOT 1 AND b.data->>'deleted' IS NOT 1")?;
        let mut edges = q.query([json!(affected).to_string()])?;
        while let Some(edge) = edges.next()? {
            let read = |i: usize| -> Result<Value, Fault> {
                serde_json::from_str(&edge.get::<_, String>(i)?).map_err(|_| Fault::storage())
            };
            let a = read(0)?;
            let b = read(1)?;
            let (outside, inside) =
                if affected.contains(a["id"].as_str().ok_or_else(Fault::invalid)?) {
                    (&b, &a)
                } else {
                    (&a, &b)
                };
            if commit::check_object(c, outside).is_ok() {
                related.push(json!({"id":outside["id"],"name":outside["name"],"kind":outside["kind"],"affectedId":inside["id"],"relation":edge.get::<_,String>(2)?,"source":a["id"],"target":b["id"]}));
            }
        }
    }
    let revision = s.revision()?;
    tx.commit()?;
    Ok(
        json!({"revision":revision,"count":rows.len(),"affected":affected,"rows":rows,"related":related}),
    )
}

pub fn trash(s: &Store, req: &Value) -> Result<Value, Fault> {
    let a = &req["args"];
    let id = a["id"].as_str().ok_or_else(Fault::invalid)?;
    let root = s.get(id)?;
    if !matches!(
        root["kind"].as_str(),
        Some("group" | "project" | "stage" | "task" | "milestone")
    ) {
        return Err(Fault::invalid());
    }
    let op = req["op"].as_str().ok_or_else(Fault::invalid)?;
    let deleted = root["deleted"] == true;
    if deleted != matches!(op, "restore" | "purge")
        || root["trashRoot"].as_str().is_some_and(|x| x != id)
    {
        return Err(conflict());
    }
    if op != "purge"
        && a != &json!({"id":id})
        && !(op == "restore" && a == &json!({"id":id,"parent":a["parent"]}))
    {
        return Err(Fault::invalid());
    }
    let archive = matches!(op, "archive" | "unarchive");
    let mut before = if archive { vec![root] } else { subtree(s, id)? };
    if op == "purge" {
        return purge_plan(s, before);
    }
    // Project restore leaves pre-existing bin entries alone. Permanent project
    // removal previews every owned branch, including those earlier entries.
    if before[0]["kind"] == "project" {
        before.retain(|row| {
            row["id"] == id
                || if op == "trash" {
                    row["deleted"] != true
                } else {
                    row["trashRoot"] == id
                }
        });
    }
    let mut after = before.clone();
    let node = &mut after[0];
    match op {
        "archive" | "unarchive" => {
            if (node["archived"] == true) == (op == "archive") {
                return Err(conflict());
            }
            node["archived"] = json!(op == "archive");
        }
        "trash" => {
            // A separately trashed branch must survive a later purge of its former parent.
            if let Some(parent) = node.as_object_mut().unwrap().remove("parent") {
                node["originalParent"] = parent;
            }
            for n in &mut after {
                if n["deleted"] == true {
                    return Err(conflict());
                }
                n["deleted"] = json!(true);
                n["trashRoot"] = json!(id);
            }
        }
        "restore" => {
            if matches!(node["kind"].as_str(), Some("task" | "stage" | "milestone")) {
                let parent = a
                    .get("parent")
                    .or(node.get("originalParent"))
                    .or(node.get("parent"))
                    .unwrap_or(&node["project"])
                    .clone();
                let missing = || Fault::new("PARENT_REQUIRED", "原父级不可用，请重新选择");
                if s.get(parent.as_str().ok_or_else(Fault::invalid)?)
                    .map_err(|_| missing())?["deleted"]
                    == true
                {
                    return Err(missing());
                }
                tree::place(s, node, &json!({"parent":parent}))?;
                node.as_object_mut().unwrap().remove("originalParent");
            } else if a.get("parent").is_some() {
                return Err(Fault::invalid());
            }
            for n in &mut after {
                n.as_object_mut().unwrap().remove("trashRoot");
                n["deleted"] = json!(false);
            }
        }
        _ => return Err(Fault::invalid()),
    }
    let ids: Vec<_> = before.iter().map(|n| &n["id"]).collect();
    Ok(json!({"before":before,"after":after,"affected":ids,"result":{"id":id,"count":ids.len()}}))
}

fn purge_plan(s: &Store, mut before: Vec<Value>) -> Result<Value, Fault> {
    let id = before[0]["id"].clone();
    let mut remove = Vec::new();
    for node in &before {
        if node["deleted"] != true
            || (before[0]["kind"] != "project"
                && node["trashRoot"].as_str().is_some_and(|r| r != id))
        {
            return Err(conflict());
        }
        remove.push(node["id"].clone());
    }
    let mut assets = Vec::new();
    let mut identities = json!({});
    let (files, _) = crate::attachments::ownership(s, &remove)?;
    for file in files {
        let record = match s.get(&file) {
            Ok(n) => n,
            Err(e) if e.code == "NOT_FOUND" => continue,
            Err(e) => return Err(e),
        };
        if record["kind"] != "file" {
            continue;
        }
        if let Some(identity) = managed_identity(s, &record)? {
            identities[&file] = json!(identity);
            assets.push(file)
        }
        remove.push(record["id"].clone());
        before.push(record);
    }
    let mut after = Vec::new();
    if before[0]["kind"] == "project" {
        let mut stmt=s.db.prepare("SELECT data FROM objects WHERE data->>'kind'='group' AND EXISTS(SELECT 1 FROM json_each(data,'$.projects') WHERE value=?) ORDER BY id")?;
        for raw in stmt.query_map([id.as_str()], |r| r.get::<_, String>(0))? {
            let mut group: Value = serde_json::from_str(&raw?).map_err(|_| Fault::storage())?;
            before.push(group.clone());
            group["projects"]
                .as_array_mut()
                .ok_or_else(Fault::storage)?
                .retain(|p| p != &id);
            after.push(group);
        }
    }
    let affected: Vec<_> = before.iter().map(|n| &n["id"]).collect();
    Ok(
        json!({"before":before,"after":after,"affected":affected,"remove":remove,"assets":assets,"identities":identities,"irreversible":true,"result":{"id":id,"purged":remove.len()}}),
    )
}

// File IDs, never caller paths, determine the only eligible on-disk location.
fn valid_asset_id(id: &str) -> bool {
    !id.is_empty()
        && id
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
}

pub(crate) fn unverified() -> Fault {
    Fault::new(
        "ASSET_UNVERIFIED",
        "无法核实托管附件，请检查访问权限和文件位置",
    )
}

pub(crate) fn managed_identity(s: &Store, file: &Value) -> Result<Option<String>, Fault> {
    if file["managed"] == false
        || file["external"] == true
        || !matches!(file["mode"].as_str(), None | Some("managed"))
    {
        return Ok(None);
    }
    let id = file["id"].as_str().ok_or_else(unverified)?;
    if let Some(expected) = file.get("identity") {
        let actual = inspect(s, id, None)?;
        if file["mode"] != "managed"
            || expected.as_str().is_none()
            || actual.as_deref().is_some_and(|v| v != expected)
        {
            return Err(unverified());
        }
        return Ok(actual);
    }
    let stored = Path::new(file["path"].as_str().ok_or_else(unverified)?);
    let parent = stored.parent().ok_or_else(unverified)?;
    if parent.file_name() != Some("attachments".as_ref())
        || parent
            .parent()
            .ok_or_else(unverified)?
            .canonicalize()
            .map_err(|_| unverified())?
            != s.root
    {
        return if file["managed"] == true || file["mode"] == "managed" {
            Err(unverified())
        } else {
            Ok(None)
        };
    }
    if stored.file_name() != Some(id.as_ref()) {
        return Err(unverified());
    }
    inspect(s, id, None)
}

// Missing bytes need no retry. Any other inspection failure blocks confirmation.
pub(crate) fn inspect(
    s: &Store,
    id: &str,
    expected: Option<&str>,
) -> Result<Option<String>, Fault> {
    if !valid_asset_id(id) {
        return Err(unverified());
    }
    let dir = s.root.join("attachments");
    let path = dir.join(id);
    for target in [&dir, &path] {
        let meta = match fs::symlink_metadata(target) {
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
            result => result.map_err(|_| unverified())?,
        };
        if (target == &dir && !meta.is_dir())
            || (target == &path && !meta.is_file())
            || target.canonicalize().map_err(|_| unverified())? != *target
        {
            return Err(unverified());
        }
    }
    inspect_file(&path, expected).map(Some)
}

#[cfg(windows)]
fn inspect_file(path: &Path, expected: Option<&str>) -> Result<String, Fault> {
    use std::os::windows::fs::OpenOptionsExt;
    use windows_sys::Win32::Storage::FileSystem::*;
    let access =
        FILE_READ_ATTRIBUTES | FILE_READ_DATA | if expected.is_some() { DELETE } else { 0 };
    let file = fs::OpenOptions::new()
        .access_mode(access)
        .share_mode(FILE_SHARE_READ)
        .custom_flags(FILE_FLAG_OPEN_REPARSE_POINT)
        .open(path)
        .map_err(|_| unverified())?;
    let identity = file_identity(&file)?;
    if let Some(expected) = expected {
        if identity != expected {
            return Err(conflict());
        }
        delete_on_close(&file)?;
    }
    Ok(identity)
}

#[cfg(windows)]
pub(crate) fn delete_on_close(file: &fs::File) -> Result<(), Fault> {
    use std::os::windows::io::AsRawHandle;
    use windows_sys::Win32::Storage::FileSystem::*;
    let disposition = FILE_DISPOSITION_INFO { DeleteFile: true };
    // SAFETY: verified live handle and correctly sized input.
    let deleted = unsafe {
        SetFileInformationByHandle(
            file.as_raw_handle(),
            FileDispositionInfo,
            std::ptr::addr_of!(disposition).cast(),
            size_of::<FILE_DISPOSITION_INFO>() as u32,
        )
    };
    if deleted == 0 {
        return Err(unverified());
    }
    Ok(())
}

#[cfg(windows)]
pub(crate) fn file_identity(file: &fs::File) -> Result<String, Fault> {
    use std::os::windows::{fs::MetadataExt, io::AsRawHandle};
    use windows_sys::Win32::Storage::FileSystem::*;
    let meta = file.metadata().map_err(|_| unverified())?;
    if !meta.is_file() || meta.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT != 0 {
        return Err(unverified());
    }
    let mut info = FILE_ID_INFO::default();
    // SAFETY: live file handle, matching Win32 information class and buffer size.
    let read = unsafe {
        GetFileInformationByHandleEx(
            file.as_raw_handle(),
            FileIdInfo,
            std::ptr::addr_of_mut!(info).cast(),
            size_of::<FILE_ID_INFO>() as u32,
        )
    };
    if read == 0 {
        return Err(unverified());
    }
    let identity = format!(
        "{}:{:?}:{}",
        info.VolumeSerialNumber,
        info.FileId.Identifier,
        meta.creation_time()
    );
    Ok(identity)
}

#[cfg(unix)]
pub(crate) fn file_identity(file: &fs::File) -> Result<String, Fault> {
    Ok(unix_identity(&file.metadata().map_err(|_| unverified())?))
}

#[cfg(unix)]
fn unix_identity(meta: &fs::Metadata) -> String {
    use std::os::unix::fs::MetadataExt;
    format!(
        "{}:{}:{}:{}",
        meta.dev(),
        meta.ino(),
        meta.ctime(),
        meta.ctime_nsec()
    )
}

#[cfg(unix)]
fn inspect_file(path: &Path, expected: Option<&str>) -> Result<String, Fault> {
    let meta = fs::symlink_metadata(path).map_err(|_| unverified())?;
    let identity = unix_identity(&meta);
    if let Some(expected) = expected {
        if identity != expected || !meta.is_file() {
            return Err(conflict());
        }
        fs::remove_file(path).map_err(|_| unverified())?;
    }
    Ok(identity)
}

pub(crate) fn confirm(
    s: &Store,
    c: &Context,
    req: &Value,
    d: &Value,
) -> Result<Option<Value>, Fault> {
    commit::check_impact(c, d)?;
    // Purging one row also retires mixed batches. Check every affected project.
    let mut stmt=s.db.prepare("SELECT op_id,data FROM events e WHERE EXISTS(
 SELECT 1 FROM json_each(e.data,'$.draft.affected') a WHERE a.value IN (SELECT value FROM json_each(?))) ORDER BY revision")?;
    let mut retired = Vec::new();
    for row in stmt.query_map([d["remove"].to_string()], |r| {
        Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?))
    })? {
        let (op_id, raw) = row?;
        let event: Value = serde_json::from_str(&raw).map_err(|_| Fault::storage())?;
        commit::check_impact(c, &event["draft"])?;
        retired.push(op_id);
    }
    let a = &req["args"];
    let id = &a["id"];
    s.db.execute_batch(
        "CREATE TEMP TABLE IF NOT EXISTS purge_preview(token,actor,workspace,rev,issued,scope)",
    )?;
    let rev = s.revision()?;
    let scope = json!([
        id,
        d["affected"],
        d["assets"],
        d["identities"],
        c.projects,
        c.scopes
    ])
    .to_string();
    if a == &json!({"id":id}) {
        s.db.execute("DELETE FROM temp.purge_preview", [])?;
        let token:String=s.db.query_row("INSERT INTO temp.purge_preview VALUES(hex(randomblob(16)),?,?,?,unixepoch(?),?) RETURNING token",params![c.actor,c.workspace,rev,c.now,scope],|r|r.get(0))?;
        return Ok(Some(
            json!({"code":"CONFIRM_REQUIRED","token":token,"revision":rev,"retired":retired,"before":d["before"],"after":d["after"],"remove":d["remove"],"count":d["result"]["purged"],"assets":d["assets"],"irreversible":"永久删除所列对象、无引用托管附件及相关历史正文，无法撤销。保留冻结事实和独立备份。"}),
        ));
    }
    let action = if a.get("cancel").is_some() {
        "cancel"
    } else {
        "confirm"
    };
    let token = a[action].as_str().ok_or_else(Fault::invalid)?;
    if a != &json!({"id":id,(action):token}) {
        return Err(Fault::invalid());
    }
    if s.db.execute("DELETE FROM temp.purge_preview WHERE token=? AND actor=? AND workspace=? AND rev=? AND unixepoch(?)-issued BETWEEN 0 AND 299 AND scope=?",params![token,c.actor,c.workspace,rev,c.now,scope])?!=1{return Err(conflict())}
    Ok((action == "cancel").then(|| json!({"cancelled":true})))
}

// A mixed batch is one undo unit. Retain its operation facts, retire the entire payload and receipt.
pub(crate) fn redact(s: &Store, d: &mut Value) -> Result<(), Fault> {
    let ids = d["remove"].to_string();
    s.db.execute("UPDATE receipts SET request='null',response='null' WHERE op_id IN
(SELECT DISTINCT e.op_id FROM events e,json_each(e.data,'$.draft.affected') a WHERE a.value IN (SELECT value FROM json_each(?)))",[ids])?;
    s.db.execute("UPDATE events SET data=json_set(json_remove(data,'$.reason'),'$.draft',
json_object('irreversible',json('true'),'affected',data->'$.draft.affected'))
WHERE op_id IN (SELECT op_id FROM receipts WHERE request='null') AND data!='null' AND data->'$.draft.before' IS NOT NULL",[])?;

    queue(s, &d["identities"])?;
    d.as_object_mut()
        .ok_or_else(Fault::storage)?
        .remove("identities");
    d["before"] = json!([]);
    d["after"] = json!([]);
    Ok(())
}

pub(crate) fn queue(s: &Store, plan: &Value) -> Result<(), Fault> {
    s.db.execute_batch(
        "CREATE TABLE IF NOT EXISTS pending_cleanup(id TEXT PRIMARY KEY, identity TEXT) STRICT",
    )?;
    s.db.execute(
        "INSERT INTO pending_cleanup(id,identity) SELECT key,value FROM json_each(?) WHERE value IS NOT NULL",
        [plan.to_string()],
    )?;
    Ok(())
}

pub(crate) fn migrate_cleanup(db: &rusqlite::Connection) -> Result<(), Fault> {
    // Legacy jobs cannot be safely rebound to whatever occupies that path now.
    if db.query_row(
        "SELECT EXISTS(SELECT 1 FROM sqlite_master WHERE name='pending_cleanup')",
        [],
        |r| r.get::<_, bool>(0),
    )? && !db.query_row(
        "SELECT EXISTS(SELECT 1 FROM pragma_table_info('pending_cleanup') WHERE name='identity')",
        [],
        |r| r.get::<_, bool>(0),
    )? {
        db.execute_batch("ALTER TABLE pending_cleanup ADD COLUMN identity TEXT")?;
    }
    Ok(())
}

pub(crate) fn cleanup_pending(s: &Store) -> Result<bool, Fault> {
    if !s.db.query_row(
        "SELECT EXISTS(SELECT 1 FROM sqlite_master WHERE name='pending_cleanup')",
        [],
        |r| r.get::<_, bool>(0),
    )? {
        return Ok(false);
    }
    Ok(s.db
        .query_row("SELECT EXISTS(SELECT 1 FROM pending_cleanup)", [], |r| {
            r.get(0)
        })?)
}

// Never remove bytes before the receipt commits. Retry blocked files on reopen.
pub(crate) fn cleanup(s: &Store) -> Result<(), Fault> {
    if !cleanup_pending(s)? {
        return Ok(());
    }
    let tx = rusqlite::Transaction::new_unchecked(&s.db, rusqlite::TransactionBehavior::Immediate)?;
    let ids = tx
        .prepare("SELECT id,identity FROM pending_cleanup")?
        .query_map([], |r| {
            Ok((r.get::<_, String>(0)?, r.get::<_, Option<String>>(1)?))
        })?
        .collect::<Result<Vec<_>, _>>()?;
    let mut failed = false;
    let (_, live) = crate::attachments::ownership(s, &[])?;
    for (id, identity) in ids {
        if !valid_asset_id(&id) {
            return Err(Fault::storage());
        }
        let referenced = live.iter().any(|v| v.eq_ignore_ascii_case(&id))
            || tx.query_row(
                "SELECT EXISTS(SELECT 1 FROM objects WHERE id=?1 COLLATE NOCASE)",
                [&id],
                |r| r.get::<_, bool>(0),
            )?;

        if !referenced
            && identity
                .as_deref()
                .is_none_or(|expected| inspect(s, &id, Some(expected)).is_err())
        {
            failed = true;
            continue;
        }
        tx.execute("DELETE FROM pending_cleanup WHERE id=?", [&id])?;
    }
    tx.commit()?;
    if failed {
        return Err(Fault::storage());
    }
    Ok(())
}
