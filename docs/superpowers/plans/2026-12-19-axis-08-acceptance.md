# AXIS 08 · 安装包与端到端验收 Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** 用隔离的 Windows 正式构建和完整样本核对首版 18 项验收，不发布任何软件。

**Architecture:** 用正式包验证平台行为，用浏览器测试复查已批准的视觉语义，用同一份验收表连接证据。不能把样例验证替代真实产品实测。

**Tech Stack:** Windows 隔离用户、候选安装工具、Rust、Playwright、PowerShell 与本机 LifeOS。

**Spec:** [产品规范 v1.0](../specs/2026-12-19-axis-product-design.md) · [UI/UX v1.0](../specs/2026-12-19-axis-ui-ux-design.md) · [总览与共用契约](2026-12-19-axis-windows.md)

## Global Constraints

- Windows 优先、单人单机、本地数据、离线可用，关闭窗口可驻留托盘，完全退出停止全部服务。
- 只允许本机 MCP，无内置 AI、云同步或自动负荷预警。原始基线不可覆盖，人工与 MCP 共用变更规则。
- 依赖全部前卷。产品 §13，UI §10。10,000 条任务、100,000 条变更、无大附件。任何缺失证据都标为未验证。
- 计划待执行。获准后从仓库根目录逐项运行。每项先验证失败原因，再做最小改动，按路径提交。

## Review Focus

- R1 · Q1　干净 Windows 用户断网首启、中文目录和重复启动，不能漏装运行依赖。
- R2 · Q2　窄窗叠加高缩放与减弱动态，标题、焦点和短条仍可达。
- R3 · Q3　换机还原，附件缺失及旧客户端授权不得污染新工作区。
- R4 · Q4　窗口隐藏后渲染子进程仍占内存，不能仅统计主进程。
- R5 · Q5　缺真实客户端记录、无许可说明或缺验收项时，不给出可发布结论。

---

## 文件与依赖

复用 D1 的 Rig 与 U1 的 w。PowerShell 仅在隔离测试用户中操作合成数据。测量记录放在 output/acceptance，原始备份、可执行文件、用户资料与凭据不提交。验收文档包含环境、构建来源、预期、观察值与可重复路径。

| 任务 | 文件与职责 | 验证文件 |
| --- | --- | --- |
| Q1 | 验证离线安装与生命周期 · `desktop/tauri.conf.json`、`desktop/src/update.rs`、`desktop/src/lib.rs`、`qa/offline.ps1`、`docs/evidence/windows.md` | `qa/offline.Tests.ps1` |
| Q2 | 键盘与多尺寸回归 · `docs/evidence/visual.md`、`ui/src/base.css` | `e2e/q2.spec.ts` |
| Q3 | 换机恢复与同效改期 · `docs/evidence/restore.md`、`desktop/tests/support/roundtrip.rs` | `desktop/tests/q3.rs` |
| Q4 | 性能预算与资源采集 · `qa/perf.ps1`、`docs/evidence/performance.md` | `qa/perf.Tests.ps1` |
| Q5 | 汇总许可与首版证据 · `qa/review.ts`、`docs/evidence/acceptance.md`、`docs/evidence/notice.md` | `qa/review.test.ts` |

## 实施任务

### Task Q1: 验证离线安装与生命周期

**Files:** Create `desktop/src/update.rs`、`qa/offline.ps1`、`docs/evidence/windows.md`　Modify `desktop/tauri.conf.json`、`desktop/src/lib.rs`　Test `qa/offline.Tests.ps1`

**Interfaces:**
- Consumes: D1 Host、D2 transition、D5 update.check。
- Produces: `update.rs` 的 `check_update()->Result<Value,Fault>` 与 `qa/offline.ps1 -Installer <path>`，生成 offline.json。

- [ ] **准备**　在授权的隔离用户下准备 Pester。先以零写入者负样本验证断言。
- [ ] **写失败测试**　`q1`，在上列测试文件覆盖 R1。

```powershell
$r = Get-Content -LiteralPath 'output/acceptance/offline.json' -Raw | ConvertFrom-Json
$r.offlineLaunch | Should -BeTrue
$r.writers | Should -Be 1
$r.afterQuit | Should -Be 0
```

