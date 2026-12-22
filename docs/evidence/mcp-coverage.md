# AXIS 本机 MCP 能力目录

对应产品设计第 09 节。传输使用 stdio，凭据来自本机设置。桌面未打开时可发现工具，操作工作区需打开 AXIS。首次配置默认只读，范围限于用户选中的项目。客户端可通过 `tools/list` 查看自己的子集及参数模式。表中问号表示可选。所有调用都重新验证授权。

写入另带唯一的 `key` 和最近回读的 `revision`，可用 `reason` 说明原因。客户端不能提供身份、文件路径或权限。普通变更写入历史，回执用 `opId` 关联，能撤销的变更需另授历史与编辑权限。结构与基线单独授权。批量操作以一次事务校验所有直接和间接对象。界面定位只影响窗口。

搜索、树与历史的 `offset` 从 0 开始，每页默认 100 条，最多 500 条。附件须另获内容权限，按托管编号读取，每次最多 1 MiB，返回 base64 数据。外链由本机本人管理。未授全项目权限时不可查询全局历史或操作工作区备份。

| 领域 | 工具 | 命令 | 输入 | 额外授权 | 影响、确认与撤销 |
| --- | --- | --- | --- | --- | --- |
| 项目与组织 | `list_projects` | `list_projects` | — | read | 项目和项目集目录 · 只读 |
| 项目与组织 | `get_project` | `get_project` | id | read | 项目详情 · 只读 |
| 项目与组织 | `project_create` | `project.create` | name ?priority ?icon | write | 新建项目 · 提交并记录历史 |
| 项目与组织 | `project_edit` | `project.edit` | id ?name ?priority ?icon | write | 编辑项目 · 提交并记录历史 |
| 项目与组织 | `set_create` | `set.create` | name projects | write | 新建项目集 · 提交并记录历史 |
| 项目与组织 | `set_edit` | `set.edit` | id ?projects ?name | write | 编辑项目集 · 提交并记录历史 |
| 项目与组织 | `template_list` | `template.list` | — | read | 列出模板 · 只读 |
| 项目与组织 | `template_save` | `template.save` | ?source ?field ?id ?name ?project | structure | 保存模板，source 和 field 二选一 · 提交并记录历史 |
| 项目与组织 | `template_apply` | `template.apply` | id ?target ?start ?name ?includeAttachments ?includeExternal | structure | 从模板复制。项目模板不传 target，其他模板传目标父级 · 提交并记录历史 |
| 项目与组织 | `archive` | `archive` | id | write | 归档 · 提交并记录历史 |
| 项目与组织 | `unarchive` | `unarchive` | id | write | 取消归档 · 提交并记录历史 |
| 任务与阶段 | `tree_list` | `tree.list` | ?projects ?sets ?offset ?limit | read | 查看任务树 · 只读 |
| 任务与阶段 | `get` | `get` | id | read | 查看条目 · 只读 |
| 任务与阶段 | `rollup` | `rollup` | id | read | 汇总子项 · 只读 |
| 任务与阶段 | `stage_create` | `stage.create` | name ?project ?parent | write | 在项目 project 或上级阶段 parent 下新建阶段 · 提交并记录历史 |
| 任务与阶段 | `stage_edit` | `stage.edit` | id name | write | 编辑阶段 · 提交并记录历史 |
| 任务与阶段 | `task_create` | `task.create` | name parent ?start ?end ?owner ?priority ?status ?progress ?actualEnd | write | 新建任务 · 提交并记录历史 |
| 任务与阶段 | `task_edit` | `task.edit` | id ?name ?owner ?priority ?status ?progress ?actualEnd | write | 编辑任务 · 提交并记录历史 |
| 任务与阶段 | `rename` | `rename` | id name | write | 重命名 · 提交并记录历史 |
| 任务与阶段 | `tree_move` | `tree.move` | id parent ?before ?after ?index ?beforeId ?afterId | write | 移动阶段、任务（含已完成）或里程碑，保留子树与绑定。before、after、index 三选一，省略则放末尾。按完整同级列表定位 · 提交并记录历史 |
| 任务与阶段 | `move_preview` | `move.preview` | id target ?before ?after ?index | read | 预览跨项目移动 · 只读 |
| 任务与阶段 | `move_commit` | `move.commit` | id target confirm ?before ?after ?index | write | 按预览移动 · 提交并记录历史 |
| 任务与阶段 | `batch` | `batch` | ops | write | 批量编辑和创建。每步按权限检查，整批提交或回滚 |
| 任务与阶段 | `trash_preview` | `trash.preview` | ?id ?ids | read | 预览移入回收站的条目与可见关联 · 只读 |
| 任务与阶段 | `trash` | `trash` | id | write | 移入回收站 · 提交并记录历史 |
| 任务与阶段 | `restore` | `restore` | id | write | 从回收站恢复 · 提交并记录历史 |
| 日期和关系 | `preview` | `preview` | ?id ?ids ?action ?days ?start ?end ?edge ?date | read | 预览改期 · 只读 |
| 日期和关系 | `shift` | `shift` | days ?id ?ids ?confirm | write | 整组或单项平移 · 提交并记录历史 |
| 日期和关系 | `resize` | `resize` | id ?start ?end ?edge ?date ?confirm | write | 调整任务时段 · 提交并记录历史 |
| 日期和关系 | `unschedule` | `unschedule` | id ?confirm | write | 取消排期 · 提交并记录历史 |
| 日期和关系 | `override_parent` | `override.parent` | id ?range ?progress | write | 指定父任务汇总值 · 提交并记录历史 |
| 日期和关系 | `clear_parent` | `clear.parent` | id field | write | 恢复自动汇总 · 提交并记录历史 |
| 日期和关系 | `node_list` | `node.list` | ?project ?parent | read | 指定 project 或 parent 读取里程碑列表 · 只读 |
| 日期和关系 | `node_create` | `node.create` | parent name date ?actualEnd | write | 新建里程碑 · 提交并记录历史 |
| 日期和关系 | `node_bind` | `node.bind` | id target edge | write | 绑定任务边界 · 提交并记录历史 |
| 日期和关系 | `node_detach` | `node.detach` | id | write | 取消绑定 · 提交并记录历史 |
| 日期和关系 | `node_move` | `node.move` | id date ?detach | write | 改变里程碑日期。仅调整行顺序请用 tree_move · 提交并记录历史 |
| 日期和关系 | `node_edit` | `node.edit` | id ?name ?actualEnd | write | 编辑里程碑 · 提交并记录历史 |
| 日期和关系 | `dependency_set` | `dependency.set` | id target ?enabled | write | target 是前置，id 是后续，传 enabled=false 解除 |
| 计划快照 | `compare` | `compare` | id ?base | read | 默认比较首次排期的原始基线 |
| 计划快照 | `freeze` | `freeze` | project ?base | baseline | 为尚无原始基线的项目手动冻结 |
| 计划快照 | `snapshot` | `snapshot` | project ?base name | baseline | 独立命名快照，保留原始基线 |
| 计划快照 | `supplement` | `supplement` | id ?base | baseline | 为原始基线补录缺失项 |
| 个人时间 | `day` | `day` | date ?settings ?count | calendar | 查询工作日 · 只读 |
| 个人时间 | `duration` | `duration` | end ?start ?kind ?mode | calendar | 含首尾日，calendar 自然日（默认），work 按大小周及调休，里程碑为零 · 只读 |
| 个人时间 | `daily` | `daily` | date ?project ?details | calendar | 每日清单 · 只读 |
| 个人时间 | `agenda` | `agenda` | date ?count ?project ?properties ?customFields | calendar | 查询每日清单和工时，可选返回任务属性、原始基线和偏差 |
| 个人时间 | `outline_get` | `outline.get` | date ?count ?project | calendar | 读取授权范围内的每日大纲 · 只读 |
| 个人时间 | `outline_save` | `outline.save` | date project rows | write+calendar | 整组替换当日大纲 · 提交并记录历史 |
| 个人时间 | `outline_promote` | `outline.promote` | date project rowId target | write+calendar | 将手写行转为项目任务并移动子树 · 提交并记录历史 |
| 个人时间 | `allocation` | `allocation` | id | calendar | 查看分配 · 只读 |
| 个人时间 | `timer_resumeCheck` | `timer.resumeCheck` | — | calendar | 查看计时状态 · 只读 |
| 个人时间 | `calendar_set` | `calendar.set` | weekStart anchor anchorWeek big small | write+calendar | 配置大小周 · 提交并记录历史 |
| 个人时间 | `calendar_override` | `override` | date ?work ?available ?reset | write+calendar | 调休例外 · 提交并记录历史 |
| 个人时间 | `allocate` | `allocate` | id min | write+calendar | 分配预计分钟 · 提交并记录历史 |
| 个人时间 | `lock` | `lock` | id date min | write+calendar | 锁定投入 · 提交并记录历史 |
| 个人时间 | `unlock` | `unlock` | id date | write+calendar | 解除锁定 · 提交并记录历史 |
| 个人时间 | `block_set` | `block.set` | id date slots | write+calendar | 安排时间段 · 提交并记录历史 |
| 个人时间 | `block_remove` | `block.remove` | id date | write+calendar | 移除时间段 · 提交并记录历史 |
| 个人时间 | `daily_check` | `daily.check` | id date ?checked | write+calendar | 每日勾选，省略 checked 时切换 · 提交并记录历史 |
| 个人时间 | `complete` | `complete` | id ?date ?actualEnd | write | 标记完成，date 为实际完成日，也可用 actualEnd，省略默认今天 · 提交并记录历史 |
| 个人时间 | `reopen` | `reopen` | id | write | 重新开启 · 提交并记录历史 |
| 个人时间 | `actual_add` | `actual.add` | id date minutes | write+calendar | 记录实际投入 · 提交并记录历史 |
| 个人时间 | `actual_correct` | `actual.correct` | id entryId minutes | write+calendar | 修正实际工时 · 提交并记录历史 |
| 个人时间 | `timer_start` | `timer.start` | id | write+calendar | 开始计时 · 提交并记录历史 |
| 个人时间 | `timer_stop` | `timer.stop` | — | write+calendar | 停止计时 · 提交并记录历史 |
| 字段和视图 | `field_list` | `field.list` | project ?includeArchived | read | 字段结构 · 只读 |
| 字段和视图 | `value_get` | `value.get` | id field | read | 读取属性 · 只读 |
| 字段和视图 | `color_resolve` | `color.resolve` | id field ?colors | read | 解析颜色 · 只读 |
| 字段和视图 | `view_list` | `view.list` | — | read | 已存视图 · 只读 |
| 字段和视图 | `view_read` | `view.read` | ?id ?project ?projects ?kind ?where ?group ?columns ?sort ?sets ?range ?selected ?overrides ?portfolio ?date ?compare ?bases ?relations | read | compare 返回日期对比，bases 指定各项目的快照，relations 附带前置和后续任务 |
| 字段和视图 | `field_define` | `field.define` | name type inherit ?project ?options | structure | 定义属性 · 提交并记录历史 |
| 字段和视图 | `field_edit` | `field.edit` | field ?name ?options ?inherit | structure | 编辑字段选项 · 提交并记录历史 |
| 字段和视图 | `field_archive` | `field.archive` | field | structure | 停用字段 · 提交并记录历史 |
| 字段和视图 | `field_convert` | `field.convert` | field type ?options | structure | 转换字段类型 · 本机逐次确认，先核对差异和不可撤销部分 |
| 字段和视图 | `value_set` | `value.set` | id field ?value ?inherit | write | 设置属性值，指定 value 或用 inherit=true 恢复继承 · 提交并记录历史 |
| 字段和视图 | `view_save` | `view.save` | name ?id ?kind ?project ?projects ?where ?columns ?group ?sort ?sets ?range | write | 保存筛选和显示列 · 提交并记录历史 |
| 字段和视图 | `view_copy` | `view.copy` | id newId name | write | 复制视图 · 提交并记录历史 |
| 字段和视图 | `view_delete` | `view.delete` | id | write | 删除视图 · 提交并记录历史 |
| 内容与资料 | `search` | `search` | ?text ?project ?scope ?browse ?limit ?offset | read | 搜索可见内容 · 只读 |
| 内容与资料 | `document_get` | `document.get` | id | read | 读取正文和记录 · 只读 |
| 内容与资料 | `reference_list` | `reference.list` | id | read | 查询反向引用 · 只读 |
| 内容与资料 | `attachment_list` | `attachment.list` | id | read | 查看附件元数据 · 只读 |
| 内容与资料 | `get_attachment` | `get_attachment` | id ?offset ?length | files | 分段读取托管附件_base64 · 只读 |
| 内容与资料 | `document_save` | `document.save` | id blocks ?version | write | 保存正文 · 提交并记录历史 |
| 内容与资料 | `log_append` | `log.append` | id kind text | write | 追加进展 · 提交并记录历史 |
| 内容与资料 | `attachment_remove` | `attachment.remove` | id ref | write+files | 移除附件引用 · 提交并记录历史 |
| 历史与维护 | `history` | `history` | ?offset ?limit | history | 查看操作历史 · 只读 |
| 历史与维护 | `undo` | `undo` | opId | write+history | 撤销操作 · 提交并记录历史 |
| 历史与维护 | `redo` | `redo` | opId | write+history | 重做操作 · 提交并记录历史 |
| 历史与维护 | `backup_list` | `backup.list` | — | maintenance | 查看本地备份 · 只读 |
| 历史与维护 | `backup` | `backup` | — | maintenance | 生成工作区备份 · 创建本地副本 |
| 历史与维护 | `restore_backup` | `restore_backup` | backupId | maintenance | 申请覆盖恢复 · 本机逐次确认，先核对差异和不可撤销部分 |
| 历史与维护 | `purge` | `purge` | id | maintenance | 申请永久删除 · 本机逐次确认，先核对差异和不可撤销部分 |
| 历史与维护 | `history_clear` | `history.clear` | — | maintenance | 申请清空历史 · 本机逐次确认，先核对差异和不可撤销部分 |
| 界面控制 | `navigate` | `navigate` | ?project ?id ?view ?date | window | 打开主窗口并定位 · 立即定位，不写历史 |

