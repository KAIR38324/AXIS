# 首次排期自动基线 Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [x]`) syntax for tracking.

**Goal**　第一次排期即保存对照日期，后续改期只更新偏差。

**Architecture**　Rust 写入事务检查变更前后的计划。原始版本按项目复用，撤销只回退任务状态并保留不可变的首排记录。UI 和 MCP 共用比较逻辑。

**Tech Stack**　Rust、rusqlite、React、TypeScript、Playwright、MCP stdio。

**Spec**　[设计](../specs/2026-12-21-axis-first-plan-design.md)

## Global Constraints
只使用原有快照表。手动快照保持封存，原始日期不可覆盖。保留原有操作权限、备份和 UI 样式。构建和验证使用 D 盘隔离数据。安装包上限 30 MB。

## Review Focus
- 只有实际提交的排期才生成记录，预览、失败、重试没有额外记录。
- 首次带日期新建、稍后排期、清空重排和任务嵌套使用一致的日期。
- 调整同一项目其他条目不改变历史快照。
- 撤销新建不能被自动快照阻塞，重做恢复原日期。
- 项目级授权不会通过比较或快照操作越界。

### Task 1 — 核心写入与历史
**Interfaces**　`core/src/commit.rs` 的事务、`core/src/baseline.rs` 的原始版本、`core/src/history.rs` 的补偿操作。
- [x] 在 `core/tests/auto_baseline.rs` 写失败测试，覆盖首次保存、模板及层级、撤销重做、重试、批量回滚和手动快照。
- [x] 运行 `cargo test --locked --offline -p axis-core --test auto_baseline` 观察旧行为后实现，兼容旧项目和示范项目。
- [x] 调整 c3、s6、f2、f3 旧期望并跑 core 回归。提交核心改动。

### Task 2 — MCP
**Interfaces**　`mcp/src/catalog.rs` 暴露同一比较命令，`mcp/tests` 经 RPC 验收。
- [x] 先验证不传 base 的 compare 和按项目授权的手动 snapshot，确认旧 schema 的缺陷。
- [x] 更新工具描述、可选参数和权限测试，运行 `cargo test -p axis-mcp --locked --offline`。提交 MCP 改动。

### Task 3 — 甘特图与交付
**Interfaces**　`ui/src/Baselines.tsx` 读取原有版本列表，`e2e/u4.spec.ts` 复验。
- [x] 先在 Chrome 验证新增任务、日期偏差与手动快照切换，再完善提示，保留老数据补录。
- [x] 运行类型检查、相关浏览器回归、Rust 工作区测试、Clippy 和真实安装包隔离 MCP 测试。提交 UI 改动。
- [x] 完成独立代码审查，修复后复测。保存已核验 MSI，不热替换运行中的程序。

### Task 4 — 追加的本地设置 UI
**Interfaces**　遵循既定 [AXIS UI 规范](../specs/2026-12-19-axis-ui-ux-design.md)，复用 Preferences、Access 和 BaselineStyles 的状态与现有命令。
- [x] 在 `e2e/settings.spec.ts` 先覆盖入口、键盘切换、备份预览、窄屏、授权隐私和保留未保存输入。
- [x] 以常规、数据与备份、助手连接三个面板整理功能，基线样式直接预览。使用标准弹层、图标和减弱动画规则。覆盖原有授权与退出路径。
- [x] 对照截图验证开始页、项目页和窄窗口布局。用最终 UI 重新打包，统一执行第三步的交付审查。

### Task 5 — 追加的双向依赖展示和快捷解除
**Interfaces**　复用 dependency.set，B 记录前置 A，在 A 上派生后续 B。两个入口执行同一条变更，保留冲突红线。
- [x] 先写失败测试，覆盖建立、普通重复、Ctrl 重连、Esc、中间节点、多依赖、条目两端的展示和详情解除。
- [x] 调整 Dependencies、Portfolio、Details 和样式。对过滤、折叠、跨项目、刷新后的显示进行复核。执行最终回归和统一交付。
- [x] 对照 MCP 实际权限和核心操作清单公开批量编辑参数，提供示例并说明日期平移与单独解除依赖的入口。保持原有写入范围。

### Task 6 — 追加的每日大纲任务属性
**Interfaces**　agenda 可选返回任务属性，复用甘特图的原始基线和结束日期偏差。DailyOutline 的显示偏好仅保存于本机。
- [x] 先覆盖未估时任务、移动日期、旧任务、项目授权、保存偏好和窄屏编辑，再接入所属项目、原始基线、偏差、状态、负责人、优先级、进度、当前排期和原有工时开关。
- [x] 对照桌面及窄窗口截图复核，回归大纲与日历，使用打包程序验证 MCP，保留用户数据。
- [x] 允许勾选实际自定义字段，依照稳定 ID 区分同名字段、继承和项目范围。支持打开详情修改，空值、0、未勾选和字段归档分别测试。

### Task 7 — 追加的未完成总览与甘特图任务列调整
- [x] 保持原总览默认状态，提供一键未完成筛选，保留项目与阶段，隐藏已完成任务和空组。验证切换、状态更新及还原。
- [x] 任务名称右边界支持拖动、键盘调节和双击重置。收起左侧任务区让出时间轴空间，展开恢复宽度。验证窄窗口、依赖连线和时间轴对齐。

### Task 8 — 追加的任务详情退出体验
- [x] 详情底部增加关闭动作，右上角、底部和 Esc 共用真实抽屉逆向退出动画。保留日志草稿确认、失焦保存和焦点恢复，不复制表单内容，支持减弱动态效果。
