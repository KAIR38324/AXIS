//! File bytes are owned by the workspace. Rows, templates and undo payloads
//! reference them by ID. Only a trusted UI command can introduce a path.
use crate::{Context, Fault, Store, commit, content, trash};
use rusqlite::params;
use serde_json::{Value, json};
use std::{
    collections::BTreeSet,
    fs,
    io::{self, Read, Seek},
    path::{Path, PathBuf},
};

type Refs = BTreeSet<String>;

fn string(v: &Value) -> Result<&str, Fault> {
    v.as_str()
        .filter(|v| !v.trim().is_empty())
        .ok_or_else(Fault::invalid)
}
fn fresh(s: &Store) -> Result<String, Fault> {
    Ok(s.db.query_row("SELECT lower(hex(randomblob(16)))", [], |r| r.get(0))?)
}

fn fields(s: &Store) -> Result<Refs, Fault> {
    Ok(s.db
        .prepare("SELECT id FROM field_defs WHERE data->>'type'='attachment'")?
        .query_map([], |r| r.get(0))?
        .collect::<Result<_, _>>()?)
}

fn references(row: &Value, fields: &Refs) -> Result<Refs, Fault> {
    let mut ids = Refs::new();
    if let Some(files) = row["files"].as_array() {
        for id in files {
            ids.insert(string(id)?.to_owned());
        }
    }
    if let Some(values) = row["values"].as_object() {
        for (k, v) in values {
            if fields.contains(k)
                && let Some(id) = v.as_str()
            {
                ids.insert(id.to_owned());
            }
        }
    }
    content::visit(&row["document"]["blocks"], &mut |v| {
        if v["type"] == "attachment" {
            ids.insert(string(&v["target"])?.to_owned());
        }
        Ok(())
    })?;
    Ok(ids)
}

// Validate after staging field definitions so that conversions and template
// clones cannot turn unrelated strings into unauthorized attachment IDs.
pub(crate) fn validate(s: &Store, c: &Context, d: &Value) -> Result<(), Fault> {
    let rows = d["after"].as_array().ok_or_else(Fault::invalid)?;
    // Undo can take place after another project has acquired a reference.
    if d.get("target").is_some() {
        for file in rows.iter().filter(|r| r["kind"] == "file") {
            let projects = consumers(s, string(&file["id"])?)?;
            commit::check_object(c, &json!({"projects":projects}))?;
        }
    }
    if !rows.iter().any(|r| {
        r.get("values").is_some() || r.get("document").is_some() || r.get("files").is_some()
    }) {
        return Ok(());
    }
    let fields = fields(s)?;
    for row in rows {
        let mut new = references(row, &fields)?;
        if d["fieldDelta"]["after"]["type"] != "attachment"
            && let Ok(old) = s.get(string(&row["id"])?)
        {
            let existing = references(&old, &fields)?;
            new.retain(|id| !existing.contains(id));
        }
        for id in new {
            let file = s.get(&id).map_err(|_| denied())?;
            if file["kind"] != "file" || file["deleted"] == true {
                return Err(denied());
            }
            commit::check_object(c, &file)?;
        }
    }
    Ok(())
}
fn denied() -> Fault {
    Fault::new("FORBIDDEN", "没有附件访问权限")
}
/// Return only a bounded slice of a verified managed file. A caller never supplies a path.
pub fn read_chunk(
    s: &Store,
    c: &Context,
    id: &str,
    offset: u64,
    length: usize,
) -> Result<(Vec<u8>, u64), Fault> {
    if !c.scopes.iter().any(|v| v == "files") || !(1..=1024 * 1024).contains(&length) {
        return Err(denied());
    }
    let record = s.get(id).map_err(|_| denied())?;
    commit::check_object(c, &record)?;
    if record["kind"] != "file" || record["deleted"] == true || record["id"] != id {
        return Err(denied());
    }
    let expected = trash::managed_identity(s, &record)?.ok_or_else(denied)?;
    let mut file = fs::File::open(s.root.join("attachments").join(id)).map_err(|_| denied())?;
    if trash::file_identity(&file)? != expected {
        return Err(denied());
    }
    let size = file.metadata().map_err(|_| denied())?.len();
    if offset > size {
        return Err(Fault::invalid());
    }
    file.seek(io::SeekFrom::Start(offset))
        .map_err(|_| denied())?;
    let mut data = Vec::new();
    file.take(length as u64)
        .read_to_end(&mut data)
        .map_err(|_| denied())?;
    Ok((data, size))
}