目录共 9 个领域、96 个工具名。M3 验证普通写入和连带授权，M4 验证本机审批，M5 验证显式导航和客户端往返。每个工具按权限筛选，授权决定客户端可见数量。详见[通用客户端实测](lifeos.md)。测试覆盖关键路径，未逐一实测所有参数组合。

## 客户端使用

在「本地设置 → 助手连接 → 连接助手」输入客户端名称，勾选项目和操作。复制一次性显示的配置到本机助手的 stdio 配置中，妥善保护其中的环境变量。重发同名配置会使旧凭据失效。安装包升级后如启动路径变化，请同步更新客户端命令。

导航使用 `navigate`，参数可包含项目、任务、日期及 `gantt`、`table`、`milestones`、`day`、`month` 之一。`day` 和 `month` 另需 `calendar` 权限，可传日期和项目，不能传任务 `id`。日期使用 YYYY-MM-DD。仅显式导航会发出窗口定位事件。平移可传单个 id 或一组 ids，同一次请求不能兼用。

需要本人确认的操作也必须提供操作键与版本。申请返回 CONFIRM_REQUIRED、申请编号和有效期。完成、拒绝或超时后用原键、原版本和原参数重试查询结果。恢复只能从备份清单选择编号，不能指定文件路径。恢复成功后需重新授权。

