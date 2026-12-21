# Daily outline quality review and repair Implementation Plan

**Goal:** 复核 UI11 的每日大纲、月历及 MCP，修复错写、交互承接、可访问性和可维护性问题，按确认的 A 稿验收。
**Architecture:** 沿用 React、Tauri、Rust、SQLite 与本机 stdio。界面按图形、Markdown、交互、月历和业务拆分。数据只由工作区命令提交。
**Tech Stack:** TypeScript strict、React 19、Rust、Playwright、WebView2。
**Spec:** [每日规范](../specs/2026-12-21-axis-daily-outline-design.md) 及 [交互规范第 8–10 节](../specs/2026-12-19-axis-ui-ux-design.md)。

## Global Constraints

用户已同意直接修复。沿用开发分支，UI11 在使用中，禁止操作其窗口或真实数据。仅用 D 盘隔离资料与缓存。只做专项测试，禁止完整性能长测和最终发布审查。不减少原有功能，不扩大 MCP 授权。无估时按最新决定全区间显示，显式零分钟仍隐藏。

## Review Focus

- 授权变化后的历史、重放及不可见锚点。
- 连续输入期间切换日期、分组变化、远端插入和批量嵌套。
- 输入法合成期间快捷键和焦点、拖动取消和重复行 ID。
- 动画途中反向切换和减少动态效果。
- 本机窗口与客户端在同一版本的往返。

### Task 1: Typed daily components

**Files:** ui/src/DailyOutline.jsx、DailyOutline.d.ts、useAgenda.ts 及拆分出的 TSX。
**Interfaces:** 真实 AgendaData/Row/Entry 类型贯穿组件，日期与大纲操作独立于渲染。保留用户确认稿的 DOM 与交互语义。
- [ ] 对旧代码做 strict 检查，定位缺失的类型边界。将 JSX 纳入 TSX 编译，移除外置声明。
- [ ] 拆分 SVG、日历和 Markdown 等边界，修复所有类型错误。不允许关闭检查。
- [ ] 运行 pnpm typecheck 和既有 daily-outline Playwright 测试。预期通过，提交。

### Task 2: Safe editing and navigation

**Files:** ui/src/DailyOutline.tsx、useAgenda.ts、Shell.tsx、e2e/daily-*.spec.ts。
**Interfaces:** 用日期、项目、行 ID 定位。导航携带项目，编辑保存仅影响对应分组。
- [ ] 先写失败回归，覆盖两组同 ID、输入法合成、远端重排及日期导航。校验真实回读和任务标题。
- [ ] 修复定位、保存冲突、计时及复核发现的异步状态问题。对输入/拖动操作保证层级合法。
- [ ] 运行每日专项，目标全部通过，复核后提交。

### Task 3: Daily records and MCP

**Files:** core/src、mcp/src、desktop/src 与相关测试。
**Interfaces:** agenda/outline.get/save/promote 及授权、历史、备份复用既有版本和幂等键。
- [ ] 独立审查 A、B、C，新增覆盖存在缺口的权限、未估时、撤销与数据完整性用例。
- [ ] 对确认问题先观察失败再修复。核查兼容性及角色边界。
- [ ] 运行 cargo test --workspace --locked --offline、Clippy。预期无新增问题，提交。

### Task 4: Motion and visual continuity

**Files:** ui/src/DailyOutline*.tsx、DailyOutline.css、Interaction.tsx、e2e/daily-motion.spec.ts。
**Interfaces:** 复用全局交互规范，模态弹窗正反向 Tab 循环，退出归还焦点，离场不挡操作。
- [ ] 先复现切换和键盘问题，逐帧测视图、日期、弹层、折叠、拖放、勾选、提示，覆盖普通与减少动效。
- [ ] 修正时长、阅读位置、打断、焦点、对比度和窄屏溢出。按 A 稿复核颜色及布局。
- [ ] Playwright 专项及截图，预期无空帧、穿透或键盘陷阱，提交。

### Task 5: Verification and handoff

**Files:** qa/verify-daily.ps1、docs/evidence/daily-outline-review.md。
**Interfaces:** D 盘合成工作区，独立凭据、真实打包程序，保留用户运行中的 UI11。
- [ ] 覆盖大量任务、深嵌套、快速编辑和项目限定导航，非长测。核对受影响视图和 MCP 反向回读。
- [ ] 运行 pnpm typecheck、Playwright 回归、打包、桌面联调，对照基线归档证据。
- [ ] 记录验证与限制，独立分支终审。重要问题修复后重新执行相应测试与打包，交付可安装版本。
