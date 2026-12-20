# AXIS 本机 MCP 能力目录

对应产品设计第 09 节。传输使用 stdio，凭据来自本机设置。打开 AXIS 后才可连接。首次配置默认只读，范围限于用户选中的项目。客户端可通过 `tools/list` 查看自己的子集及参数模式。表中问号表示可选。所有调用都重新验证授权。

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
| 项目与组织 | `template_save` | `template.save` | source ?id ?name ?project | structure | 保存模板 · 提交并记录历史 |
| 项目与组织 | `template_apply` | `template.apply` | id target ?start ?name ?includeAttachments ?includeExternal | structure | 从模板复制 · 提交并记录历史 |
| 项目与组织 | `archive` | `archive` | id | write | 归档 · 提交并记录历史 |
| 项目与组织 | `unarchive` | `unarchive` | id | write | 取消归档 · 提交并记录历史 |
| 任务与阶段 | `tree_list` | `tree.list` | ?projects ?sets ?offset ?limit | read | 查看任务树 · 只读 |
| 任务与阶段 | `get` | `get` | id | read | 查看条目 · 只读 |
| 任务与阶段 | `rollup` | `rollup` | id | read | 汇总子项 · 只读 |
| 任务与阶段 | `stage_create` | `stage.create` | name project | write | 新建阶段 · 提交并记录历史 |
| 任务与阶段 | `stage_edit` | `stage.edit` | id name | write | 编辑阶段 · 提交并记录历史 |
| 任务与阶段 | `task_create` | `task.create` | name parent ?start ?end ?owner ?priority ?status | write | 新建任务 · 提交并记录历史 |
| 任务与阶段 | `task_edit` | `task.edit` | id ?name ?owner ?priority ?status ?progress | write | 编辑任务 · 提交并记录历史 |
| 任务与阶段 | `rename` | `rename` | id name | write | 重命名 · 提交并记录历史 |
| 任务与阶段 | `tree_move` | `tree.move` | id parent ?before | write | 排序或改父级 · 提交并记录历史 |
| 任务与阶段 | `move_preview` | `move.preview` | id target | read | 预览跨项目移动 · 只读 |
| 任务与阶段 | `move_commit` | `move.commit` | id target confirm | write | 按预览移动 · 提交并记录历史 |
| 任务与阶段 | `batch` | `batch` | ops | write | 原子批量操作_每步含核心op与平铺参数 · 提交并记录历史 |
| 任务与阶段 | `trash` | `trash` | id | write | 移入回收站 · 提交并记录历史 |
| 任务与阶段 | `restore` | `restore` | id | write | 从回收站恢复 · 提交并记录历史 |
| 日期和关系 | `preview` | `preview` | ?id ?ids ?action ?days ?start ?end | read | 预览改期 · 只读 |
| 日期和关系 | `shift` | `shift` | days ?id ?ids ?confirm | write | 整组或单项平移 · 提交并记录历史 |
| 日期和关系 | `resize` | `resize` | id ?start ?end ?edge ?date | write | 调整任务时段 · 提交并记录历史 |
| 日期和关系 | `unschedule` | `unschedule` | id | write | 取消排期 · 提交并记录历史 |
| 日期和关系 | `override_parent` | `override.parent` | id ?range ?progress | write | 指定父任务汇总值 · 提交并记录历史 |
| 日期和关系 | `clear_parent` | `clear.parent` | id field | write | 恢复自动汇总 · 提交并记录历史 |
| 日期和关系 | `node_list` | `node.list` | ?project ?parent | read | 里程碑列表 · 只读 |
| 日期和关系 | `node_create` | `node.create` | parent name ?date | write | 新建里程碑 · 提交并记录历史 |
| 日期和关系 | `node_bind` | `node.bind` | id target edge | write | 绑定任务边界 · 提交并记录历史 |
| 日期和关系 | `node_detach` | `node.detach` | id | write | 取消绑定 · 提交并记录历史 |
| 日期和关系 | `node_move` | `node.move` | id date | write | 移动里程碑 · 提交并记录历史 |
| 日期和关系 | `node_edit` | `node.edit` | id name | write | 编辑里程碑 · 提交并记录历史 |
| 日期和关系 | `dependency_set` | `dependency.set` | id target ?enabled | write | 设置依赖 · 提交并记录历史 |
| 计划快照 | `compare` | `compare` | id base | read | 比较基线 · 只读 |
| 计划快照 | `freeze` | `freeze` | project base | baseline | 冻结原始基线 · 只追加，保持承诺 |
| 计划快照 | `snapshot` | `snapshot` | project base name | baseline | 保存快照 · 只追加，保持承诺 |
| 计划快照 | `supplement` | `supplement` | id base | baseline | 补录缺失项 · 只追加，保持承诺 |
| 个人时间 | `day` | `day` | date ?settings ?count | calendar | 查询工作日 · 只读 |
| 个人时间 | `duration` | `duration` | end ?start ?kind | calendar | 计算工期 · 只读 |
| 个人时间 | `daily` | `daily` | date | calendar | 每日清单 · 只读 |
| 个人时间 | `allocation` | `allocation` | id | calendar | 查看分配 · 只读 |
| 个人时间 | `timer_resumeCheck` | `timer.resumeCheck` | — | calendar | 查看计时状态 · 只读 |
| 个人时间 | `calendar_set` | `calendar.set` | weekStart anchor anchorWeek big small | write+calendar | 配置大小周 · 提交并记录历史 |
| 个人时间 | `calendar_override` | `override` | date ?work ?available ?reset | write+calendar | 调休例外 · 提交并记录历史 |
| 个人时间 | `allocate` | `allocate` | id min | write+calendar | 分配预计分钟 · 提交并记录历史 |
| 个人时间 | `lock` | `lock` | id date min | write+calendar | 锁定投入 · 提交并记录历史 |
| 个人时间 | `unlock` | `unlock` | id date | write+calendar | 解除锁定 · 提交并记录历史 |
| 个人时间 | `block_set` | `block.set` | id date slots | write+calendar | 安排时间段 · 提交并记录历史 |
| 个人时间 | `block_remove` | `block.remove` | id date | write+calendar | 移除时间段 · 提交并记录历史 |
| 个人时间 | `daily_check` | `daily.check` | id date | write+calendar | 每日勾选 · 提交并记录历史 |
| 个人时间 | `complete` | `complete` | id ?date | write | 标记完成 · 提交并记录历史 |
| 个人时间 | `reopen` | `reopen` | id | write | 重新开启 · 提交并记录历史 |
| 个人时间 | `actual_add` | `actual.add` | id date minutes | write+calendar | 记录实际投入 · 提交并记录历史 |
| 个人时间 | `actual_correct` | `actual.correct` | id entryId minutes | write+calendar | 修正实际工时 · 提交并记录历史 |
| 个人时间 | `timer_start` | `timer.start` | id | write+calendar | 开始计时 · 提交并记录历史 |
| 个人时间 | `timer_stop` | `timer.stop` | — | write+calendar | 停止计时 · 提交并记录历史 |
| 字段和视图 | `field_list` | `field.list` | project ?includeArchived | read | 字段结构 · 只读 |
| 字段和视图 | `value_get` | `value.get` | id field | read | 读取属性 · 只读 |
| 字段和视图 | `color_resolve` | `color.resolve` | id field ?colors | read | 解析颜色 · 只读 |
| 字段和视图 | `view_list` | `view.list` | — | read | 已存视图 · 只读 |
| 字段和视图 | `view_read` | `view.read` | ?id ?project ?projects ?kind ?where ?group ?columns ?date | read | 打开视图数据 · 只读 |
| 字段和视图 | `field_define` | `field.define` | name type inherit ?project ?options | structure | 定义属性 · 提交并记录历史 |
| 字段和视图 | `field_edit` | `field.edit` | field ?name ?options ?inherit | structure | 编辑字段选项 · 提交并记录历史 |
| 字段和视图 | `field_archive` | `field.archive` | field | structure | 停用字段 · 提交并记录历史 |
| 字段和视图 | `field_convert` | `field.convert` | field type ?options | structure | 转换字段类型 · 本机逐次确认，先核对差异和不可撤销部分 |
| 字段和视图 | `value_set` | `value.set` | id field value | write | 赋予属性 · 提交并记录历史 |
| 字段和视图 | `view_save` | `view.save` | name ?id ?kind ?project ?projects ?where ?columns ?group | write | 保存筛选和显示列 · 提交并记录历史 |
| 字段和视图 | `view_copy` | `view.copy` | id newId name | write | 复制视图 · 提交并记录历史 |
| 字段和视图 | `view_delete` | `view.delete` | id | write | 删除视图 · 提交并记录历史 |
| 内容与资料 | `search` | `search` | ?text ?project ?scope ?browse ?limit ?offset | read | 搜索可见内容 · 只读 |
| 内容与资料 | `document_get` | `document.get` | id | read | 读取正文和记录 · 只读 |
| 内容与资料 | `reference_list` | `reference.list` | id | read | 查询反向引用 · 只读 |
| 内容与资料 | `attachment_list` | `attachment.list` | id | read | 查看附件元数据 · 只读 |
| 内容与资料 | `get_attachment` | `get_attachment` | id ?offset ?length | files | 分段读取托管附件_base64 · 只读 |
| 内容与资料 | `document_save` | `document.save` | id blocks | write | 保存正文 · 提交并记录历史 |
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

M2 登记 9 个领域、91 个工具名。M3 验证普通写入和连带授权，M4 验证本机审批，M5 验证显式导航和客户端往返。每个工具按权限筛选，授权决定客户端可见数量。详见[通用客户端实测](lifeos.md)。测试覆盖关键路径，未逐一实测所有参数组合。

## 客户端使用

在设置中选择「本机 MCP → 连接助手」，输入客户端名称，勾选项目和操作。复制一次性显示的配置到本机助手的 stdio 配置中，妥善保护其中的环境变量。重发同名配置会使旧凭据失效。安装包升级后如启动路径变化，请同步更新客户端命令。

导航使用 `navigate`，参数可包含项目、任务、日期及 `gantt`、`table`、`milestones`、`day` 之一。日期使用 YYYY-MM-DD。仅显式导航会发出窗口定位事件。平移可传单个 id 或一组 ids，同一次请求不能兼用。

需要本人确认的操作会返回 CONFIRM_REQUIRED、申请编号和有效期。完成、拒绝或超时后以原键和原参数重试查询结果。未指定键时系统分配临时键，客户端要重试时应主动提供操作键与版本。恢复只能从备份清单选择编号，不能指定文件路径。恢复成功后需重新授权。