### 桌面端重连（UI17）

已有授权的助手可以先启动。桌面端尚未打开时，连接进程只读检查本机授权和通道，支持握手、心跳和获准工具列表。项目数据仍由桌面端按当前工作区授权处理。完全退出 AXIS 后，助手不会自行打开窗口。

助手保持连接时，打开或重启 AXIS 后的下一次调用会自动尝试连接。找不到通道时，工具请求会在发送前按 40、80、160、320、640 毫秒的间隔重试。仍未连上会明确提示打开 AXIS，离线请求不会排队。若在发送后中断，请先核对执行结果，连接进程不会自动重放写操作。

首次换用新版时请在助手端重连一次，以便加载新的 `--mcp` 进程。若助手已禁用 AXIS 连接，需要在助手内重新启用。撤销授权后，自动重连不会恢复旧权限。

2026-12-22 在 Windows 隔离目录用合成授权验证。旧版在桌面未启动时握手退出，系统错误为 2。开发版 Release 使用同一个 stdio 进程先握手并列出工具，再两次启动独立桌面进程并调用 `list_projects`，两次均成功。每次退出桌面后调用均返回 -32000，stdio 进程仍存活。另有 [桌面进程测试](../../desktop/tests/mcp_reconnect.rs) 覆盖撤销和通道身份检查。尚未在小牧的真实升级会话中验证工具刷新。