- [ ] **红灯**　`Invoke-Pester -Path qa/offline.Tests.ps1`，预期 Tests Failed 大于 0，负样本的写入者数量不等于 1。
- [ ] **最小实现**　在隔离 Windows 环境补全安装、离线运行依赖检查及由用户确认的更新入口。首次启动无账号，登录启动默认关，更新源不可用不阻塞。
- [ ] **构建**　运行 `pnpm build` 和 `pnpm desktop build`，产物包含可运行的 Windows 安装包。
- [ ] **实机复测**　运行 `./qa/offline.ps1 -Installer $env:AXIS_INSTALLER`，变量指向本轮构建的安装包。记录中文目录、断网首启、托盘计时、重复启动、完整退出、重新启动和更新取消。
- [ ] **绿灯**　`Invoke-Pester -Path qa/offline.Tests.ps1`，预期 Tests Failed: 0，三项断言均被执行。
- [ ] **提交**

```powershell
$paths = "desktop/tauri.conf.json desktop/src/update.rs desktop/src/lib.rs qa/offline.ps1 docs/evidence/windows.md qa/offline.Tests.ps1".Split(" ")
git add -- $paths
git commit --only -m "Q1 验证离线安装与生命周期" -- $paths
```

### Task Q2: 键盘与多尺寸回归

**Files:** Create `docs/evidence/visual.md`　Modify `ui/src/base.css`　Test `e2e/q2.spec.ts`

**Interfaces:**
- Consumes: U1–U6、W1–W5 共用 w 和 UI §10。
- Produces: `e2e/q2.spec.ts` 是 T13 的可重复断言，visual.md 记录 Windows 原生窗口对照。

- [ ] **写失败测试**　`q2`，在上列测试文件覆盖 R2。

```ts
await page.setViewportSize({width:985,height:889})
await page.emulateMedia({reducedMotion:"reduce"}); await w.open("month")
await page.getByTestId("bar-ONE").focus()
await page.keyboard.press("ArrowRight")
await expect(page.getByTestId("bar-ONE")).toBeFocused()
```

- [ ] **红灯**　`pnpm exec playwright test e2e/q2.spec.ts`，预期 FAIL，关闭动效后键盘改期导致焦点丢失。
- [ ] **最小实现**　按 UI V01–V09 补充实测覆盖，修正能够复现的布局和焦点偏差。通过的项只记录证据，不能为获得红灯故意破坏布局。
- [ ] **绿灯**　`pnpm exec playwright test e2e/q2.spec.ts`，预期 passed，0 failed，本项全部断言通过。
- [ ] **核对交付物**　实机复核 1440、1280、985、390 宽，80%、100%、125%、150%、200% 放大，正文 4.5∶1、控件与焦点 3∶1。拖动来回跨日、取消与高对比度标签均留证据。
- [ ] **提交**

```powershell
$paths = "docs/evidence/visual.md ui/src/base.css e2e/q2.spec.ts".Split(" ")
git add -- $paths
git commit --only -m "Q2 键盘与多尺寸回归" -- $paths
```

### Task Q3: 换机恢复与同效改期

**Files:** Create `docs/evidence/restore.md`、`desktop/tests/support/roundtrip.rs`　Test `desktop/tests/q3.rs`

**Interfaces:**
- Consumes: D4 restore、F5 attachment.list、M5 navigate、C5 undo。
- Produces: `roundtrip.rs` 的 `roundtrip(missing_link:bool)->Value`，隔离两份本机目录并重走 T03、T11、T12、T14。

- [ ] **写失败测试**　`q3`，在上列测试文件覆盖 R3。

```rust
let result=roundtrip(true);
assert_eq!(result["missingLinks"],1);
assert_eq!(result["oldClientAllowed"],false);
assert!(result["manualDiff"].is_object());
assert_eq!(result["manualDiff"],result["mcpDiff"]);
assert_eq!(result["afterUndoEnd"],"2026-12-06");
```

- [ ] **红灯**　`cargo test -p axis-desktop --test q3`，预期 FAIL，换机恢复后旧客户端仍有效或两种入口改期结果不等。
- [ ] **最小实现**　用真实托管附件和一条失联外链恢复至第二目录。核对快照、正文、逐日投入、失效授权和旧回执。比较两入口归一化后的实际业务差异，忽略时间与来源。
- [ ] **绿灯**　`cargo test -p axis-desktop --test q3`，预期 test result: ok，0 failed，本项全部断言通过。
- [ ] **核对交付物**　新 Windows 用户恢复完整备份，记录外部文件未被删除、损坏包未覆盖当前库、旧凭据不可用。用真实 LifeOS 再验重复请求和撤销。
- [ ] **提交**