fn available(s: &Store, file: &Value) -> Result<bool, Fault> {
    if file["mode"] == "link" {
        let path: String = s.db.query_row(
            "SELECT path FROM link_locations WHERE token=? AND file_id=?",
            params![file["location"].as_str(), file["id"].as_str()],
            |r| r.get(0),
        )?;
        Ok(Path::new(&path).is_file())
    } else {
        Ok(trash::managed_identity(s, file).is_ok_and(|v| v.is_some()))
    }
}

fn list(s: &Store, row: &Value) -> Result<Value, Fault> {
    let mut items = Vec::new();
    let mut count = 0;
    for id in references(row, &fields(s)?)? {
        let file = s.get(&id)?;
        if file["kind"] != "file" {
            return Err(Fault::storage());
        }
        let ok = available(s, &file)?;
        if ok {
            count += 1;
        }
        let mode = file["mode"].as_str().unwrap_or("managed");
        let name = file["name"].as_str().unwrap_or(&id);
        items.push(json!({"ref":id,"mode":mode,"name":name,"available":ok}));
    }
    Ok(json!({"items":items,"available":count,"missing":items.len()-count}))
}

pub fn attachments(s: &Store, req: &Value) -> Result<Value, Fault> {
    let a = &req["args"];
    let id = string(&a["id"])?;
    let row = s.get(id)?;
    if row["deleted"] == true
        || !matches!(
            row["kind"].as_str(),
            Some("task" | "project" | "stage" | "milestone")
        )
    {
        return Err(Fault::invalid());
    }
    let op = string(&req["op"])?;
    let allowed: &[&str] = match op {
        "attachment.list" => &["id"],
        "attachment.add" => &["id", "mode", "path"],
        "attachment.remove" => &["id", "ref"],
        "attachment.relink" => &["id", "ref", "path"],
        _ => return Err(Fault::invalid()),
    };
    if a.as_object()
        .ok_or_else(Fault::invalid)?
        .keys()
        .any(|k| !allowed.contains(&k.as_str()))
    {
        return Err(Fault::invalid());
    }
    if op == "attachment.list" {
        return list(s, &row);
    }
    let mut next = row.clone();
    if op == "attachment.remove" {
        let key = string(&a["ref"])?;
        let files = next["files"].as_array_mut().ok_or_else(Fault::invalid)?;
        if !files.iter().any(|v| v == key) {
            return Err(Fault::invalid());
        }
        files.retain(|v| v != key);
        return Ok(json!({"before":[row],"after":[next],"affected":[id],"result":{"ref":key}}));
    }
    let path = Path::new(string(&a["path"])?);
    if !path.is_absolute() {
        return Err(Fault::invalid());
    }
    let name = path
        .file_name()
        .and_then(|n| n.to_str())
        .ok_or_else(Fault::invalid)?;
    if op == "attachment.relink" {
        let key = string(&a["ref"])?;
        if !references(&row, &fields(s)?)?.contains(key) {
            return Err(denied());
        }
        let file = s.get(key)?;
        if file["kind"] != "file" || file["mode"] != "link" || !file["location"].is_string() {
            return Err(Fault::invalid());
        }
        let mut updated = file.clone();
        updated["location"] = json!(fresh(s)?);
        updated["name"] = json!(name);
        return Ok(
            json!({"before":[file],"after":[updated],"affected":[id,key],"linkedProjects":consumers(s,key)?,"result":{"ref":key,"name":name,"mode":"link"}}),
        );
    }
    let mode = string(&a["mode"])?;
    if !matches!(mode, "link" | "managed") {
        return Err(Fault::invalid());
    }
    let project = if row["kind"] == "project" {
        &row["id"]
    } else {
        &row["project"]
    };
    let key = fresh(s)?;
    if next["files"].is_null() {
        next["files"] = json!([]);
    }
    next["files"]
        .as_array_mut()
        .ok_or_else(Fault::storage)?
        .push(json!(key));
    let mut file = json!({"kind":"file","id":key,"name":name,"mode":mode,"project":project});
    if mode == "link" {
        file["location"] = json!(fresh(s)?);
    }
    Ok(
        json!({"before":[row],"after":[next],"newFile":file,"affected":[id,key],"result":{"ref":key,"name":name,"mode":mode}}),
    )
}

