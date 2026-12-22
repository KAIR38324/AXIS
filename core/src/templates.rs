use crate::{Context, Fault, Store, baseline, calendar, commit, fields, links, tree};
use rusqlite::{OptionalExtension, params};
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet, HashMap};
use time::Duration;

fn text(v: &Value) -> Result<&str, Fault> {
    v.as_str()
        .filter(|x| !x.trim().is_empty())
        .ok_or_else(Fault::invalid)
}
fn fresh(s: &Store) -> Result<String, Fault> {
    Ok(s.db.query_row("SELECT lower(hex(randomblob(16)))", [], |r| r.get(0))?)
}
fn owner(row: &Value) -> &Value {
    if row["kind"] == "project" {
        &row["id"]
    } else {
        &row["project"]
    }
}
fn load(s: &Store, id: &str) -> Result<Value, Fault> {
    let data: Option<String> =
        s.db.query_row("SELECT data FROM templates WHERE id=?", [id], |r| r.get(0))
            .optional()?;
    data.map(|x| serde_json::from_str(&x).map_err(|_| Fault::storage()))
        .unwrap_or(Ok(Value::Null))
}
pub(crate) fn list(s: &Store, c: &Context) -> Result<Value, Fault> {
    let mut stmt = s.db.prepare("SELECT data FROM templates ORDER BY id")?;
    let mut items = Vec::new();
    for raw in stmt.query_map([], |row| row.get::<_, String>(0))? {
        let t: Value = serde_json::from_str(&raw?).map_err(|_| Fault::storage())?;
        if commit::require_all(c).is_err()
            && (t["project"].is_null()
                || commit::check_object(c, &json!({"projects":t["projects"]})).is_err())
        {
            continue;
        }
        let name = if let Some(label) = t.get("name") {
            label
        } else if t["kind"] == "field" {
            &t["defs"][text(&t["source"])?]["name"]
        } else {
            &t["rows"][0]["name"]
        };
        items.push(json!({"id":t["id"],"kind":t["kind"],"name":name}));
    }
    Ok(json!({"items":items}))
}

pub(crate) fn authorize(s: &Store, c: &Context, req: &Value) -> Result<(), Fault> {
    if commit::require_all(c).is_ok() {
        return Ok(());
    }
    let a = &req["args"];
    let denied = || Fault::new("FORBIDDEN", "没有访问权限");
    if req["op"] == "template.apply" {
        let tpl = load(s, text(&a["id"])?)?;
        commit::check_object(c, &json!({"projects":tpl["projects"]}))?;
        if let Some(target) = a.get("target") {
            commit::check_object(c, &s.get(text(target)?).map_err(|_| denied())?)?;
        }
    } else {
        if let Some(id) = a.get("id") {
            let saved = load(s, text(id)?)?;
            if !saved.is_null() {
                commit::check_object(c, &json!({"projects":saved["projects"]}))?;
            }
        }
        if let Some(id) = a.get("source") {
            commit::check_object(c, &s.get(text(id)?).map_err(|_| denied())?)?;
        }
        if let Some(id) = a.get("field") {
            commit::check_object(c, &fields::definition(s, text(id)?).map_err(|_| denied())?)?;
        }
    }
    Ok(())
}
pub(crate) fn stage(s: &Store, change: &Value) -> Result<(), Fault> {
    if let Some(project) = change["migrationSource"].as_str() {
        baseline::pin_legacy(s, project)?;
    }
    if let Some(delta) = change.get("templateDelta") {
        let next = &delta["after"];
        let id = text(if next.is_null() {
            &delta["before"]["id"]
        } else {
            &next["id"]
        })?;
        if load(s, id)? != delta["before"] {
            return Err(Fault::new("CONFLICT", "模板已更改"));
        }
        if next.is_null() {
            s.db.execute("DELETE FROM templates WHERE id=?", [id])?;
        } else {
            s.db.execute(
                "INSERT INTO templates VALUES(?,?)",
                params![id, next.to_string()],
            )?;
        }
    }
    Ok(())
}