### 轻量 MCP 专项

- 成功提交的工作区写入在 `changes` 中报告变动。普通条目返回 ID 和字段名，排序、进度、日期等提供 `before` 与 `after`。正文、附件等不复制内容，新增对象用 `created` 标识。批量比较初始和最终状态，单次最多列 200 项，超出时 `changesTruncated` 为 true，按 `affected` 回读。日历、视图等单独存储的内容按类别标记。旧回执重放仍使用原格式。
- 删除前调用 `trash_preview`，传 `id` 或 `ids`。返回去重后的 `rows`、`affected` 和授权内跨越选择范围的依赖及里程碑绑定 `related`。关联项不会跟随删除。预览不锁定内容，请使用返回的 `revision` 提交 `trash` 或批量操作。批量时只提交顶层条目，勿重复提交其子项。
- `duration` 的 `mode` 默认为 `calendar`，`work` 返回工作日数 `days` 及自然日数 `calendarDays`。首尾日期均计入，里程碑均为零。按个人大小周和手动调休计算，节假日需自行设置，不改变排期。
- 本地设置中的助手连接可刷新和复制最近 100 条桌面请求的时间、方法、结果及耗时。记录仅保存在服务内存，不含令牌和请求参数。未抵达桌面的请求不在其中。

### UI17 排序、字段和报错

