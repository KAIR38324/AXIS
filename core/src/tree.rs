use crate::{Fault, Store};
use serde_json::{Value, json};
use std::collections::{HashMap, HashSet};

fn string(v: &Value) -> Result<&str, Fault> {
    v.as_str()
        .filter(|x| !x.trim().is_empty())
        .ok_or_else(Fault::invalid)
}
fn cycle() -> Fault {
    Fault::new("CYCLE", "不能移入自身或后代")
}

fn draft(before: Vec<Value>, after: Vec<Value>, result: &Value) -> Value {
    let ids: Vec<_> = after.iter().map(|o| &o["id"]).collect();
    json!({"before":before,"after":after,"affected":ids,"result":result})
}

// Legacy roots have only a project. Count task ancestors without recursive calls.
fn ancestors(s: &Store, mut node: Value, forbidden: Option<&str>) -> Result<usize, Fault> {
    let mut seen = HashSet::new();
    let mut depth = 0;
    loop {
        let id = string(&node["id"])?;
        if Some(id) == forbidden || !seen.insert(id.to_owned()) {
            return Err(cycle());
        }
        depth += usize::from(node["kind"] == "task");
        let Some(parent) = node["parent"].as_str() else {
            return Ok(depth);
        };
        node = s.get(parent)?;
    }
}

fn add_projects(
    s: &Store,
    values: &Value,
    out: &mut Vec<String>,
    seen: &mut HashSet<String>,
) -> Result<(), Fault> {
    for v in values.as_array().ok_or_else(Fault::invalid)? {
        let id = string(v)?;
        if seen.insert(id.to_owned()) {
            if s.get(id)?["kind"] != "project" {
                return Err(Fault::invalid());
            }
            out.push(id.to_owned());
        }
    }
    Ok(())
}

fn list(s: &Store, a: &Value) -> Result<Value, Fault> {
    let mut projects = Vec::new();
    let mut selected = HashSet::new();
    if let Some(ids) = a.get("projects") {
        add_projects(s, ids, &mut projects, &mut selected)?
    }
    if let Some(groups) = a.get("sets") {
        for g in groups.as_array().ok_or_else(Fault::invalid)? {
            let group = s.get(string(g)?)?;
            if group["kind"] != "group" {
                return Err(Fault::invalid());
            }
            if group["archived"] == true || group["deleted"] == true {
                continue;
            }
            add_projects(s, &group["projects"], &mut projects, &mut selected)?;
        }
    } else if a.get("projects").is_none() {
        let mut stmt =
            s.db.prepare("SELECT id FROM objects WHERE data->>'kind'='project' ORDER BY rowid")?;
        projects = stmt
            .query_map([], |r| r.get(0))?
            .collect::<Result<_, _>>()?;
    }
    let mut active = Vec::new();
    for p in projects {
        let node = s.get(&p)?;
        if node["deleted"] != true && node["archived"] != true {
            active.push(p)
        }
    }
    let projects = active;
    let mut children: HashMap<String, Vec<Value>> = HashMap::new();
    for project in &projects {
        for node in nodes(s, project, None)? {
            if node["deleted"] == true || node["archived"] == true {
                continue;
            }
            let parent = node["parent"].as_str().unwrap_or(project);
            children.entry(parent.to_owned()).or_default().push(node);
        }
    }
    let mut rows = Vec::new();
    for project in &projects {
        let roots = children.remove(project).unwrap_or_default();
        let mut stack: Vec<_> = roots.into_iter().rev().map(|r| (r, 0usize)).collect();
        while let Some((mut node, depth)) = stack.pop() {
            let depth = depth + usize::from(node["kind"] == "task");
            if node["kind"] == "task" {
                node["depth"] = json!(depth)
            }
            if let Some(kids) = children.remove(string(&node["id"])?) {
                stack.extend(kids.into_iter().rev().map(|child| (child, depth)));
            }
            rows.push(node);
        }
    }
    Ok(json!({"projects":projects,"rows":rows}))
}

// Unranked siblings retain insertion order after manually ranked siblings.
pub(crate) fn nodes(s: &Store, project: &str, parent: Option<&str>) -> Result<Vec<Value>, Fault> {
    let mut stmt = s.db.prepare(
        "SELECT data FROM objects
        WHERE data->>'project'=?1 AND data->>'kind' IN ('stage','task','milestone')
        AND (?2 IS NULL OR coalesce(parent,?1)=?2)
        ORDER BY (data->>'order') IS NULL,data->>'order',rowid",
    )?;
    stmt.query_map((project, parent), |r| r.get::<_, String>(0))?
        .map(|x| serde_json::from_str(&x?).map_err(|_| Fault::storage()))
        .collect()
}