// The preview and the confirmed draft must be identical, including field
// choices and linked rows. Temp storage is scoped to this connection.
pub(crate) fn preview(s: &Store, c: &Context, req: &Value, change: &Value) -> Result<Value, Fault> {
    s.db.execute_batch(
        "CREATE TEMP TABLE IF NOT EXISTS move_preview(token TEXT PRIMARY KEY, request TEXT UNIQUE)",
    )?;
    let key = json!([c.workspace, c.actor, s.revision()?, change]).to_string();
    if req["op"] == "move.commit" {
        if s.db.execute(
            "DELETE FROM move_preview WHERE token=? AND request=?",
            params![text(&req["args"]["confirm"])?, key],
        )? != 1
        {
            return Err(Fault::new("CONFLICT", "迁移内容已变化，请重新预览"));
        }
        return Ok(Value::Null);
    }
    let token: String = s.db.query_row(
        "INSERT OR REPLACE INTO move_preview VALUES(hex(randomblob(16)),?) RETURNING token",
        [key],
        |r| r.get(0),
    )?;
    let mut result = change["result"].clone();
    result["preview"] = json!(token);
    Ok(result)
}

fn subtree(s: &Store, root: Value, copy: bool) -> Result<Vec<Value>, Fault> {
    if root["deleted"] == true
        || !(matches!(root["kind"].as_str(), Some("project" | "stage" | "task"))
            || (!copy && root["kind"] == "milestone"))
    {
        return Err(Fault::invalid());
    }
    let project = text(owner(&root))?;
    let mut children: HashMap<String, Vec<Value>> = HashMap::new();
    for row in tree::nodes(s, project, None)? {
        if copy && row["deleted"] == true {
            continue;
        }
        children
            .entry(row["parent"].as_str().unwrap_or(project).to_owned())
            .or_default()
            .push(row);
    }
    let mut out = vec![root];
    let mut i = 0;
    while i < out.len() {
        if let Some(rows) = children.remove(text(&out[i]["id"])?) {
            out.extend(rows)
        }
        i += 1;
    }
    Ok(out)
}
fn definitions(s: &Store, p: &Value) -> Result<Vec<Value>, Fault> {
    let mut stmt =
        s.db.prepare("SELECT data FROM field_defs WHERE data->>'project'=? ORDER BY id")?;
    stmt.query_map([text(p)?], |r| r.get::<_, String>(0))?
        .map(|r| serde_json::from_str(&r?).map_err(|_| Fault::storage()))
        .collect()
}
fn remap(
    s: &Store,
    a: &Value,
    rows: &mut [Value],
    from: &Value,
    to: &Value,
) -> Result<(Value, BTreeSet<String>), Fault> {
    let defs = definitions(s, from)?;
    let targets = definitions(s, to)?;
    let mut mapping = a.get("mapping").cloned().unwrap_or(json!({}));
    let mut used = BTreeSet::new();
    for (id, target) in mapping.as_object().ok_or_else(Fault::invalid)? {
        let d = defs
            .iter()
            .find(|v| v["id"] == *id)
            .ok_or_else(Fault::invalid)?;
        if !target.is_null()
            && (!used.insert(text(target)?.to_owned())
                || !targets
                    .iter()
                    .any(|t| t["id"] == *target && t["type"] == d["type"] && t["archived"] != true))
        {
            return Err(Fault::invalid());
        }
    }
    let mut unmapped = BTreeSet::new();
    for d in defs {
        let id = text(&d["id"])?;
        if !rows.iter().any(|row| row["values"].get(id).is_some()) {
            continue;
        }
        if mapping.get(id).is_none() {
            let mut matches = targets.iter().filter(|t| {
                t["name"] == d["name"]
                    && t["type"] == d["type"]
                    && t["options"] == d["options"]
                    && t["archived"] != true
            });
            mapping[id] = if let Some(t) = matches.next()
                && matches.next().is_none()
                && used.insert(text(&t["id"])?.to_owned())
            {
                t["id"].clone()
            } else {
                Value::Null
            };
        }
        let target = targets.iter().find(|t| t["id"] == mapping[id]);
        for row in rows.iter_mut() {
            if let Some(v) = row["values"]
                .as_object_mut()
                .and_then(|values| values.remove(id))
            {
                if let Some(t) = target {
                    if !fields::valid(t, &v) {
                        return Err(Fault::invalid());
                    }
                    row["values"][text(&t["id"])?] = v;
                } else {
                    unmapped.insert(id.to_owned());
                    let project = text(from)?;
                    // A present null is a deliberate clear, also worth retaining.
                    if let Some(previous) = row["unmapped"][project].get(id).cloned() {
                        let history = &mut row["unmappedHistory"][project][id];
                        if history.is_null() {
                            *history = json!([]);
                        }
                        history
                            .as_array_mut()
                            .ok_or_else(Fault::storage)?
                            .push(previous);
                    }
                    row["unmapped"][project][id] = v;
                }
            }
        }
    }
    Ok((mapping, unmapped))
}

