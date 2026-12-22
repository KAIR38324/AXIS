use super::{
    Context, Value,
    catalog::{Kind, TOOLS, Tool},
    json,
};
use std::collections::HashSet;

pub fn issue(path: &str, expected: impl AsRef<str>) -> Value {
    let expected = expected.as_ref();
    json!({"code":"INVALID","field":path,"expected":expected,"message":format!("{path}：{expected}")})
}
fn child(path: &str, key: &str) -> String {
    if path.is_empty() {
        key.to_owned()
    } else {
        format!("{path}.{key}")
    }
}
fn safe_name(key: &str) -> &str {
    if key.len() <= 48
        && key
            .bytes()
            .all(|ch| ch.is_ascii_alphanumeric() || ch == b'_')
    {
        key
    } else {
        "*"
    }
}
fn is_type(t: &Value, v: &Value) -> bool {
    match t.as_str() {
        Some("string") => v.is_string(),
        Some("integer") => v.as_i64().is_some(),
        Some("number") => v.is_number(),
        Some("boolean") => v.is_boolean(),
        Some("array") => v.is_array(),
        Some("object") => v.is_object(),
        Some("null") => v.is_null(),
        _ => t
            .as_array()
            .is_some_and(|types| types.iter().any(|t| is_type(t, v))),
    }
}

// Check the input keywords used by the catalog. The core still checks references,
// state, authorization and relationships inside its transaction.
fn check(s: &Value, v: &Value, path: &str) -> Result<(), Value> {
    let err = |e: &str| Err(issue(path, e));
    if let Some(choices) = s["enum"].as_array()
        && !choices.contains(v)
    {
        return err(&format!(
            "允许值 {}。{}",
            s["enum"],
            s["description"].as_str().unwrap_or("")
        ));
    }
    if let Some(t) = s.get("type")
        && !is_type(t, v)
    {
        return err(&format!("类型应为 {t}"));
    }
    if let Some(text) = v.as_str() {
        if s["minLength"] == 1 && text.trim().is_empty() {
            return err("非空字符串");
        }
        if s["format"] == "date" && axis_core::calendar::date(v).is_err() {
            return err("有效日期 YYYY-MM-DD");
        }
        if s.get("pattern").is_some()
            && !(text.len() == 5
                && text.is_ascii()
                && &text[2..3] == ":"
                && text
                    .bytes()
                    .enumerate()
                    .all(|(i, b)| i == 2 || b.is_ascii_digit())
                && &text[..2] <= "23"
                && &text[3..] <= "59")
        {
            return err("24 小时制 HH:MM");
        }
    }
    if let Some(n) = v.as_i64() {
        if let Some(min) = s["minimum"].as_i64()
            && n < min
        {
            return err(&format!("不小于 {min} 的整数"));
        }
        if let Some(max) = s["maximum"].as_i64()
            && n > max
        {
            return err(&format!("不大于 {max} 的整数"));
        }
    }
    if let Some(items) = v.as_array() {
        let n = items.len() as u64;
        if let Some(min) = s["minItems"].as_u64()
            && n < min
        {
            return err(&format!("至少 {min} 项"));
        }
        if let Some(max) = s["maxItems"].as_u64()
            && n > max
        {
            return err(&format!("最多 {max} 项"));
        }
        let mut seen = HashSet::new();
        for (i, item) in items.iter().enumerate() {
            let at = format!("{path}[{i}]");
            if s["uniqueItems"] == true && !seen.insert(item) {
                return Err(issue(&at, "不可重复"));
            }
            if let Some(spec) = s.get("items") {
                check(spec, item, &at)?;
            }
        }
    }
    if let Some(obj) = v.as_object() {
        if let Some(required) = s["required"].as_array() {
            for key in required.iter().filter_map(Value::as_str) {
                if !obj.contains_key(key) {
                    return Err(issue(&child(path, key), "缺少必填字段"));
                }
            }
        }
        for (key, item) in obj {
            if let Some(spec) = s["properties"].get(key) {
                check(spec, item, &child(path, key))?;
            } else if s["additionalProperties"] == false {
                return Err(issue(
                    &child(path, safe_name(key)),
                    "未声明的字段，请按 tools/list 传参",
                ));
            } else if s["additionalProperties"].is_object() {
                check(&s["additionalProperties"], item, &child(path, "*"))?;
            }
        }
    }
    Ok(())
}
fn relations(op: &str, a: &Value, path: &str) -> Result<(), Value> {
    let need = |field: &str, expected: &str| Err(issue(&child(path, field), expected));
    let has = |k: &str| a.get(k).is_some();
    let exactly_one = |x: &str, y: &str| {
        if has(x) == has(y) {
            need(x, &format!("{x} 与 {y} 必须二选一"))
        } else {
            Ok(())
        }
    };
    let op = if op == "preview" {
        a["action"].as_str().unwrap_or("shift")
    } else {
        op
    };
    match op {
        "task.create" | "resize" => {
            if op == "resize" && (has("edge") || has("date")) {
                if has("start") || has("end") {
                    return need("edge", "edge + date 与 start + end 仅选一组");
                }
                if !has("edge") || !has("date") {
                    return need(
                        if has("edge") { "date" } else { "edge" },
                        "需同时指定 edge 和 date",
                    );
                }
            } else if op == "resize" || has("start") || has("end") {
                if !has("start") || !has("end") {
                    return need(
                        if has("start") { "end" } else { "start" },
                        "需同时指定 start 和 end",
                    );
                }
                if a["start"].as_str() > a["end"].as_str() {
                    return need("end", "不能早于 start");
                }
            }
        }
        "trash.preview" => exactly_one("id", "ids")?,
        "template.save" => exactly_one("source", "field")?,
        "value.set" => exactly_one("value", "inherit")?,
        "stage.create" if !has("project") && !has("parent") => {
            return need("project", "提供项目 ID 或上级阶段 parent");
        }
        "node.list" if !has("project") && !has("parent") => {
            return need("project", "提供项目 ID 或父级 parent");
        }
        "shift" => {
            exactly_one("id", "ids")?;
            if !has("days") {
                return need("days", "平移天数，负数表示提前");
            }
        }
        "duration" if !has("start") && a["kind"] != "milestone" => {
            return need("start", "任务工期需要开始日期");
        }
        "block.set" => {
            for (i, pair) in a["slots"].as_array().unwrap().iter().enumerate() {
                if pair[0].as_str() >= pair[1].as_str() {
                    return need(&format!("slots[{i}][1]"), "结束时间应晚于开始时间");
                }
            }
        }
        "field.define" | "field.convert"
            if matches!(a["type"].as_str(), Some("single" | "multi")) && !has("options") =>
        {
            return need("options", "选项数组，每项包含 id 与 name");
        }
        "view.read" | "view.save"
            if a["range"].is_string()
                && !matches!(a["range"].as_str(), Some("today" | "thisWeek")) =>
        {
            return need("range", "today、thisWeek 或日期范围对象");
        }
        _ => {}
    }
    Ok(())
}
pub fn validate(tool: &Tool, c: &Context, args: &Value) -> Result<(), Value> {
    if args["key"].as_str().is_some_and(|s| s.len() > 200) {
        return Err(issue("key", "最多 200 UTF-8 字节"));
    }
    let mut schema = tool.schema(c)["inputSchema"].take();
    if tool.op == "batch" {
        // Select a permitted operation before checking its fields. Never disclose a
        // hidden operation's schema through an error.
        let variants = schema["properties"]["ops"]["items"]["oneOf"].take();
        schema["properties"]["ops"]["items"] = json!({"type":"object","required":["op"]});
        check(&schema, args, "")?;
        for (i, step) in args["ops"].as_array().unwrap().iter().enumerate() {
            let path = format!("ops[{i}]");
            let Some(spec) = variants
                .as_array()
                .unwrap()
                .iter()
                .find(|s| s["properties"]["op"]["const"] == step["op"])
            else {
                if TOOLS
                    .iter()
                    .any(|t| t.kind == Kind::Write && t.op == step["op"] && !t.allowed(c))
                {
                    return Err(json!({"code":"FORBIDDEN"}));
                }
                return Err(issue(&child(&path, "op"), "请使用 batch 声明的点号操作名"));
            };
            check(spec, step, &path)?;
            relations(step["op"].as_str().unwrap(), step, &path)?;
        }
        return Ok(());
    }
    check(&schema, args, "")?;
    relations(tool.op, args, "")
}

