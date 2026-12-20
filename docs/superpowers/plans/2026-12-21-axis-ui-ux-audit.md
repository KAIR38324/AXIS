# AXIS UI and UX Audit Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** 验收桌面端 V01–V09，修复动效、输入、总览和每日清单的体验缺口。
**Architecture:** Rust 一次写入真实排期与工时。React 共用总览和项目工作面，按状态与原生对话框边界做局部转场。Playwright 经真实 Host 验证，Windows 用隔离目录复核。
**Tech Stack:** Rust, Tauri, React, CSS, Playwright, Windows UI Automation
**Spec:** [UI v1](../specs/2026-12-19-axis-ui-ux-design.md) · [方案 B](../specs/2026-12-21-axis-overview.md)

## Global Constraints
当前安装只读。D 盘隔离缓存。只执行 UI 功能测试，排除 Q4 长测、Q5 发布。遵循原规范并以本轮确认的 B 为准。每步限域提交。

## Review Focus
- 本地日期跨年、休息日和重试导入，工时不能被重复计入。
- 总览不能吞掉项目选择或原有列、依赖、基线与详情入口。
- 异步覆盖、快速切换及离场残影不能阻塞输入、泄漏正文或丢失焦点。
- 缩放和密度改变保留定位，拖动释放不能闪回旧位置，减弱动态跳过脚本位移。
- 使用独立合成数据；不覆盖当前安装、用户数据和暂停的性能工作。

### Task A1: 一次导入与当日工时
- [ ] 扩展 desktop/tests/demo.rs，运行 `cargo test --offline -p axis-desktop --test demo`。Expected: 旧版只返回一个项目，无法给出当天工时。
- [ ] 修改 core/src/demo.rs 与 lib.rs，按本地日期偏移，三项目一次写入，保留原始快照和依赖。用可复现日期核验休息日、跨年、幂等与重开。
- [ ] 同一命令重跑。Expected: 全绿，提交示范数据修复。

### Task A2: 默认总览和入口 B
- [ ] 在 e2e/connect.spec.ts 增加无干预启动、切换与我的一天测试，运行 `pnpm exec playwright test e2e/connect.spec.ts --workers=1`。Expected: 当前默认单项目或缺少切换入口。
- [ ] 在 ui/src/Shell.tsx、Portfolio.tsx、Today.tsx、base.css 等接通默认总览、首屏、切换、日期与工时。调整 e2e/fixtures.ts 的单项目用例使其显式选择该项目，保留多项目回归。
- [ ] 同一命令重跑。Expected: 通过，提交入口与回归测试。

### Task A3: 动效、焦点和细节
- [ ] 在 e2e/audit.spec.ts 实测提示、浮层、焦点、回稳、密度、日期和减弱动态，运行 `pnpm exec playwright test e2e/audit.spec.ts --workers=1`。Expected: 原实现缺少规范规定的局部反馈。
- [ ] 修改 ui/src 下的共享动效、浮层、快捷键、时间条与时间轴。核查组件与图标同源，验证连续操作和取消。按实际失败补测试。
- [ ] 同一命令重跑。Expected: 通过，提交修复和测试。

### Task A4: V01–V09 集成与桌面复验
- [ ] 执行 `pnpm typecheck` 和 `pnpm exec playwright test e2e --workers=1`，逐项检查验收记录。Expected: 无回归，对发现的差异先复现再修复。
- [ ] `pnpm desktop build` 并以 qa/verify-feature.ps1 验证新 EXE。Expected: 隔离实例能从空库到三项目总览与我的一天，窄窗截图、重启成功。
- [ ] 归档独立测试文件与验收记录，提交后运行 `pnpm exec playwright test e2e/audit.spec.ts e2e/connect.spec.ts e2e/motion.spec.ts e2e/q2.spec.ts --workers=1`。Expected: 通过。