fn migrate(s: &Store, a: &Value) -> Result<Value, Fault> {
    let mut placement = a.clone();
    if let Some(t) = a.get("target") {
        if a.get("parent").is_some() {
            return Err(Fault::invalid());
        }
        placement["parent"] = t.clone();
    }
    let change = tree::move_node(s, &placement, true)?;
    let from = &change["before"][0]["project"];
    let to = &change["after"][0]["project"];
    let old = subtree(s, change["before"][0].clone(), false)?;
    let mut rows = old.clone();
    rows[0] = change["after"][0].clone();
    let mut ids = BTreeSet::new();
    let mut bases = json!({});
    let mut query =
        s.db.prepare("SELECT baseline FROM snapshots WHERE object_id=? ORDER BY baseline")?;
    for row in &mut rows {
        row["project"] = to.clone();
        let id = text(&row["id"])?;
        ids.insert(id.to_owned());
        let mut names = Vec::new();
        for name in query.query_map([id], |r| r.get::<_, String>(0))? {
            let name = name?;
            if baseline::owner(s, &name)?.as_deref() == Some(text(from)?) {
                names.push(name)
            }
        }
        if !names.is_empty() {
            bases[id] = json!(names)
        }
    }
    let (mapping, unmapped) = remap(s, a, &mut rows, from, to)?;
    let mut before = old;
    before.extend_from_slice(&change["before"].as_array().unwrap()[1..]);
    rows.extend_from_slice(&change["after"].as_array().unwrap()[1..]);
    let affected: Vec<_> = rows.iter().map(|r| &r["id"]).collect();
    let mut draft = links::refresh(
        s,
        json!({"before":before,"after":rows,"affected":affected,"migrationSource":from}),
    )?;
    let mut bindings = BTreeSet::new();
    let mut projects = BTreeSet::new();
    let mut stmt = s.db.prepare(
        "SELECT data FROM objects WHERE data->>'kind'='milestone' AND data->>'bind' IS NOT NULL",
    )?;
    for raw in stmt.query_map([], |r| r.get::<_, String>(0))? {
        let m: Value = serde_json::from_str(&raw?).map_err(|_| Fault::storage())?;
        let bind = text(&m["bind"])?;
        if ids.contains(bind)
            || ids.contains(text(&m["id"])?)
            || draft["affected"].as_array().unwrap().contains(&m["id"])
        {
            projects.insert(text(&m["project"])?.to_owned());
            if let Ok(target) = s.get(bind) {
                projects.insert(text(owner(&target))?.to_owned());
            }
            bindings.insert(text(&m["id"])?.to_owned());
        }
    }
    draft["linkedProjects"] = json!(projects);
    draft["result"] = json!({"id":a["id"],"sourceProject":from,"targetProject":to,"parent":rows[0]["parent"],"index":rows[0]["order"],"ids":ids,"mapping":mapping,"unmapped":unmapped,"baseline":bases,"bindings":bindings});
    Ok(draft)
}