- `tree_move` 对阶段、任务、已完成任务、里程碑使用相同顺序。传目标父级 `parent`。用 `before` 插到另一个同级条目前，用 `after` 插到其后，或传从 0 开始的 `index`。省略定位参数时追加到末尾。索引按移除当前条目后的完整列表计算，包括视图隐藏的条目。兼容桌面名称 `beforeId`、`afterId`。多个定位参数会被拒绝。
- 例子 `{"name":"tree_move","arguments":{"id":"M","parent":"P","before":"T","key":"move-M-before-T","revision":12}}`。批量内使用点号命令名 `tree.move`。核对顺序请读 `tree_list` 或未指定自定义排序的 `view_read`。改里程碑的日期才使用 `node_move`。跨项目先 `move_preview`，再带同一定位参数和返回的确认值调用 `move_commit`。
- `task_create` 和 `task_edit` 可传 `status` 为 `todo`、`doing`、`paused`，`priority` 为 `low`、`medium`、`high`，`owner` 为非空文本或 null，`progress` 为 0 到 100 的整数。要完成任务使用 `complete`，可用 `date` 或 `actualEnd` 指定实际完成日。恢复用 `reopen`。需要重复设置每日勾选时显式传布尔值 `checked`。
- `document_save` 使用完整的 `blocks` 数组，未设固定块数上限。每个顶层块需要 `type`。嵌套块采用相同类型规则。复选框需布尔值 `checked`，引用和附件需 `target`，链接需 `url`。单次传输上限为 16 MiB，包含协议封装。
- `INVALID` 返回字段路径、期望和说明，例如 `ops[1].progress` 或 `blocks[0].children[0].checked`。无法归因到单个字段时使用 `arguments`。版本过期返回 `CONFLICT` 和 `currentRevision`，重新读取并确认数据再改。权限错误只返回 `FORBIDDEN`，不披露对象详情。

### 批量编辑任务

勾选「编辑任务与文档」后，在 `tools/list` 中查找 `batch`。可用步骤列在 `inputSchema.properties.ops.items.properties.op.enum`。步骤用点号形式的核心操作名，例如 `task.edit`，参数与 `op` 同级。下例须换成真实条目 ID、最近读取的版本号和新的操作键。

