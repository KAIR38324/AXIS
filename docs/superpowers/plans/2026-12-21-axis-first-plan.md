# 首次排期自动基线 Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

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
- [ ] 在 `core/tests/auto_baseline.rs` 写失败测试，覆盖首次保存、模板及层级、撤销重做、重试、批量回滚和手动快照。
- [ ] 运行 `cargo test --locked --offline -p axis-core --test auto_baseline` 观察旧行为后实现，兼容旧项目和示范项目。
- [ ] 调整 c3、s6、f2、f3 旧期望并跑 core 回归。提交核心改动。

### Task 2 — MCP
**Interfaces**　`mcp/src/catalog.rs` 暴露同一比较命令，`mcp/tests` 经 RPC 验收。
- [ ] 先验证不传 base 的 compare 和按项目授权的手动 snapshot，确认旧 schema 的缺陷。
- [ ] 更新工具描述、可选参数和权限测试，运行 `cargo test -p axis-mcp --locked --offline`。提交 MCP 改动。

### Task 3 — 甘特图与交付
**Interfaces**　`ui/src/Baselines.tsx` 读取原有版本列表，`e2e/u4.spec.ts` 复验。
- [ ] 先在 Chrome 验证新增任务、日期偏差与手动快照切换，再完善提示，保留老数据补录。
- [ ] 运行类型检查、相关浏览器回归、Rust 工作区测试、Clippy 和真实安装包隔离 MCP 测试。提交 UI 改动。
- [ ] 完成独立代码审查，修复后复测。保存已核验 MSI，不热替换运行中的程序。