// Snapshot only reusable planning data. In particular, blocks are plan
// slots by day; document.blocks are F4 content, never the progress log.
fn skeleton(s: &Store, source: &Value, defs: &mut BTreeMap<String, Value>) -> Result<Value, Fault> {
    let mut row = json!({});
    for key in [
        "id",
        "kind",
        "name",
        "parent",
        "order",
        "icon",
        "priority",
        "tags",
        "owner",
        "manualColor",
        "minutes",
        "start",
        "end",
        "parentRange",
        "manual",
        "blocks",
        "bind",
        "edge",
        "pending",
        "dependencies",
        "files",
        "document",
    ] {
        if let Some(v) = source.get(key) {
            row[key] = v.clone();
        }
    }
    if let Some(values) = source["values"].as_object() {
        for (id, v) in values {
            if !defs.contains_key(id) {
                defs.insert(id.clone(), fields::definition(s, id)?);
            }
            let def = &defs[id];
            if def["type"] != "checkbox" && def["archived"] != true {
                row["values"][id] = v.clone();
            }
        }
    }
    if let Some(doc) = row.get_mut("document") {
        reset_checks(doc);
    }
    Ok(row)
}
fn reset_checks(v: &mut Value) {
    match v {
        Value::Object(obj) => {
            if let Some(x) = obj.get_mut("checked") {
                *x = json!(false)
            }
            obj.values_mut().for_each(reset_checks);
        }
        Value::Array(arr) => arr.iter_mut().for_each(reset_checks),
        _ => (),
    }
}

// A shared traversal keeps the inventory and the opt-in copier consistent.
#[derive(Default)]
struct References {
    external: BTreeSet<String>,
    attachments: BTreeSet<String>,
    include_external: bool,
    include_attachments: bool,
}
impl References {
    fn external(&mut self, id: &Value) -> bool {
        if let Some(s) = id.as_str() {
            self.external.insert(s.to_owned());
        }
        self.include_external
    }
    fn file(&mut self, id: &Value) -> bool {
        if let Some(s) = id.as_str() {
            self.attachments.insert(s.to_owned());
        }
        self.include_attachments
    }
    fn target(&mut self, id: &mut Value, ids: &Value) -> bool {
        if let Some(new) = id.as_str().and_then(|k| ids.get(k)) {
            *id = new.clone();
            true
        } else {
            self.external(id)
        }
    }
    fn content(&mut self, v: &mut Value, ids: &Value) -> bool {
        let keep = match v["type"].as_str() {
            Some("mention") => self.target(&mut v["target"], ids),
            Some("link") => self.external(&v["url"]),
            Some("attachment") => self.file(&v["target"]),
            _ => true,
        };
        if !keep {
            return false;
        }
        if let Some(obj) = v.as_object_mut() {
            obj.retain(|_, child| self.content(child, ids));
        } else if let Some(arr) = v.as_array_mut() {
            arr.retain_mut(|child| self.content(child, ids));
        }
        true
    }
    fn rewrite(&mut self, row: &mut Value, ids: &Value, defs: &BTreeMap<String, Value>) {
        let obj = row.as_object_mut().unwrap();
        if let Some(id) = obj.get_mut("bind")
            && !self.target(id, ids)
        {
            for k in ["bind", "edge", "pending"] {
                obj.remove(k);
            }
        }
        if let Some(doc) = obj.get_mut("document") {
            self.content(doc, ids);
        }
        if let Some(files) = obj.get_mut("files").and_then(Value::as_array_mut) {
            files.retain(|id| self.file(id));
            if files.is_empty() {
                obj.remove("files");
            }
        }
        if let Some(deps) = obj.get_mut("dependencies").and_then(Value::as_array_mut) {
            deps.retain_mut(|id| self.target(id, ids));
            if deps.is_empty() {
                obj.remove("dependencies");
            }
        }
        if let Some(values) = obj.get_mut("values").and_then(Value::as_object_mut) {
            values.retain(|key, v| {
                v.is_null()
                    || match defs[key]["type"].as_str() {
                        Some("attachment") => self.file(v),
                        Some("link") => self.external(&v["url"]),
                        _ => true,
                    }
            });
        }
    }
}
fn save(s: &Store, a: &Value) -> Result<Value, Fault> {
    let id = match a.get("id") {
        Some(v) => text(v)?.to_owned(),
        None => fresh(s)?,
    };
    if !load(s, &id)?.is_null() {
        return Err(Fault::new("CONFLICT", "模板标识已存在"));
    }
    let mut defs = BTreeMap::new();
    let mut rows = vec![];
    let mut ids = json!({});
    let (project, kind, source) = match (a.get("source"), a.get("field")) {
        (Some(id), None) => {
            let root = s.get(text(id)?)?;
            let project = owner(&root).clone();
            let kind = root["kind"].clone();
            if kind == "project" {
                for d in definitions(s, &project)? {
                    if d["archived"] != true {
                        defs.insert(text(&d["id"])?.to_owned(), d);
                    }
                }
            }
            for row in subtree(s, root, true)? {
                ids[text(&row["id"])?] = row["id"].clone();
                rows.push(skeleton(s, &row, &mut defs)?);
            }
            (project, kind, id)
        }
        (None, Some(id)) => {
            let d = fields::definition(s, text(id)?)?;
            if d["archived"] == true {
                return Err(Fault::invalid());
            }
            let project = d["project"].clone();
            defs.insert(text(id)?.to_owned(), d);
            (project, json!("field"), id)
        }
        _ => return Err(Fault::invalid()),
    };
    let mut refs = References {
        include_external: true,
        include_attachments: true,
        ..References::default()
    };
    for row in &mut rows {
        refs.rewrite(row, &ids, &defs);
    }
    let mut linked = BTreeSet::new();
    if let Some(p) = project.as_str() {
        linked.insert(p.to_owned());
    }
    for k in refs.external.iter().chain(&refs.attachments) {
        if let Ok(r) = s.get(k)
            && let Some(p) = owner(&r).as_str()
        {
            linked.insert(p.to_owned());
        }
    }
    let result =
        json!({"id":id,"kind":kind,"external":refs.external,"attachments":refs.attachments});
    if a.get("project").is_some_and(|p| p != &project) {
        return Err(Fault::parameter("project", "模板所属项目须与来源一致"));
    }
    let mut tpl = json!({"id":id,"kind":kind,"source":source,"project":project,"rows":rows,"defs":defs,"projects":linked,"inventory":result});
    if let Some(name) = a.get("name") {
        tpl["name"] = json!(text(name)?);
    }
    Ok(
        json!({"before":[],"after":[],"affected":[id],"templateDelta":{"before":null,"after":tpl},"linkedProjects":linked,"result":result}),
    )
}