```json
{"name":"batch","arguments":{"key":"edit-01","revision":12,"ops":[{"op":"task.edit","id":"T1","progress":60},{"op":"task.edit","id":"T2","owner":"小林"}]}}
```

同一批只写一个工作区版本。有一步失败，所有步骤回滚。多条任务统一移动相同天数用 `shift` 的 `ids` 和 `days`。分别改日期用 `resize`，单条依赖用 `dependency_set`。带排期新建和首次设置日期自动记录原始基线，无需额外调用 `freeze`。

开启 `agenda` 的 `properties` 后，可把 `field_list` 返回的字段 ID 数组传给 `customFields`。同一任务每天的工时在 `days[].items[]`，共同属性在 `properties[任务ID]`，自定义值在 `properties[任务ID].custom[字段ID].value`。附件只返回是否已添加。修改自定义值使用 `value_set`。

每日大纲显示 `properties[任务ID].priority` 的生效值，包含继承的优先级。若明确清空该字段，结果为 `null`。原有的 `days[].items[].priority` 仍表示条目自身设置。

`properties[任务ID].stage` 返回最近的所属阶段，包含 `id`、`name` 和项目内从零开始的顺序 `index`。子任务继承上级所属阶段，直接挂在项目下的任务没有阶段时返回 `null`。

### 外部助手示例 · 在每日大纲中记录并转换任务

以下是 `tools/call` 的 `params` 示例。先从 `list_projects` 获取项目 ID。示例假设用户授权了项目 A，读到的版本为 12，且对应日期的项目组为空。实际调用须使用当前版本，为每次新写入生成不同的键。

1. 通过 `agenda` 查看本周，按 `days[].date` 合并 `outline_get` 返回的 `groups`。两个查询都从指定日期开始，`count` 默认 1，最多 42 天。未估时的排期任务也会出现在清单中，`min` 为 `null`，不计入预计总时长。若两个版本不同，重新读取后再合并。

```json
{"name":"agenda","arguments":{"date":"2026-12-21","count":7,"properties":true}}
```

```json
{"name":"outline_get","arguments":{"date":"2026-12-21","count":7,"project":"A"}}
```

2. 写入当天的待办和一行子笔记。`rows` **完整替换**该日该组，空数组会清空该组。组内已有内容时应保留原行及顺序，再合并用户要求的修改。省略 `project` 仅适用于读取所有授权分组。空字符串表示随手记录，须有全项目和日历授权。

```json
{"name":"outline_save","arguments":{"date":"2026-12-22","project":"A","revision":12,"key":"example-add-1","rows":[
  {"id":"plan1","kind":"todo","depth":0,"text":"核对设备清单"},
  {"id":"memo1","kind":"note","depth":1,"text":"核对型号和数量"}
]}}
```

3. 用户明确要求创建任务时，使用保存回执的 `revision` 转换该行。来源组和目标项目都需在授权范围内。返回的 `id` 是新任务 ID。子笔记一同移动，原行改为任务引用。重新查询清单与大纲核对结果。

```json
{"name":"outline_promote","arguments":{"date":"2026-12-22","project":"A","rowId":"plan1","target":"A","revision":13,"key":"example-promote-1"}}
```

4. 仅在用户要求打开月历且已授予 `window` 和 `calendar` 时调用导航。

```json
{"name":"navigate","arguments":{"view":"month","date":"2026-12-22","project":"A"}}
```

每行都需组内唯一且稳定的 `id`、`text`、`depth` 和 `kind`。首行深度为 0，后续每次最多加深一级。类型支持 `todo`、`note`、`bullet`、`number`、`quote`、`h1`、`h2`、`h3`。手写行可带 `done`、`folded`、`min`、`actual`，工时单位为分钟。已有 `task` 的行保持顶层待办，文本为空，可带 `folded`，标题和投入从真实任务读取。当日勾选使用 `daily_check`。普通保存不创建项目任务。

本机连接或客户端中断后，使用完全相同的参数和键重试可取回原回执，不重复创建任务。收到 `CONFLICT` 时重新读取、合并并使用新键提交。`KEY_REUSE` 表示操作键已用于其他请求。