/// A verified snapshot of managed IDs and paths for the trusted backup host.
/// Hold the same database transaction through snapshotting and reading bytes.
pub fn managed_index(s: &Store) -> Result<Vec<(String, PathBuf)>, Fault> {
    let mut out = Vec::new();
    for raw in
        s.db.prepare("SELECT data FROM objects WHERE data->>'kind'='file' ORDER BY id")?
            .query_map([], |r| r.get::<_, String>(0))?
    {
        let file: Value = serde_json::from_str(&raw?).map_err(|_| Fault::storage())?;
        if file["mode"] == "link" || file["external"] == true || file["managed"] == false {
            continue;
        }
        if trash::managed_identity(s, &file)?.is_none() {
            return Err(trash::unverified());
        }
        let id = string(&file["id"])?;
        out.push((id.to_owned(), s.root.join("attachments").join(id)));
    }
    Ok(out)
}

/// Run only on a verified private restore or migration copy. Never follow the
/// exporting computer's managed paths. Every file must exist under this store.
pub fn rebind_managed(s: &mut Store) -> Result<(), Fault> {
    let fields = fields(s)?;
    let mut files = Vec::new();
    let mut refs = Refs::new();
    let mut known = Refs::new();
    let mut q = s.db.prepare("SELECT data FROM objects")?;
    for raw in q.query_map([], |r| r.get::<_, String>(0))? {
        let mut row: Value = serde_json::from_str(&raw?).map_err(|_| Fault::storage())?;
        refs.extend(references(&row, &fields)?);
        if row["kind"] != "file" {
            continue;
        }
        let id = string(&row["id"])?.to_owned();
        known.insert(id.clone());
        if row["mode"] == "link" {
            if !s
                .db
                .prepare("SELECT 1 FROM link_locations WHERE token=? AND file_id=?")?
                .exists(params![string(&row["location"])?, id])?
            {
                return Err(trash::unverified());
            }
            continue;
        }
        if row["external"] == true || row["managed"] == false {
            continue;
        }
        let identity = trash::inspect(s, &id, None)?.ok_or_else(trash::unverified)?;
        if row.get("path").is_some() {
            row["path"] = json!(s.root.join("attachments").join(&id));
        }
        row["mode"] = json!("managed");
        row["identity"] = json!(identity);
        files.push((id, row));
    }
    drop(q);
    if !refs.is_subset(&known) {
        return Err(trash::unverified());
    }
    let tx = s.db.transaction()?;
    for (id, file) in files {
        tx.execute(
            "UPDATE objects SET data=? WHERE id=?",
            params![file.to_string(), id],
        )?;
    }
    tx.commit()?;
    managed_index(s)?;
    Ok(())
}

// On any write or receipt failure discard only the exact newly-created file.
// The original is never a cleanup target, even inside the attachments folder.
pub(crate) struct PendingCopy<'a> {
    store: &'a Store,
    id: String,
    identity: String,
    pub committed: bool,
}
impl Drop for PendingCopy<'_> {
    fn drop(&mut self) {
        if !self.committed {
            let _ = trash::inspect(self.store, &self.id, Some(&self.identity));
        }
    }
}

fn verify(src: &mut fs::File, dst: &mut fs::File) -> io::Result<()> {
    io::copy(src, dst)?;
    dst.sync_all()?;
    src.rewind()?;
    dst.rewind()?;
    let (mut a, mut b) = ([0; 16384], [0; 16384]);
    loop {
        let n = src.read(&mut a)?;
        dst.read_exact(&mut b[..n])?;
        if a[..n] != b[..n] || (n == 0 && dst.read(&mut b)? != 0) {
            return Err(io::ErrorKind::InvalidData.into());
        }
        if n == 0 {
            return Ok(());
        }
    }
}

#[cfg(all(test, windows))]
#[test]
fn failed_identity_removes_only_new_copy() {
    let tmp = tempfile::tempdir().unwrap();
    let s = Store::open(tmp.path()).unwrap();
    let src = s.root.join("source");
    fs::write(&src, b"original").unwrap();
    let target = s.root.join("attachments").join("new");
    let mut attempted = false;
    assert!(
        copy(&s, &src, "new", |_| {
            attempted = true;
            Err(trash::unverified())
        })
        .is_err()
    );
    assert!(attempted);
    assert!(!target.try_exists().unwrap());
    fs::write(&target, b"existing").unwrap();
    assert!(copy(&s, &src, "new", |_| panic!("existing file opened")).is_err());
    assert_eq!(fs::read(target).unwrap(), b"existing");
    assert_eq!(fs::read(src).unwrap(), b"original");
}