fn shift_dates(rows: &mut [Value], start: &Value) -> Result<(), Fault> {
    let start = calendar::date(start)?;
    let mut first = None;
    for row in rows.iter() {
        for d in [&row["start"], &row["end"], &row["parentRange"][0]]
            .into_iter()
            .filter(|v| !v.is_null())
        {
            first = Some(calendar::date(d)?.min(first.unwrap_or(time::Date::MAX)));
        }
        for key in ["manual", "blocks"] {
            if let Some(plan) = row[key].as_object() {
                for d in plan.keys() {
                    first = Some(calendar::date(&json!(d))?.min(first.unwrap_or(time::Date::MAX)));
                }
            }
        }
    }
    let delta: Duration = start - first.unwrap_or(start);
    let shift = |v: &Value| -> Result<String, Fault> {
        Ok(calendar::date(v)?
            .checked_add(delta)
            .ok_or_else(Fault::invalid)?
            .to_string())
    };
    for row in rows {
        for key in ["start", "end"] {
            if !row[key].is_null() {
                row[key] = json!(shift(&row[key])?)
            }
        }
        if let Some(range) = row.get_mut("parentRange").and_then(Value::as_array_mut) {
            for d in range {
                *d = json!(shift(d)?);
            }
        }
        for key in ["manual", "blocks"] {
            if let Some(plan) = row.get_mut(key).and_then(Value::as_object_mut) {
                for (day, v) in std::mem::take(plan) {
                    plan.insert(shift(&json!(day))?, v);
                }
            }
        }
    }
    Ok(())
}

