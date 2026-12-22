use serde_json::{Value, json};

fn date() -> Value {
    json!({"type":"string","format":"date","description":"YYYY-MM-DD"})
}
fn minutes() -> Value {
    json!({"type":["integer","null"],"minimum":0,"description":"可用分钟数，null 表示未设置"})
}
fn nonempty() -> Value {
    json!({"type":"string","minLength":1})
}

pub fn field(op: &str, k: &str) -> Value {
    match k {
        "before" | "beforeId" => {
            json!({"type":"string","minLength":1,"description":"插到指定同级条目之前。beforeId 为兼容别名"})
        }
        "after" | "afterId" => {
            json!({"type":"string","minLength":1,"description":"插到指定同级条目之后。afterId 为兼容别名"})
        }
        "index" => {
            json!({"type":"integer","minimum":0,"description":"移除当前条目后从 0 开始计数，等于剩余同级数量时追加"})
        }
        "status" => {
            json!({"type":"string","enum":["todo","doing","paused"],"description":"未开始、进行中、暂停。完成请用 complete，重新打开用 reopen"})
        }
        "priority" => json!({"type":"string","enum":["low","medium","high"]}),
        "owner" => {
            json!({"type":["string","null"],"minLength":1,"description":"负责人名称，null 清空"})
        }
        "progress" => {
            json!({"type":"integer","minimum":0,"maximum":100,"description":"进度百分比，完成操作请用 complete"})
        }
        "version" => json!({"type":"integer","enum":[1]}),
        "blocks" => {
            json!({"type":"array","description":"按顺序完整替换文档。无固定块数上限。嵌套块沿用同样的类型规则。checkbox 需 checked，mention 和 attachment 需 target，link 需 url",
 "items":{"type":"object","required":["type"],"properties":{
 "type":{"type":"string","enum":axis_core::content::BLOCK_TYPES},
 "text":{"type":"string"},"checked":{"type":"boolean"},"target":nonempty(),"url":nonempty(),
 "children":{"type":"array","items":{"type":"object","description":"嵌套文档内容"}}},
 "allOf":[{"if":{"properties":{"type":{"const":"checkbox"}}},"then":{"required":["checked"]}},
 {"if":{"properties":{"type":{"enum":["mention","attachment"]}}},"then":{"required":["target"]}},
 {"if":{"properties":{"type":{"const":"link"}}},"then":{"required":["url"]}}]}})
        }
        "action" => {
            json!({"type":"string","enum":["shift","resize","unschedule"],"default":"shift"})
        }
        "edge" if op == "node.bind" => json!({"type":"string","enum":["start","end"]}),
        "edge" => json!({"type":"string","enum":["start","end","left","right"]}),
        "field" if op == "clear.parent" => {
            json!({"type":"string","enum":["range","progress","all"]})
        }
        "scope" => json!({"type":"string","enum":["active","archived","trash"]}),
        "type" => {
            json!({"type":"string","enum":["text","number","percent","date","checkbox","link","member","attachment","single","multi"]})
        }
        "mode" if op == "duration" => {
            json!({"type":"string","enum":["calendar","work"],"default":"calendar"})
        }
        "kind" if op == "duration" => json!({"type":"string","enum":["task","milestone"]}),
        "kind" if op == "log.append" => json!({"type":"string","enum":["work","note","progress"]}),
        "kind" => json!({"type":"string","enum":["gantt","table","day","milestones","history"]}),
        "options" => {
            json!({"type":"array","items":{"type":"object","required":["id","name"],"properties":{"id":nonempty(),"name":nonempty(),"color":{"type":["string","null"],"minLength":1},"archived":{"type":"boolean"}}}})
        }
        "inherit" if op == "value.set" => {
            json!({"type":"boolean","enum":[true],"description":"恢复继承，此时省略 value"})
        }
        "value" => {
            json!({"type":["null","string","number","boolean","array","object"],"description":"按字段类型传值。null 清空；单选传选项 ID，多选传 ID 数组，百分比为 0–100，链接传对象",
 "items":nonempty(),"required":["url"],"properties":{"url":nonempty(),"text":{"type":["string","null"]}}})
        }
        "colors" => {
            json!({"type":"object","additionalProperties":nonempty(),"description":"选项 ID 到颜色值的映射"})
        }
        "where" => {
            json!({"type":"object","description":"字段名映射到匹配值，数组表示匹配其中任一项","additionalProperties":{"type":["null","string","number","boolean","array","object"]}})
        }
        "columns" | "sort" | "group" => {
            let mut schema = json!({"type":"array","items":{"type":["string","object"],"minLength":1,"required":["field"],"properties":{"field":nonempty(),"desc":{"type":"boolean"}}}});
            if k == "group" {
                schema["maxItems"] = json!(16);
            }
            schema
        }
        "overrides" => {
            let mut props = json!({});
            for key in [
                "project", "projects", "sets", "kind", "where", "group", "columns", "sort",
                "range", "date",
            ] {
                props[key] = field(op, key);
            }
            json!({"type":"object","properties":props,"additionalProperties":false,"description":"读取已保存视图时临时覆盖显示配置"})
        }
        "range" if op == "override.parent" => {
            json!({"type":"array","minItems":2,"maxItems":2,"items":date()})
        }
        "range" => {
            json!({"type":["string","object","null"],"description":"today、thisWeek 或含 start 和 end 的日期对象",
 "required":["start","end"],"properties":{"start":date(),"end":date()},"anyOf":[{"enum":["today","thisWeek"]},{"type":["object","null"]}]})
        }
        "date" | "start" | "end" | "anchor" => date(),
        "actualEnd" if matches!(op, "node.create" | "complete") => date(),
        "actualEnd" => {
            json!({"type":["string","null"],"format":"date","description":"实际完成日，null 清空"})
        }
        "big" | "small" => {
            json!({"type":"array","minItems":7,"maxItems":7,"items":{"type":"object","additionalProperties":false,"required":["work"],"properties":{"work":{"type":"boolean"},"available":minutes()}}})
        }
        "available" => minutes(),
        "weekStart" => json!({"type":"integer","minimum":1,"maximum":7}),
        "anchorWeek" => json!({"type":"string","enum":["big","small"]}),
        "slots" => {
            json!({"type":"array","minItems":1,"description":"当天时段数组，每项为 [开始,结束]，结束须晚于开始",
 "items":{"type":"array","minItems":2,"maxItems":2,"items":{"type":"string","pattern":"^([01][0-9]|2[0-3]):[0-5][0-9]$"}}})
        }
        "offset" | "minutes" | "min" => json!({"type":"integer","minimum":0}),
        "days" => json!({"type":"integer","minimum":-3999999,"maximum":3999999}),
        "length" => json!({"type":"integer","minimum":1,"maximum":1048576,"default":262144}),
        "limit" => json!({"type":"integer","minimum":1,"maximum":500,"default":100}),
        "count" => json!({"type":"integer","minimum":1,"maximum":366}),
        "details" | "portfolio" | "work" | "browse" | "includeAttachments" | "includeExternal"
        | "includeArchived" | "inherit" | "enabled" | "settings" | "reset" | "checked"
        | "detach" => {
            json!({"type":"boolean"})
        }
        "confirm" if matches!(op, "shift" | "resize" | "unschedule") => json!({"type":"boolean"}),
        "ids" => json!({"type":"array","minItems":1,"items":nonempty()}),
        "projects" | "sets" => json!({"type":"array","items":nonempty()}),
        "text" if op == "search" => json!({"type":"string"}),
        _ => nonempty(),
    }
}

