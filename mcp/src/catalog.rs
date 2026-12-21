use axis_core::Context;
use serde_json::{Value, json};

#[derive(PartialEq, Eq, Clone, Copy)]
pub enum Kind {
    Read,
    Write,
    Approve,
    Window,
    Backup,
}
use Kind::*;
pub struct Tool {
    pub name: &'static str,
    pub op: &'static str,
    pub kind: Kind,
    pub scope: &'static str,
    domain: &'static str,
    desc: &'static str,
    fields: &'static str,
}
macro_rules! tools {
 ($(($name:literal,$op:literal,$kind:ident,$scope:literal,$domain:literal,$desc:literal,$fields:literal)),* $(,)?)=>{
  pub static TOOLS:&[Tool]=&[$(Tool{name:$name,op:$op,kind:$kind,scope:$scope,domain:$domain,desc:$desc,fields:$fields}),*];
 };
}
#[rustfmt::skip]
tools![
 ("list_projects","list_projects",Read,"read","项目与组织","项目和项目集目录",""),
 ("get_project","get_project",Read,"read","项目与组织","项目详情","id"),
 ("project_create","project.create",Write,"write","项目与组织","新建项目","name ?priority ?icon"),
 ("project_edit","project.edit",Write,"write","项目与组织","编辑项目","id ?name ?priority ?icon"),
 ("set_create","set.create",Write,"write","项目与组织","新建项目集","name projects"),
 ("set_edit","set.edit",Write,"write","项目与组织","编辑项目集","id ?projects ?name"),
 ("template_list","template.list",Read,"read","项目与组织","列出模板",""),
 ("template_save","template.save",Write,"structure","项目与组织","保存模板","source ?id ?name ?project"),
 ("template_apply","template.apply",Write,"structure","项目与组织","从模板复制","id target ?start ?name ?includeAttachments ?includeExternal"),
 ("archive","archive",Write,"write","项目与组织","归档","id"),
 ("unarchive","unarchive",Write,"write","项目与组织","取消归档","id"),
 ("tree_list","tree.list",Read,"read","任务与阶段","查看任务树","?projects ?sets ?offset ?limit"),
 ("get","get",Read,"read","任务与阶段","查看条目","id"),
 ("rollup","rollup",Read,"read","任务与阶段","汇总子项","id"),
 ("stage_create","stage.create",Write,"write","任务与阶段","新建阶段","name project"),
 ("stage_edit","stage.edit",Write,"write","任务与阶段","编辑阶段","id name"),
 ("task_create","task.create",Write,"write","任务与阶段","新建任务，可同时传 start 和 end。首次排期自动保存原始基线","name parent ?start ?end ?owner ?priority ?status"),
 ("task_edit","task.edit",Write,"write","任务与阶段","编辑任务","id ?name ?owner ?priority ?status ?progress"),
 ("rename","rename",Write,"write","任务与阶段","重命名","id name"),
 ("tree_move","tree.move",Write,"write","任务与阶段","排序或改父级","id parent ?before"),
 ("move_preview","move.preview",Read,"read","任务与阶段","预览跨项目移动","id target"),
 ("move_commit","move.commit",Write,"write","任务与阶段","按预览移动","id target confirm"),
 ("batch","batch",Write,"write","任务与阶段","批量编辑或新建任务等，任一步失败整批回滚。多个任务统一改期用 shift 的 ids，独立改期用 resize，依赖用 dependency_set","ops"),
 ("trash","trash",Write,"write","任务与阶段","移入回收站","id"),
 ("restore","restore",Write,"write","任务与阶段","从回收站恢复","id"),
 ("preview","preview",Read,"read","日期和关系","预览改期","?id ?ids ?action ?days ?start ?end"),
 ("shift","shift",Write,"write","日期和关系","整组或单项平移","days ?id ?ids ?confirm"),
 ("resize","resize",Write,"write","日期和关系","设置或调整任务时段。首次排期自动记录原始基线，后续改期保留首次日期","id ?start ?end ?edge ?date"),
 ("unschedule","unschedule",Write,"write","日期和关系","取消排期","id"),
 ("override_parent","override.parent",Write,"write","日期和关系","指定父任务汇总值","id ?range ?progress"),
 ("clear_parent","clear.parent",Write,"write","日期和关系","恢复自动汇总","id field"),
 ("node_list","node.list",Read,"read","日期和关系","里程碑列表","?project ?parent"),
 ("node_create","node.create",Write,"write","日期和关系","新建里程碑","parent name ?date"),
 ("node_bind","node.bind",Write,"write","日期和关系","绑定任务边界","id target edge"),
 ("node_detach","node.detach",Write,"write","日期和关系","取消绑定","id"),
 ("node_move","node.move",Write,"write","日期和关系","移动里程碑","id date"),
 ("node_edit","node.edit",Write,"write","日期和关系","编辑里程碑","id name"),
 ("dependency_set","dependency.set",Write,"write","日期和关系","id 为后续任务，target 为前置任务。enabled 为 false 时解除这条依赖，不改排期","id target ?enabled"),
 ("compare","compare",Read,"read","计划快照","按任务或里程碑 ID 比较日期。省略 base 时使用原始基线，delta 为结束日期偏差天数","id ?base"),
 ("freeze","freeze",Write,"baseline","计划快照","为尚无原始基线的旧项目冻结计划。首次排期已自动记录，无需再次冻结","project ?base"),
 ("snapshot","snapshot",Write,"baseline","计划快照","保存独立的命名快照，保留原始基线。省略 base 时由 AXIS 分配快照 ID","project ?base name"),
 ("supplement","supplement",Write,"baseline","计划快照","为缺少原始日期的已排期条目补录一次，已有日期不可覆盖","id ?base"),
 ("day","day",Read,"calendar","个人时间","查询工作日","date ?settings ?count"),
 ("duration","duration",Read,"calendar","个人时间","计算工期","end ?start ?kind"),
 ("daily","daily",Read,"calendar","个人时间","每日清单","date"),
 ("agenda","agenda",Read,"calendar","个人时间","查询每日清单，含未估时任务。properties 为 true 时按任务 ID 返回原始基线、偏差、当前日期、状态、负责人和完成度。customFields 可指定要同时读取的自定义字段 ID","date ?count ?properties ?customFields"),
 ("outline_get","outline.get",Read,"calendar","个人时间","按日期读取每日大纲，省略项目时返回全部已授权分组","date ?count ?project"),
 ("outline_save","outline.save",Write,"write+calendar","个人时间","按给定顺序完整替换当日一个分组，空数组清空该组","date project rows"),
 ("outline_promote","outline.promote",Write,"write+calendar","个人时间","将手写行转为当日项目任务，子树随行移至目标项目","date project rowId target"),
 ("allocation","allocation",Read,"calendar","个人时间","查看分配","id"),
 ("timer_resumeCheck","timer.resumeCheck",Read,"calendar","个人时间","查看计时状态",""),
 ("calendar_set","calendar.set",Write,"write+calendar","个人时间","配置大小周","weekStart anchor anchorWeek big small"),
 ("calendar_override","override",Write,"write+calendar","个人时间","调休例外","date ?work ?available ?reset"),
 ("allocate","allocate",Write,"write+calendar","个人时间","分配预计分钟","id min"),
 ("lock","lock",Write,"write+calendar","个人时间","锁定投入","id date min"),
 ("unlock","unlock",Write,"write+calendar","个人时间","解除锁定","id date"),
 ("block_set","block.set",Write,"write+calendar","个人时间","安排时间段","id date slots"),
 ("block_remove","block.remove",Write,"write+calendar","个人时间","移除时间段","id date"),
 ("daily_check","daily.check",Write,"write+calendar","个人时间","每日勾选","id date"),
 ("complete","complete",Write,"write","个人时间","标记完成","id ?date"),
 ("reopen","reopen",Write,"write","个人时间","重新开启","id"),
 ("actual_add","actual.add",Write,"write+calendar","个人时间","记录实际投入","id date minutes"),
 ("actual_correct","actual.correct",Write,"write+calendar","个人时间","修正实际工时","id entryId minutes"),
 ("timer_start","timer.start",Write,"write+calendar","个人时间","开始计时","id"),
 ("timer_stop","timer.stop",Write,"write+calendar","个人时间","停止计时",""),
 ("field_list","field.list",Read,"read","字段和视图","字段结构","project ?includeArchived"),
 ("value_get","value.get",Read,"read","字段和视图","读取属性","id field"),
 ("color_resolve","color.resolve",Read,"read","字段和视图","解析颜色","id field ?colors"),
 ("view_list","view.list",Read,"read","字段和视图","已存视图",""),
 ("view_read","view.read",Read,"read","字段和视图","读取视图。设 compare 为 true 可获取原始基线、偏差和项目快照列表。relations 为 true 时返回有权查看的前置和后续任务","?id ?project ?projects ?kind ?where ?group ?columns ?date ?compare ?bases ?relations"),
 ("field_define","field.define",Write,"structure","字段和视图","定义属性","name type inherit ?project ?options"),
 ("field_edit","field.edit",Write,"structure","字段和视图","编辑字段选项","field ?name ?options ?inherit"),
 ("field_archive","field.archive",Write,"structure","字段和视图","停用字段","field"),
 ("field_convert","field.convert",Approve,"structure","字段和视图","转换字段类型","field type ?options"),
 ("value_set","value.set",Write,"write","字段和视图","赋予属性","id field value"),
 ("view_save","view.save",Write,"write","字段和视图","保存筛选和显示列","name ?id ?kind ?project ?projects ?where ?columns ?group"),
 ("view_copy","view.copy",Write,"write","字段和视图","复制视图","id newId name"),
 ("view_delete","view.delete",Write,"write","字段和视图","删除视图","id"),
 ("search","search",Read,"read","内容与资料","搜索可见内容","?text ?project ?scope ?browse ?limit ?offset"),
 ("document_get","document.get",Read,"read","内容与资料","读取正文和记录","id"),
 ("reference_list","reference.list",Read,"read","内容与资料","查询反向引用","id"),
 ("attachment_list","attachment.list",Read,"read","内容与资料","查看附件元数据","id"),
 ("get_attachment","get_attachment",Read,"files","内容与资料","分段读取托管附件_base64","id ?offset ?length"),
 ("document_save","document.save",Write,"write","内容与资料","保存正文","id blocks"),
 ("log_append","log.append",Write,"write","内容与资料","追加进展","id kind text"),
 ("attachment_remove","attachment.remove",Write,"write+files","内容与资料","移除附件引用","id ref"),
 ("history","history",Read,"history","历史与维护","查看操作历史","?offset ?limit"),
 ("undo","undo",Write,"write+history","历史与维护","撤销操作","opId"),
 ("redo","redo",Write,"write+history","历史与维护","重做操作","opId"),
 ("backup_list","backup.list",Backup,"maintenance","历史与维护","查看本地备份",""),
 ("backup","backup",Backup,"maintenance","历史与维护","生成工作区备份",""),
 ("restore_backup","restore_backup",Approve,"maintenance","历史与维护","申请覆盖恢复","backupId"),
 ("purge","purge",Approve,"maintenance","历史与维护","申请永久删除","id"),
 ("history_clear","history.clear",Approve,"maintenance","历史与维护","申请清空历史",""),
 ("navigate","navigate",Window,"window","界面控制","打开主窗口并定位","?project ?id ?view ?date"),
];
pub fn has(ctx: &Context, scope: &str) -> bool {
    ctx.scopes.iter().any(|s| s == scope)
}
pub fn all(ctx: &Context) -> bool {
    ctx.projects.iter().any(|p| p == "*")
}
fn outline_rows() -> Value {
    json!({
        "type":"array",
        "items":{
            "type":"object","additionalProperties":false,
            "required":["id","text","kind","depth"],
            "properties":{
                "id":{"type":"string","description":"稳定的行 ID"},
                "text":{"type":"string"},
                "kind":{"type":"string","enum":["todo","note","bullet","number","quote","h1","h2","h3"]},
                "depth":{"type":"integer","minimum":0},
                "done":{"type":"boolean"},
                "folded":{"type":"boolean"},
                "min":{"type":"integer","minimum":0,"description":"预计分钟数"},
                "actual":{"type":"integer","minimum":0,"description":"实际分钟数"},
                "task":{"type":"string","description":"关联真实任务的 ID。此行须为顶层 todo，text 为空，省略 done、min、actual"}
            }
        }
    })
}

