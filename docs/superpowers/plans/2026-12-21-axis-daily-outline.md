# AXIS Daily outline Implementation Plan

**Goal** 还原 A 稿，在本机安全保存每日大纲，供应用与已授权 MCP 共用。
**Architecture** React 保留现有 Shell，读取 Rust 每日清单，用大纲中的 task 引用合并实时项。独立存储每个日期与项目的手写内容及顺序。沿用统一事务、修订、历史和窗口事件。
**Tech Stack** React 19、TypeScript、Rust、Tauri、SQLite、stdio MCP。
**Spec** [确认稿设计](../specs/2026-12-21-axis-daily-outline-design.md)

## 共享约定
- daily 保持兼容。新读命令 agenda 传 {date,count}（1 至 42，默认 1），返回 {days:[{date,items,total,...}],revision}，每天与 daily(details:true) 一致。
- outline.get 传 {date,count?,project?} 返回 {groups:[{date,project,rows}],revision}，省略 project 读取所有授权分组，个人分组 project 为空字符串。outline.save 写 {date,project,rows}，完整替换该组。outline.promote 写 {date,project,rowId,target}，将原分组中该行及子树移至目标项目，创建当日项目任务并改为关联行，返回 {id}。
- rows 是有序数组，行含 id、text、kind、depth，kind 属于 todo/note/bullet/number/quote/h1/h2/h3。可选 done、folded、min、actual。项目任务占位行额外有 task 为真实 ID、depth=0、kind=todo、text 为空，标题和工时只读真实数据。
- MCP 工具依次命名 agenda、outline_get、outline_save、outline_promote。复用 calendar、write、项目授权、key 和 revision。navigate 扩展 month。

## 实施与验证
- [x] A 在 core/tests 增加并先跑无工时与跨天测试，修改 daily.rs、allocation.rs、shift.rs，新实现 agenda，复验旧测试。
- [x] B 在 core/tests 先覆盖大纲写回和跨范围拒绝，新增 outline.rs 并在 store/commit/history/lib 接入，A 负责 daily.rs，B 负责在 lib.rs 分发 agenda。验证撤销、转换与重开。
- [x] C 在 mcp/tests 先验证目录与授权，再接入四工具及导航，更新能力文档。验证受限项目不会读写其他分组。
- [x] D 在 e2e 下建立大纲、月历、编辑持久化回归。实现 Today、Shell、样式，保留原工时操作和授权事件。验证测试驱动和真实原型的视觉一致性。
- [x] 运行 pnpm typecheck、cargo test、Playwright 专项，检查失败原因并修正。用 D 盘缓存构建 MSI。独立数据试运行，正常退出旧版后备份、安装、保留桌面链接并比对数据。无需完整性能长测或最终发布审查。

[桌面与 MCP 验收记录](../../evidence/daily-outline.md)
