use crate::{Context, Fault, Store, commit, tree};
use rusqlite::params;
use serde_json::{Value, json};
use std::{collections::BTreeSet, fs, path::PathBuf};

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
    let mut files = BTreeSet::new();
    for node in &before {
        if node["deleted"] != true
            || (before[0]["kind"] != "project"
                && node["trashRoot"].as_str().is_some_and(|r| r != id))
        {
            return Err(conflict());
        }
        remove.push(node["id"].clone());
        if let Some(refs) = node["files"].as_array() {
            files.extend(refs.iter().filter_map(Value::as_str).map(String::from));
        }
    }
    let mut assets = Vec::new();
    let branch = json!(remove).to_string();
    for file in files {
        if s.db.query_row(
            "SELECT EXISTS(SELECT 1 FROM objects o,json_each(o.data,'$.files') f
WHERE f.value=? AND o.id NOT IN (SELECT value FROM json_each(?)))",
            params![file, branch],
            |r| r.get::<_, bool>(0),
        )? {
            continue;
        }
        let record = match s.get(&file) {
            Ok(n) => n,
            Err(e) if e.code == "NOT_FOUND" => continue,
            Err(e) => return Err(e),
        };
        if record["kind"] != "file" {
            continue;
        }
        if managed_path(s, &record).is_some() {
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
        json!({"before":before,"after":after,"affected":affected,"remove":remove,"assets":assets,"irreversible":true,"result":{"id":id,"purged":remove.len()}}),
    )
}

// File IDs, never caller paths, determine the only eligible on-disk location.
fn valid_asset_id(id: &str) -> bool {
    !id.is_empty()
        && id
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
}

fn managed_path(s: &Store, file: &Value) -> Option<PathBuf> {
    let id = file["id"].as_str()?;
    if !valid_asset_id(id)
        || file["managed"] == false
        || file["external"] == true
        || !matches!(file["mode"].as_str(), None | Some("managed"))
    {
        return None;
    }
    let dir = s.root.join("attachments");
    let path = dir.join(id);
    let stored = std::path::Path::new(file["path"].as_str()?);
    if stored.file_name() != path.file_name()
        || stored.parent()?.canonicalize().ok()? != dir
        || dir.canonicalize().ok()? != dir
        || path.canonicalize().ok()? != path
        || !fs::symlink_metadata(&path).ok()?.is_file()
    {
        return None;
    }
    Some(path)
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
    let scope = json!([id, d["affected"], d["assets"], c.projects, c.scopes]).to_string();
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
    s.db.execute_batch("CREATE TABLE IF NOT EXISTS pending_cleanup(id TEXT PRIMARY KEY) STRICT")?;
    s.db.execute(
        "INSERT OR IGNORE INTO pending_cleanup SELECT value FROM json_each(?)",
        [d["assets"].to_string()],
    )?;
    d["before"] = json!([]);
    d["after"] = json!([]);
    Ok(())
}

// Never remove bytes before the receipt commits. Retry blocked files on reopen.
pub(crate) fn cleanup(s: &Store) -> Result<(), Fault> {
    if !s.db.query_row(
        "SELECT EXISTS(SELECT 1 FROM sqlite_master WHERE name='pending_cleanup')",
        [],
        |r| r.get::<_, bool>(0),
    )? {
        return Ok(());
    }
    let tx = rusqlite::Transaction::new_unchecked(&s.db, rusqlite::TransactionBehavior::Immediate)?;
    let ids = tx
        .prepare("SELECT id FROM pending_cleanup")?
        .query_map([], |r| r.get::<_, String>(0))?
        .collect::<Result<Vec<_>, _>>()?;
    let mut failed = false;
    for id in ids {
        if !valid_asset_id(&id) {
            return Err(Fault::storage());
        }
        let referenced=tx.query_row("SELECT EXISTS(SELECT 1 FROM objects WHERE id=?1 COLLATE NOCASE OR EXISTS(SELECT 1 FROM json_each(data,'$.files') WHERE value=?1 COLLATE NOCASE))",[&id],|r|r.get::<_,bool>(0))?;
        if !referenced {
            let path = s.root.join("attachments").join(&id);
            let file = json!({"id":id,"path":path});
            if let Some(path) = managed_path(s, &file) {
                if fs::remove_file(path).is_err() {
                    failed = true;
                    continue;
                }
            } else if path.try_exists().unwrap_or(true) {
                failed = true;
                continue;
            }
        }
        tx.execute("DELETE FROM pending_cleanup WHERE id=?", [&id])?;
    }
    tx.commit()?;
    if failed {
        return Err(Fault::storage());
    }
    Ok(())
}