// State errors without a precise core path get guidance, not a guessed field.
pub fn fallback(op: &str) -> Value {
    let hint = match op {
        "task.edit" | "project.edit" | "node.edit" | "stage.edit" => {
            "检查 ID 与条目类型是否匹配，并提供至少一项可编辑属性"
        }
        "tree.move" | "stage.create" | "task.create" | "node.create" => {
            "核对目标父级、所属项目和嵌套关系"
        }
        "view.read" | "view.save" => "检查项目范围、字段、分组与日期配置",
        "node.bind" | "dependency.set" => "检查源条目和目标条目是否有效，且没有循环依赖",
        "outline.save" => "行 ID 应唯一，首行深度为 0，逐级缩进。任务行须为顶层 todo 且 text 为空",
        "value.set" | "field.define" | "field.edit" | "field.convert" => {
            "检查字段类型、选项 ID 和继承设置，可用 field_list 查看字段定义"
        }
        "shift" | "resize" | "unschedule" | "preview" => "检查任务是否可排期，日期范围是否有效",
        "navigate" => "检查定位视图与条目是否匹配，日历视图不能指定条目 ID",
        _ => "参数组合或当前条目状态不允许此操作，请核对 tools/list 和最新数据",
    };
    issue("arguments", format!("{op}：{hint}"))
}