```powershell
$paths = "docs/evidence/restore.md desktop/tests/support/roundtrip.rs desktop/tests/q3.rs".Split(" ")
git add -- $paths
git commit --only -m "Q3 换机恢复与同效改期" -- $paths
```

### Task Q4: 性能预算与资源采集

**Files:** Create `qa/perf.ps1`、`docs/evidence/performance.md`　Test `qa/perf.Tests.ps1`

**Interfaces:**
- Consumes: V5 采样口径及 Q1 正式包。
- Produces: `qa/perf.ps1 -Exe <path> -Seed 10000` 生成 perf.json，时间单位 ms，内存 MB，含进程明细。

- [ ] **准备**　以漏记渲染子进程的负样本验证脚本判定，使用隔离的 output/acceptance/perf.json。
- [ ] **写失败测试**　`q4`，在上列测试文件覆盖 R4。

```powershell
$m = Get-Content -LiteralPath 'output/acceptance/perf.json' -Raw | ConvertFrom-Json
$m.allProcesses | Should -BeTrue
$m.queryP95 | Should -BeLessOrEqual 50
$m.mcpP95 | Should -BeLessOrEqual 100
$m.windowMb | Should -BeLessOrEqual 250
$m.trayMb | Should -BeLessOrEqual 80
$m.mcpP95 | Should -BeGreaterThan 0
$m.queryP95 | Should -BeGreaterThan 0
```

- [ ] **红灯**　`Invoke-Pester -Path qa/perf.Tests.ps1`，预期 Tests Failed 大于 0，allProcesses 为 false。
- [ ] **最小实现**　区分冷启动、常规查询、批量、窗口和托盘阶段。记录进程树、共享页口径、长帧与原始采样。预算未达时保留结果，重测或提交取舍。
- [ ] **采集**　运行 `./qa/perf.ps1 -Exe $env:AXIS_EXE -Seed 10000`，使用 V1 的 100,000 条变更。预热 5 分钟，正常交互 10 分钟，峰值另测。
- [ ] **绿灯**　`Invoke-Pester -Path qa/perf.Tests.ps1`，预期 Tests Failed: 0 且读取本轮正式包数据。
- [ ] **核对交付物**　登记安装包 ≤15 MB、后台就绪 ≤1 秒、可操作 ≤2 秒、窗口 ≤250 MB、托盘 ≤80 MB、拖动与滚动 60 FPS 参考值和实测差异。
- [ ] **提交**

```powershell
$paths = "qa/perf.ps1 docs/evidence/performance.md qa/perf.Tests.ps1".Split(" ")
git add -- $paths
git commit --only -m "Q4 性能预算与资源采集" -- $paths
```

### Task Q5: 汇总许可与首版证据

**Files:** Create `qa/review.ts`、`docs/evidence/acceptance.md`、`docs/evidence/notice.md`　Test `qa/review.test.ts`

**Interfaces:**
- Consumes: V5 决策表和前卷实际验收记录。
- Produces: `qa/review.ts` 导出 `ready(ids:string[],client:boolean,licenses:boolean):boolean`，三者均完整才可建议验收。

- [ ] **写失败测试**　`q5`，在上列测试文件覆盖 R5。

```ts
const ids=Array.from({length:18},(_,i)=>"T"+String(i+1).padStart(2,"0"))
expect(ready(ids.slice(1),true,true)).toBe(false)
expect(ready(ids,false,true)||ready(ids,true,false)).toBe(false)
expect(ready(ids,true,true)).toBe(true)
```

- [ ] **红灯**　`pnpm exec vitest run qa/review.test.ts`，预期 FAIL，缺失一个必测编号时仍允许给出可验收结论。
- [ ] **最小实现**　验收表只收录实测通过的唯一编号。逐条检查直接与传递依赖、再分发说明及真实 LifeOS 结果。任何缺口列出复现与影响，禁止用样例填充通过项。
- [ ] **绿灯**　`pnpm exec vitest run qa/review.test.ts`，预期 passed，0 failed，本项全部断言通过。
- [ ] **核对交付物**　从根运行 `cargo test --workspace`、`pnpm typecheck`、`pnpm exec playwright test e2e` 和前卷实机检查。acceptance.md 对照 T01–T18、UI V01–V09、性能预算、回退与未解决问题。验收不自动发布。
- [ ] **提交**

```powershell
$paths = "qa/review.ts docs/evidence/acceptance.md docs/evidence/notice.md qa/review.test.ts".Split(" ")
git add -- $paths
git commit --only -m "Q5 汇总许可与首版证据" -- $paths
```