fn apply(s: &Store, a: &Value) -> Result<Value, Fault> {
    let tpl = load(s, text(&a["id"])?)?;
    if tpl.is_null() {
        return Err(Fault::new("NOT_FOUND", "模板不存在"));
    }
    if a["preview"] == true {
        return Ok(json!({"skip":true,"linkedProjects":tpl["projects"],"result":tpl["inventory"]}));
    }
    let mut linked: BTreeSet<String> =
        serde_json::from_value(tpl["projects"].clone()).map_err(|_| Fault::storage())?;
    let mut refs = References {
        include_external: a["includeExternal"] == true,
        include_attachments: a["includeAttachments"] == true,
        ..References::default()
    };
    let mut rows: Vec<Value> =
        serde_json::from_value(tpl["rows"].clone()).map_err(|_| Fault::storage())?;
    let mut ids = json!({});
    for row in &rows {
        ids[text(&row["id"])?] = json!(fresh(s)?);
    }
    let source = text(&tpl["source"])?;
    let field = tpl["kind"] == "field";
    let project = if tpl["kind"] == "project" {
        if a.get("target").is_some() {
            return Err(Fault::invalid());
        }
        ids[source].clone()
    } else {
        let target = s.get(text(&a["target"])?)?;
        if target["deleted"] == true || (field && target["kind"] != "project") {
            return Err(Fault::invalid());
        }
        owner(&target).clone()
    };
    let defs: BTreeMap<String, Value> =
        serde_json::from_value(tpl["defs"].clone()).map_err(|_| Fault::storage())?;
    let mut fields = json!({});
    let mut deltas = Vec::new();
    for (key, original) in &defs {
        if !field && original["project"].is_null() {
            let d = fields::definition(s, key)?;
            if d["type"] != original["type"] || d["archived"] == true {
                return Err(Fault::new("CONFLICT", "全局字段已变化"));
            }
            continue;
        }
        let mut d = original.clone();
        if field
            && key == source
            && let Some(name) = a.get("name")
        {
            d["name"] = json!(text(name)?);
        }
        d["id"] = json!(fresh(s)?);
        d["project"] = project.clone();
        fields[key] = d["id"].clone();
        deltas.push(json!({"before":null,"after":d}));
    }
    if let Some(start) = a.get("start") {
        shift_dates(&mut rows, start)?;
    }
    let mut before = vec![];
    let mut extra = vec![];
    for row in &mut rows {
        let old = text(&row["id"])?.to_owned();
        if old == source
            && let Some(name) = a.get("name")
        {
            row["name"] = json!(text(name)?);
        }
        row["id"] = ids[&old].clone();
        if row["kind"] != "project" {
            if old == source {
                tree::place(s, row, &json!({"parent":a["target"]}))?;
                row.as_object_mut().unwrap().remove("order");
                if row["kind"] == "task" {
                    tree::promote_parent(s, row, &mut before, &mut extra)?;
                }
            } else {
                let parent = row["parent"].as_str().unwrap_or(source);
                row["parent"] = ids[parent].clone();
                row["project"] = project.clone();
            }
        }
        refs.rewrite(row, &ids, &defs);
        if let Some(values) = row.get_mut("values").and_then(Value::as_object_mut) {
            for (id, value) in std::mem::take(values) {
                let key = fields[&id].as_str().unwrap_or(&id);
                if key == id && !fields::valid(&fields::definition(s, key)?, &value) {
                    return Err(Fault::invalid());
                }
                values.insert(key.to_owned(), value);
            }
        }
    }
    for id in refs
        .external
        .iter()
        .filter(|_| refs.include_external)
        .chain(refs.attachments.iter().filter(|_| refs.include_attachments))
    {
        if let Ok(target) = s.get(id)
            && let Some(p) = owner(&target).as_str()
        {
            linked.insert(p.to_owned());
        }
    }
    rows.extend(extra);
    let new_id = if field { &fields[source] } else { &ids[source] };
    let affected: Vec<_> = rows
        .iter()
        .map(|r| &r["id"])
        .chain(deltas.iter().map(|d| &d["after"]["id"]))
        .collect();
    let result = json!({"newId":new_id,"ids":ids,"fields":fields,"copiedActualMin":0,"external":refs.external,"attachments":refs.attachments});
    links::refresh(
        s,
        json!({"before":before,"after":rows,"affected":affected,"linkedProjects":linked,"fieldDeltas":deltas,"result":result}),
    )
}

pub fn templates(s: &Store, req: &Value) -> Result<Value, Fault> {
    let a = &req["args"];
    match text(&req["op"])? {
        "move.preview" | "move.commit" => migrate(s, a),
        "template.save" => save(s, a),
        "template.apply" => apply(s, a),
        _ => Err(Fault::invalid()),
    }
}