pub(crate) fn place(s: &Store, node: &mut Value, a: &Value) -> Result<(), Fault> {
    let parent = a.get("parent").unwrap_or(&a["project"]);
    let dest = s.get(string(parent)?)?;
    if dest["deleted"] == true {
        return Err(Fault::parameter("parent", "未删除的父级条目 ID"));
    }
    ancestors(s, dest.clone(), node["id"].as_str())?;
    if !matches!(dest["kind"].as_str(), Some("stage" | "project"))
        && !(dest["kind"] == "task" && matches!(node["kind"].as_str(), Some("task" | "milestone")))
    {
        return Err(Fault::parameter(
            "parent",
            "上级须为项目或阶段，任务和里程碑也可放到任务下",
        ));
    }
    let project = if dest["kind"] == "project" {
        parent
    } else {
        &dest["project"]
    };
    string(project)?;
    if a.get("project").is_some_and(|p| p != project)
        || (!node["project"].is_null() && node["project"] != *project)
    {
        return Err(Fault::new("CROSS_PROJECT", "暂不支持跨项目移动"));
    }
    node["project"] = project.clone();
    node["parent"] = parent.clone();
    Ok(())
}

pub(crate) fn move_node(s: &Store, a: &Value, migrate: bool) -> Result<Value, Fault> {
    let old = s.get(string(&a["id"])?)?;
    if old["deleted"] == true
        || !matches!(old["kind"].as_str(), Some("stage" | "task" | "milestone"))
    {
        return Err(Fault::parameter("id", "未删除的阶段、任务或里程碑 ID"));
    }
    let mut node = old.clone();
    if migrate {
        node["project"] = Value::Null;
    }
    place(s, &mut node, a)?;
    if migrate && node["project"] == old["project"] {
        return Err(Fault::invalid());
    }
    let mut siblings = nodes(s, string(&node["project"])?, Some(string(&node["parent"])?))?;
    siblings.retain(|r| r["deleted"] != true && r["id"] != node["id"]);
    // Resolve the anchor against the full sibling list, including filtered-out rows.
    // MCP uses before/after; the desktop uses beforeId/afterId.
    let mut positions = ["before", "beforeId", "after", "afterId", "index"]
        .into_iter()
        .filter_map(|k| a.get(k).map(|v| (k, v)));
    let first = positions.next();
    if let Some((field, _)) = positions.next() {
        return Err(Fault::parameter(
            field,
            "before、after、index 只可指定一个定位参数（包括 beforeId、afterId 别名）",
        ));
    }
    let index = match first {
        None => siblings.len(),
        Some(("index", v)) => v
            .as_u64()
            .filter(|i| *i <= siblings.len() as u64)
            .ok_or_else(|| {
                Fault::parameter("index", "从 0 到移除当前条目后的同级条目数量，含两端")
            })? as usize,
        Some((key, id)) => {
            siblings
                .iter()
                .position(|r| r["id"] == *id)
                .ok_or_else(|| Fault::parameter(key, "目标父级下另一个未删除的同级条目 ID"))?
                + usize::from(matches!(key, "after" | "afterId"))
        }
    };
    node["order"] = json!(index);
    let mut before = vec![old];
    let mut after = vec![node.clone()];
    for (i, mut sibling) in siblings.into_iter().enumerate() {
        let rank = json!(i + usize::from(i >= index));
        if sibling["order"] != rank {
            before.push(sibling.clone());
            sibling["order"] = rank;
            after.push(sibling);
        }
    }
    if node["kind"] == "task" && node["parent"] != before[0]["parent"] {
        promote_parent(s, &node, &mut before, &mut after)?;
    }
    Ok(draft(before, after, &node))
}