fn copy<'a>(
    s: &'a Store,
    src: &Path,
    id: &str,
    identify: impl FnOnce(&fs::File) -> Result<String, Fault>,
) -> Result<PendingCopy<'a>, Fault> {
    let dir = s.root.join("attachments");
    let err = |_| trash::unverified();
    fs::create_dir_all(&dir).map_err(err)?;
    if dir.canonicalize().map_err(err)? != dir || !fs::symlink_metadata(&dir).map_err(err)?.is_dir()
    {
        return Err(trash::unverified());
    }
    let mut source = fs::File::open(src).map_err(err)?;
    let mut options = fs::OpenOptions::new();
    options.read(true).write(true).create_new(true);
    #[cfg(windows)]
    {
        use std::os::windows::fs::OpenOptionsExt;
        use windows_sys::Win32::Storage::FileSystem::{
            DELETE, FILE_GENERIC_READ, FILE_GENERIC_WRITE, FILE_SHARE_READ,
        };
        options
            .access_mode(FILE_GENERIC_READ | FILE_GENERIC_WRITE | DELETE)
            .share_mode(FILE_SHARE_READ);
    }
    let mut target = options.open(dir.join(id)).map_err(err)?;
    let identity = match identify(&target) {
        Ok(identity) => identity,
        Err(error) => {
            // create_new proves ownership of this handle. Never reopen by name here.
            #[cfg(windows)]
            trash::delete_on_close(&target)?;
            return Err(error);
        }
    };
    let result = verify(&mut source, &mut target);
    drop(target);
    let pending = PendingCopy {
        store: s,
        id: id.to_owned(),
        identity,
        committed: false,
    };
    result.map_err(err)?;
    if trash::inspect(s, id, None)?.as_ref() != Some(&pending.identity) {
        return Err(trash::unverified());
    }
    Ok(pending)
}

// Called within C4 after authorization, revision and replay checks. No user
// path enters a draft, event, public file object or command response.
pub(crate) fn prepare<'a>(
    s: &'a Store,
    c: &Context,
    req: &Value,
    d: &mut Value,
) -> Result<Option<PendingCopy<'a>>, Fault> {
    if !matches!(
        req["op"].as_str(),
        Some("attachment.add" | "attachment.relink")
    ) {
        return Ok(None);
    }
    commit::check_impact(c, d)?;
    let path = Path::new(string(&req["args"]["path"])?);
    if !path.is_file() {
        return Err(Fault::invalid());
    }
    let added = d
        .as_object_mut()
        .ok_or_else(Fault::storage)?
        .remove("newFile");
    let create = added.is_some();
    let mut file = added.unwrap_or_else(|| d["after"][0].clone());
    let id = string(&file["id"])?.to_owned();
    let mut pending = None;
    if file["mode"] == "managed" {
        let guard = copy(s, path, &id, trash::file_identity)?;
        file["identity"] = json!(guard.identity);
        pending = Some(guard);
    } else {
        // Do not alias a managed asset or a queued cleanup as an external link.
        let resolved = path.canonicalize().map_err(|_| Fault::invalid())?;
        if resolved.parent() == Some(s.root.join("attachments").as_path()) {
            let name = resolved
                .file_name()
                .and_then(|n| n.to_str())
                .ok_or_else(Fault::invalid)?;
            if s.db.query_row("SELECT EXISTS(SELECT 1 FROM objects WHERE data->>'kind'='file' AND id=? COLLATE NOCASE)",[name],|r|r.get::<_,bool>(0))?
                || (trash::cleanup_pending(s)? && s.db.query_row("SELECT EXISTS(SELECT 1 FROM pending_cleanup WHERE id=? COLLATE NOCASE)",[name],|r|r.get::<_,bool>(0))?){
                return Err(Fault::invalid());
            }
        }
    }
    if create {
        // Lifetime belongs to all surviving references (including undo), not
        // to the first row that attached the file.
        s.db.execute(
            "INSERT INTO objects(id,data) VALUES(?,?)",
            params![id, file.to_string()],
        )?;
    }
    if file["mode"] == "link" {
        s.db.execute(
            "INSERT INTO link_locations(token,file_id,path) VALUES(?,?,?)",
            params![file["location"].as_str(), id, path.to_str()],
        )?;
    }
    Ok(pending)
}