impl Tool {
    pub fn allowed(&self, ctx: &Context) -> bool {
        let global = matches!(
            self.op,
            "project.create"
                | "history"
                | "history.clear"
                | "backup"
                | "backup.list"
                | "restore_backup"
        );
        (!global || all(ctx)) && self.scope.split('+').all(|k| has(ctx, k))
    }
    fn schema(&self, ctx: &Context) -> Value {
        let mut properties = json!({});
        let mut required = vec![];
        for key in self.fields.split_whitespace() {
            let k = key.trim_start_matches('?');
            if key == k {
                required.push(k)
            }
            properties[k] = match k {
                "compare" | "relations" | "properties" => json!({"type":"boolean"}),
                "customFields" => {
                    json!({"type":"array","items":{"type":"string"},"uniqueItems":true})
                }
                "ops" if self.op == "batch" => {
                    let allowed: Vec<_> = TOOLS
                        .iter()
                        .filter(|t| {
                            t.kind == Write
                                && t.allowed(ctx)
                                && axis_core::commit::BATCH_OPS.contains(&t.op)
                        })
                        .map(|t| t.op)
                        .collect();
                    json!({"type":"array","minItems":1,
                        "description":"每步使用点号操作名和平铺参数，例如 [{\"op\":\"task.edit\",\"id\":\"A\",\"progress\":50},{\"op\":\"task.edit\",\"id\":\"B\",\"owner\":\"小林\"}]。只在外层传 key 和 revision。",
                        "items":{"type":"object","required":["op"],"properties":{"op":{"type":"string","enum":allowed}}}})
                }
                "bases" => json!({"type":"object","additionalProperties":{"type":"string"},
                    "description":"compare 为 true 时按项目 ID 指定快照 ID，未指定的项目使用原始基线"}),
                "count" if matches!(self.op, "agenda" | "outline.get") => {
                    json!({"type":"integer","minimum":1,"maximum":42,"default":1})
                }
                "project" if self.op.starts_with("outline.") => {
                    json!({"type":"string","description":"分组的项目 ID。空字符串表示随手记录，仅限全项目授权"})
                }
                "target" if self.op == "outline.promote" => {
                    json!({"type":"string","minLength":1,"description":"创建任务的目标项目 ID"})
                }
                "rows" => outline_rows(),
                "view" if self.op == "navigate" => {
                    json!({"type":"string","enum":["gantt","table","milestones","day","month"],
                        "description":"day 和 month 另需 calendar 权限，可传日期和项目，不支持任务 id"})
                }
                "available" | "offset" | "length" | "count" | "limit" | "weekStart" | "days"
                | "minutes" | "min" | "progress" => json!({"type":"integer"}),
                "work" | "browse" | "includeAttachments" | "includeExternal"
                | "includeArchived" | "inherit" | "enabled" | "settings" | "reset" => {
                    json!({"type":"boolean"})
                }
                "confirm" if self.op == "shift" => json!({"type":"boolean"}),
                "where" | "colors" => json!({"type":"object"}),
                "big" | "small" | "blocks" | "columns" | "slots" | "ops" | "options" | "sets"
                | "ids" | "projects" | "range" => json!({"type":"array","items":{}}),
                "value" | "group" | "owner" => json!({}),
                _ => json!({"type":"string"}),
            };
        }
        if matches!(self.kind, Write | Approve) || self.op == "backup" {
            properties["key"] =
                json!({"type":"string","description":"本次操作的唯一键，重试时保持不变"});
            properties["revision"] =
                json!({"type":"integer","description":"最近读取到的工作区版本"});
            required.extend(["key", "revision"]);
            if self.kind == Write {
                properties["reason"] = json!({"type":"string"})
            }
        }
        let mode = match self.kind {
            Read => "只读",
            Write => "提交变更",
            Approve => "仅申请，由本人在桌面确认",
            Window => "显式唤起",
            Backup => "本机备份",
        };
        json!({"name":self.name,"description":format!("{} · {}（{}）",self.domain,self.desc,mode),
    "inputSchema":{"type":"object","properties":properties,"required":required,"additionalProperties":false},
    "_meta":{"axis/domain":self.domain,"axis/scopes":self.scope,"axis/operation":self.op}})
    }
}
pub fn catalog(ctx: &Context) -> Vec<Value> {
    TOOLS
        .iter()
        .filter(|t| t.allowed(ctx))
        .map(|t| t.schema(ctx))
        .collect()
}