pub fn tree(s: &Store, req: &Value) -> Result<Value, Fault> {
    let a = &req["args"];
    let op = string(&req["op"])?;
    let (kind, create) = match op {
        "get" => {
            let mut node = s.get(string(&a["id"])?)?;
            if node["kind"] == "task" {
                node["depth"] = json!(ancestors(s, node.clone(), None)?)
            }
            return Ok(node);
        }
        "tree.list" => return list(s, a),
        "tree.move" => return move_node(s, a, false),
        "rename" => ("", false),
        "project.create" | "project.edit" => ("project", op.ends_with(".create")),
        "stage.create" | "stage.edit" => ("stage", op.ends_with(".create")),
        "task.create" | "task.edit" => ("task", op.ends_with(".create")),
        "node.edit" => ("milestone", false),
        "set.create" | "set.edit" => ("group", op.ends_with(".create")),
        _ => return Err(Fault::new("UNKNOWN_OP", "未知操作")),
    };
    let mut before = Vec::new();
    let mut node = if create {
        let id: String =
            s.db.query_row("SELECT lower(hex(randomblob(16)))", [], |r| r.get(0))?;
        let mut node = json!({"id":id,"kind":kind});
        if matches!(kind, "stage" | "task") {
            place(s, &mut node, a)?
        }
        if kind == "group" {
            node["projects"] = json!([])
        }
        node
    } else {
        let old = s.get(string(&a["id"])?)?;
        if old["deleted"] == true
            || (op != "rename" && old["kind"] != kind)
            || !(op == "node.edit"
                || matches!(
                    old["kind"].as_str(),
                    Some("project" | "group" | "stage" | "task")
                ))
        {
            return Err(Fault::invalid());
        }
        before.push(old.clone());
        old
    };
    if create || op == "rename" {
        string(&a["name"])?;
    }
    // A drag on an empty lane creates one scheduled task and one undo record.
    if create && kind == "task" && (a.get("start").is_some() || a.get("end").is_some()) {
        if crate::calendar::date(&a["start"])? > crate::calendar::date(&a["end"])? {
            return Err(Fault::invalid());
        }
        node["start"] = a["start"].clone();
        node["end"] = a["end"].clone();
    }
    let mut changed = false;
    for (field, value) in a.as_object().ok_or_else(Fault::invalid)? {
        match field.as_str() {
            "id" if !create => continue,
            "parent" | "project" if create && matches!(kind, "task" | "stage") => continue,
            "start" | "end" if create && kind == "task" => continue,
            "name" => node[field] = json!(string(value)?),
            "actualEnd" if matches!(kind, "task" | "milestone") => {
                if !value.is_null() {
                    crate::calendar::date(value)?;
                }
                node[field] = value.clone();
            }
            "progress"
                if kind == "task"
                    && node["completed"] != true
                    && value.as_u64().is_some_and(|p| p <= 100) =>
            {
                node[field] = value.clone();
            }
            "status"
                if kind == "task"
                    && node["completed"] != true
                    && matches!(value.as_str(), Some("todo" | "doing" | "paused")) =>
            {
                node[field] = value.clone();
            }
            "progress" | "status" if kind == "task" && node["completed"] == true => {
                return Err(Fault::parameter(field, "已完成任务请先用 reopen 重新打开"));
            }
            "owner" if kind == "task" => {
                if value.is_null() {
                    node.as_object_mut().unwrap().remove(field);
                } else {
                    node[field] = json!(string(value)?);
                }
            }
            "icon" if kind == "project" => node[field] = json!(string(value)?),
            "priority"
                if matches!(kind, "task" | "project")
                    && matches!(value.as_str(), Some("low" | "medium" | "high")) =>
            {
                node[field] = value.clone()
            }
            "projects" if kind == "group" => {
                let mut ids = Vec::new();
                add_projects(s, value, &mut ids, &mut HashSet::new())?;
                node[field] = json!(ids);
            }
            _ => return Err(Fault::invalid()),
        }
        changed = true;
    }
    if !changed {
        return Err(Fault::invalid());
    }
    let mut after = vec![node.clone()];
    if create && kind == "task" {
        promote_parent(s, &node, &mut before, &mut after)?;
    }
    Ok(draft(before, after, &node))
}

// When a dated leaf becomes an automatic parent, its old span and shares
// cease to apply. Keep explicit work and the estimate in the same undo step.
pub(crate) fn promote_parent(
    s: &Store,
    node: &Value,
    before: &mut Vec<Value>,
    after: &mut Vec<Value>,
) -> Result<(), Fault> {
    let parent = s.get(string(&node["parent"])?)?;
    if parent["kind"] != "task" || (parent["start"].is_null() && parent["end"].is_null()) {
        return Ok(());
    }
    let mut row = parent.clone();
    let obj = row.as_object_mut().ok_or_else(Fault::invalid)?;
    for key in ["start", "end", "reserved", "unassigned"] {
        obj.remove(key);
    }
    before.push(parent);
    after.push(row);
    Ok(())
}

pub(crate) fn catalog(s: &Store) -> Result<Value, Fault> {
    let mut stmt = s.db.prepare(
        "SELECT data FROM objects WHERE data->>'kind' IN ('group','project') ORDER BY rowid",
    )?;
    let mut projects = vec![];
    let mut sets = vec![];
    for raw in stmt.query_map([], |r| r.get::<_, String>(0))? {
        let row: Value = serde_json::from_str(&raw?).map_err(|_| Fault::storage())?;
        if row["deleted"] == true || row["archived"] == true {
            continue;
        }
        let mut item = json!({"id":row["id"],"name":row["name"]});
        if row["kind"] == "project" {
            item["icon"] = row["icon"].clone();
            item["priority"] = row["priority"].clone();
            projects.push(item);
        } else {
            item["projects"] = row["projects"].clone();
            sets.push(item);
        }
    }
    Ok(json!({"projects":projects,"sets":sets}))
}