// Detached documents, archived records, templates and still reversible changes
// count as owners. Retiring events must not keep the purged payload alive.
fn retained(row: &Value, defs: &Refs) -> Result<Refs, Fault> {
    let mut out = references(row, defs)?;
    for k in ["unmapped", "unmappedHistory"] {
        content::visit(&row[k], &mut |v| {
            if let Some(id) = v.as_str() {
                out.insert(id.to_owned());
            }
            Ok(())
        })?;
    }
    Ok(out)
}
fn consumers(s: &Store, key: &str) -> Result<Refs, Fault> {
    let mut projects = Refs::new();
    let defs = fields(s)?;
    let mut stmt = s.db.prepare(
        "SELECT data FROM objects WHERE data->>'kind' IN ('stage','task','project','milestone')",
    )?;
    for raw in stmt.query_map([], |r| r.get::<_, String>(0))? {
        let row: Value = serde_json::from_str(&raw?).map_err(|_| Fault::storage())?;
        if retained(&row, &defs)?.contains(key) {
            let owner = if row["kind"] == "project" {
                &row["id"]
            } else {
                &row["project"]
            };
            projects.insert(string(owner)?.to_owned());
        }
    }
    Ok(projects)
}

// Bind detached file identities to history confirmation, including legacy files.
pub(crate) fn clear_plan(s: &Store) -> Result<Value, Fault> {
    let (_, live) = ownership(s, &[])?;
    let mut plan = json!({});
    let mut stmt = s.db.prepare(
        "SELECT data FROM objects WHERE data->>'kind'='file' AND
        (data->>'identity' IS NOT NULL OR data->>'location' IS NOT NULL OR id IN
        (SELECT data->>'$.draft.result.ref' FROM events WHERE data->>'op'='attachment.remove'))",
    )?;
    for raw in stmt.query_map([], |r| r.get::<_, String>(0))? {
        let file: Value = serde_json::from_str(&raw?).map_err(|_| Fault::storage())?;
        let id = string(&file["id"])?;
        if !live.contains(id) {
            plan[id] = json!(trash::managed_identity(s, &file)?);
        }
    }
    Ok(plan)
}

pub(crate) fn ownership(s: &Store, branch: &[Value]) -> Result<(Refs, Refs), Fault> {
    let defs = fields(s)?;
    let mut candidates = Refs::new();
    let mut live = Refs::new();
    let removed: Refs = branch
        .iter()
        .filter_map(Value::as_str)
        .map(String::from)
        .collect();
    let mut stmt = s.db.prepare(
        "SELECT data FROM objects WHERE data->>'kind' IN ('stage','task','project','milestone')",
    )?;
    for raw in stmt.query_map([], |r| r.get::<_, String>(0))? {
        let row: Value = serde_json::from_str(&raw?).map_err(|_| Fault::storage())?;
        if removed.contains(string(&row["id"])?) {
            candidates.extend(references(&row, &defs)?);
        } else {
            live.extend(retained(&row, &defs)?);
        }
    }
    let mut stmt =
        s.db.prepare("SELECT value FROM templates,json_each(data,'$.inventory.attachments')")?;
    for id in stmt.query_map([], |r| r.get::<_, String>(0))? {
        live.insert(id?);
    }
    if !branch.is_empty() {
        // Walk backwards so a later type conversion cannot turn plain text
        // into an old attachment, or orphan the bytes needed to undo it.
        let mut historical = defs;
        let mut stmt = s.db.prepare(
            "SELECT data->'draft' FROM events
            WHERE data->'$.draft.before' IS NOT NULL AND data->>'$.draft.irreversible' IS NOT 1
            ORDER BY revision DESC",
        )?;
        for raw in stmt.query_map([], |r| r.get::<_, String>(0))? {
            let d: Value = serde_json::from_str(&raw?).map_err(|_| Fault::storage())?;
            let retiring = d["affected"].as_array().is_some_and(|ids| {
                ids.iter()
                    .any(|v| v.as_str().is_some_and(|id| removed.contains(id)))
            });
            for key in ["after", "before"] {
                if key == "before" {
                    for delta in crate::fields::deltas(&d) {
                        if let Some(id) = delta["after"]["id"].as_str() {
                            historical.remove(id);
                        }
                        if delta["before"]["type"] == "attachment" {
                            historical.insert(string(&delta["before"]["id"])?.to_owned());
                        }
                    }
                }
                for row in d[key].as_array().into_iter().flatten() {
                    if retiring {
                        if removed.contains(string(&row["id"])?) {
                            candidates.extend(references(row, &historical)?);
                        }
                    } else {
                        live.extend(retained(row, &historical)?);
                    }
                }
                if !retiring {
                    for id in d["templateDelta"][key]["inventory"]["attachments"]
                        .as_array()
                        .into_iter()
                        .flatten()
                    {
                        live.insert(string(id)?.to_owned());
                    }
                }
            }
        }
    }
    candidates.retain(|id| !live.contains(id));
    Ok((candidates, live))
}