// Keep the top level an object for MCP clients that expect a properties map.
pub fn constraints(op: &str, input: &mut Value) {
    let choice = match op {
        "tree.move" => &["before", "beforeId", "after", "afterId", "index"][..],
        "move.preview" | "move.commit" => &["before", "after", "index"],
        "complete" => &["date", "actualEnd"],
        "value.set" => &["value", "inherit"],
        "template.save" => &["source", "field"],
        "shift" | "trash.preview" => &["id", "ids"],
        _ => &[],
    };
    if !choice.is_empty() {
        let mut variants: Vec<Value> = choice.iter().map(|k| json!({"required":[k]})).collect();
        if matches!(
            op,
            "tree.move" | "move.preview" | "move.commit" | "complete"
        ) {
            variants.push(json!({"not":{"anyOf":variants}}));
        }
        input["allOf"] = json!([{"oneOf":variants}]);
    }
    match op {
        "stage.create" | "node.list" => {
            input["allOf"] = json!([{"anyOf":[{"required":["project"]},{"required":["parent"]}]}])
        }
        "task.create" => input["dependentRequired"] = json!({"start":["end"],"end":["start"]}),
        "resize" => {
            input["allOf"] =
                json!([{"oneOf":[{"required":["start","end"]},{"required":["date","edge"]}]}])
        }
        "override.parent" => {
            input["allOf"] = json!([{"anyOf":[{"required":["range"]},{"required":["progress"]}]}])
        }
        _ => {}
    }
}
