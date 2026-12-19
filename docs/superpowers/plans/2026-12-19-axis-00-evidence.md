# AXIS 00 · M0 本机可行性与选型 Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** 用同一批合成项目证明时间轴、事务、真实客户端与托盘预算是否可同时满足。

**Architecture:** 只在 lab 内做隔离验证，证据保存在 docs/evidence，任何样例都不直接作为产品代码。旧调研的技术方案字母与已选的桌面方案 A 无关。

**Tech Stack:** 候选为 Rust、SQLite、Tauri 2、React、TypeScript、Playwright、Vitest、MCP SDK。精确版本和许可待取证，不声明已安装。

**Spec:** [产品规范 v1.0](../specs/2026-12-19-axis-product-design.md) · [UI/UX v1.0](../specs/2026-12-19-axis-ui-ux-design.md) · [总览与共用契约](2026-12-19-axis-windows.md)

## Global Constraints

- Windows 优先、单人单机、本地数据、离线可用，关闭窗口可驻留托盘，完全退出停止全部服务。
- 只允许本机 MCP，无内置 AI、云同步或自动负荷预警。原始基线不可覆盖，人工与 MCP 共用变更规则。
- 对应产品 §02、09、13 与 UI §06、08。仅在明确批准 M0 后执行。真实 LifeOS 只能使用可撤销的本机测试授权与合成数据。
- 计划待执行。获准后从仓库根目录逐项运行。每项先验证失败原因，再做最小改动，按路径提交。

## Review Focus

- R1 · V1　依赖中隐藏收费能力或缺少许可证，停止该候选的推荐。
- R2 · V2　取消拖动或被宿主拒绝后仍显示新值，回读必须恢复。
- R3 · V3　写入回执前中断，重开不能只恢复一半。
- R4 · V4　旧客户端无法发现工具，替代客户端通过也不能认定 LifeOS 已验证。
- R5 · V5　托盘时仍持有渲染进程，内存统计必须覆盖整个进程树。

---

## 文件与依赖

先读 [R0](../../r0/README.md) 和 [旧清单](../../r0/M0-checklist.md)。V1 对照旧 V1、V4，V2 对照旧 V2–V3，V3 对照旧 V6，V4 对照旧 V5，V5 对照旧 V7。把旧的云端、内置 AI、导出、强制双主题验证移出本版。只比较桌面方案 A 下的技术选择。

证据文件带版本、来源、采集时间、环境和复跑步骤。原始跟踪放在忽略目录 output/m0，文档仅留去敏摘要与相对路径。证据不足标记未验证，不能填入假数值。测试名与文件名一致，TS 用 Vitest 或 Playwright 的 test，Rust 用同名集成测试。

`Seed` 在 samples.ts 中由 tasks、events、milestones 和 snapshots 组成，milestones 为 20 条中节点的索引。V2 在 probe.ts 中定义 Probe 类型。V3–V4 的 Rust 宿主库仅为实验，可注入错误或替代客户端，不供产品使用。

| 任务 | 文件与职责 | 验证文件 |
| --- | --- | --- |
| V1 | 核对来源并建立可重复样本 · `package.json`、`pnpm-lock.yaml`、`.gitignore`、`lab/samples.ts`、`lab/sources.json`、`docs/evidence/m0-sources.md` | `lab/v1.test.ts` |
| V2 | 验证可控拖动与缩放 · `package.json`、`pnpm-lock.yaml`、`lab/render/index.html`、`lab/render/blue.tsx`、`lab/render/kibo.tsx`、`lab/render/probe.ts`、`docs/evidence/m0-render.md`、`lab/render/playwright.config.ts` | `lab/render/v2.spec.ts` |
| V3 | 验证断电回退与回执一致性 · `lab/host/Cargo.toml`、`lab/host/Cargo.lock`、`lab/host/src/lib.rs`、`docs/evidence/m0-store.md` | `lab/host/tests/v3.rs` |
| V4 | 验证本机 LifeOS 实际调用 · `lab/host/Cargo.toml`、`lab/host/Cargo.lock`、`lab/host/src/lib.rs`、`lab/host/src/bin/probe.rs`、`docs/evidence/m0-client.md`、`lab/host/tests/double.json` | `lab/host/tests/v4.rs` |
| V5 | 比较桌面资源与选型证据 · `lab/desktop/Cargo.toml`、`lab/desktop/Cargo.lock`、`lab/desktop/src/main.rs`、`lab/desktop/build.rs`、`lab/desktop/tauri.conf.json`、`lab/measure.ps1`、`lab/score.ts`、`docs/evidence/m0-decision.md` | `lab/v5.test.ts` |

## 实施任务

### Task V1: 核对来源并建立可重复样本

**Files:** Create `package.json`、`pnpm-lock.yaml`、`.gitignore`、`lab/samples.ts`、`lab/sources.json`、`docs/evidence/m0-sources.md`　Test `lab/v1.test.ts`

**Interfaces:**
- Consumes: 原 PRD 03D、03E 的候选来源与四份 R0 附录。
- Produces: `lab/samples.ts` 导出 `seed(n:20|10000): Seed` 及 `eligible(license:string,paid:boolean):boolean`，Seed 含 tasks、events、milestones、snapshots 四个数组。

- [ ] **准备**　核实独立工作区、Git 与工具链，记录版本。在根 package.json 仅声明本验证所需隔离脚本、Vitest、Playwright、TS 与 pnpm 版本，生成锁文件，忽略构建结果和凭据。
- [ ] **写失败测试**　`v1`，在上列测试文件覆盖 R1。

```ts
expect(eligible("MIT",false)).toBe(true)
expect([eligible("",false),eligible("MIT",true)]).toEqual([false,false])
expect([seed(20).tasks.length,seed(20).milestones.length,seed(20).snapshots.length,seed(10000).events.length]).toEqual([20,3,2,100000])
```

- [ ] **红灯**　`pnpm exec vitest run lab/v1.test.ts`，预期 缺少 seed 或错误地接纳了无许可证样本。
- [ ] **最小实现**　在 samples.ts 生成 20 条记录，含 3 个节点、未排期与无基线各 1 条，另有 2 份快照。记录 2 为第 05 节样例。大样本按固定种子扩至 10,000 条。收录来源与再分发许可，收费核心、缺证、冲突许可不得入选。
- [ ] **对照原 R0**　登记 Vikunja、OpenCanvas 的隔离样例与缺口、Taskboard 的失败语义。源码不可核验的 Projex 维持排除。将结果写入 m0-sources.md，避免引入常驻对照服务。
- [ ] **绿灯**　`pnpm exec vitest run lab/v1.test.ts`，预期 passed，0 failed，本项全部断言通过。
- [ ] **提交**

```powershell
$paths = "package.json pnpm-lock.yaml .gitignore lab/samples.ts lab/sources.json docs/evidence/m0-sources.md lab/v1.test.ts".Split(" ")
git add -- $paths
git commit --only -m "V1 核对来源并建立可重复样本" -- $paths
```

### Task V2: 验证可控拖动与缩放

**Files:** Create `lab/render/index.html`、`lab/render/blue.tsx`、`lab/render/kibo.tsx`、`lab/render/probe.ts`、`docs/evidence/m0-render.md`、`lab/render/playwright.config.ts`　Modify `package.json`、`pnpm-lock.yaml`　Test `lab/render/v2.spec.ts`

**Interfaces:**
- Consumes: `seed(n:20|10000):Seed`，固定 12/04–12/06，基线 12/03–12/05。
- Produces: `lab/render/probe.ts` 提供 `probe(page:Page,engine:string):Promise<Probe>`，`Probe.drag(days:number,result:string):Promise<[number,string,number]>` 返回提交次数、回读结束日、提示节点数。

- [ ] **准备**　为两个候选分别固定依赖并配置测试自启 lab/render 本地样例，禁用对公网的监听。 probe 通过页内实际事件记录节点创建数和写入尝试，日期从重新打开后的页面读取。
- [ ] **写失败测试**　`v2`，在上列测试文件覆盖 R2。

```ts
for (const id of ["blue","kibo"]) {
  const ui = await probe(page,id)
  expect(await ui.drag(3,"cancel")).toEqual([0,"12/06",1])
  expect(await ui.drag(3,"reject")).toEqual([1,"12/06",1])
  expect(await ui.drag(3,"commit")).toEqual([1,"12/09",1])
}
```

- [ ] **红灯**　`pnpm exec playwright test -c lab/render/playwright.config.ts v2.spec.ts`，预期 FAIL，一次回滚后界面仍为 12/09 或提示计数大于 1。
- [ ] **最小实现**　分别接入 Blue Mill 和 Kibo 的最小受控适配器，隔离日期依赖，使用真实指针、宿主存储与重载读取。每次拖动重置样本。拒绝只计一次提交尝试。
- [ ] **绿灯**　`pnpm exec playwright test -c lab/render/playwright.config.ts v2.spec.ts`，预期 passed，0 failed，本项全部断言通过。
- [ ] **核对交付物**　在 m0-render.md 逐一记录左右手柄、灰框、双菱形、缩放锚点、键盘、减弱动态和 10k 行错位。两者均失败时同一测试对 Frappe 或自绘层重跑，不能改低断言。未通过者单列失败证据。
- [ ] **提交**

```powershell
$paths = "package.json pnpm-lock.yaml lab/render/index.html lab/render/blue.tsx lab/render/kibo.tsx lab/render/probe.ts docs/evidence/m0-render.md lab/render/playwright.config.ts lab/render/v2.spec.ts".Split(" ")
git add -- $paths
git commit --only -m "V2 验证可控拖动与缩放" -- $paths
```

### Task V3: 验证断电回退与回执一致性

**Files:** Create `lab/host/Cargo.toml`、`lab/host/Cargo.lock`、`lab/host/src/lib.rs`、`docs/evidence/m0-store.md`　Test `lab/host/tests/v3.rs`

**Interfaces:**
- Consumes: V1 设备选型样本与隔离数据库。
- Produces: `lab/host/src/lib.rs` 提供 `reopen_after(fault:&str)->(u8,u8,u8,u8)`，依次为当前结束日、基线结束日、事件数、回执数。

- [ ] **准备**　准备独立 lab/host 清单与空库入口，工具链缺失单列为环境问题。
- [ ] **写失败测试**　`v3`，在上列测试文件覆盖 R3。

```rust
for fault in ["event","receipt"] {
    assert_eq!(reopen_after(fault), (6,5,0,0));
}
assert_eq!(reopen_after("none"), (9,5,1,1));
```

- [ ] **红灯**　`cargo test --manifest-path lab/host/Cargo.toml --test v3`，预期 FAIL，注入回执失败后重开库仍有日期变化。
- [ ] **最小实现**　在 lab/host 的临时 SQLite 库中写任务、事件和回执。注入失败后关闭并重新打开数据库，查询四项实际值，证明同一写入边界。
- [ ] **绿灯**　`cargo test --manifest-path lab/host/Cargo.toml --test v3`，预期 test result: ok，0 failed，本项全部断言通过。
- [ ] **核对交付物**　m0-store.md 给出两条一批中第二项非法、同键重试、旧版本被拒及一次备份恢复的实测结果。
- [ ] **提交**

```powershell
$paths = "lab/host/Cargo.toml lab/host/Cargo.lock lab/host/src/lib.rs docs/evidence/m0-store.md lab/host/tests/v3.rs".Split(" ")
git add -- $paths
git commit --only -m "V3 验证断电回退与回执一致性" -- $paths
```

### Task V4: 验证本机 LifeOS 实际调用

**Files:** Create `lab/host/src/bin/probe.rs`、`docs/evidence/m0-client.md`、`lab/host/tests/double.json`　Modify `lab/host/Cargo.toml`、`lab/host/Cargo.lock`、`lab/host/src/lib.rs`　Test `lab/host/tests/v4.rs`

**Interfaces:**
- Consumes: V3 的隔离写入逻辑与 V1 中的预设任务。
- Produces: `probe.rs` 启动一次性本机测试端点，`lab/host/src/lib.rs` 导出 `verify_trace(path:&str)->Result<(bool,u8,u8,u8),String>`，返回真实来源、改期日、重复提交新增事件数、撤销日。

- [ ] **准备**　保存带有替代客户端标记的 double.json 测试输入。若没有真实客户端，继续做隔离测试并标记联调未验证。
- [ ] **写失败测试**　`v4`，在上列测试文件覆盖 R4。

```rust
assert!(verify_trace("missing-trace.json").is_err());
assert!(verify_trace("tests/double.json").is_err());
let log = std::env::var("AXIS_TEST_TRACE").unwrap();
assert_eq!(verify_trace(&log).unwrap(), (true,9,0,6));
```

- [ ] **红灯**　`cargo test --manifest-path lab/host/Cargo.toml --test v4`，预期 会话检查器尚未定义，或错误接受替代客户端的记录。
- [ ] **最小实现**　验证可用本机传输和授权，提供受限的发现、读取、改期、撤销探针。解析测试客户端与端点的同次去敏记录，核对请求关联及来源。
- [ ] **采证**　运行 `cargo run --manifest-path lab/host/Cargo.toml --bin probe`，用临时授权在真实客户端发现工具、回读、延后 3 天、重复同键、撤销、撤销授权再读。保存本次记录并终止探针。把 AXIS_TEST_TRACE 指向本次记录的绝对路径。
- [ ] **绿灯**　`cargo test --manifest-path lab/host/Cargo.toml --test v4`，预期 test result: ok，0 failed，本项全部断言通过。
- [ ] **核对交付物**　m0-client.md 记录客户端版本、允许与拒绝结果和传输方式。通过人工核对真实操作，日志不含密钥。不通过不放宽到局域网。
- [ ] **提交**

```powershell
$paths = "lab/host/Cargo.toml lab/host/Cargo.lock lab/host/src/lib.rs lab/host/src/bin/probe.rs docs/evidence/m0-client.md lab/host/tests/double.json lab/host/tests/v4.rs".Split(" ")
git add -- $paths
git commit --only -m "V4 验证本机 LifeOS 实际调用" -- $paths
```

### Task V5: 比较桌面资源与选型证据

**Files:** Create `lab/desktop/Cargo.toml`、`lab/desktop/Cargo.lock`、`lab/desktop/src/main.rs`、`lab/desktop/build.rs`、`lab/desktop/tauri.conf.json`、`lab/measure.ps1`、`lab/score.ts`、`docs/evidence/m0-decision.md`　Test `lab/v5.test.ts`

**Interfaces:**
- Consumes: V1–V4 的许可、读写一致性、实际握手记录与 10k 样本。
- Produces: `lab/score.ts` 导出 `totalMb(samples:number[]):number`、`rank(scores:number[],eligible:boolean):number|null`，`lab/measure.ps1 -Exe <path>` 输出进程树与耗时原始记录。

- [ ] **写失败测试**　`v5`，在上列测试文件覆盖 R5。

```ts
expect(totalMb([40,30,20])).toBe(90)
expect(rank([5,5,5,5],false)).toBeNull()
expect(rank([5,4,3,2],true)).toBeCloseTo(3.80)
```

- [ ] **红灯**　`pnpm exec vitest run lab/v5.test.ts`，预期 FAIL，进程内存漏算或将硬条件失败的候选纳入评分。
- [ ] **最小实现**　最小桌面宿主承载同一基准，计入全部渲染子进程。硬条件通过后才按 35%、25%、25%、15% 比较体验、维护性、轻量性能和集成成本。 将包名固定为 axis-probe，配置桌面资源路径、最小托盘和真实进程树采集。
- [ ] **测量样本**　从仓库根运行 `cargo build --release --manifest-path lab/desktop/Cargo.toml`，确认生成 axis-probe.exe。
- [ ] **采集证据**　运行 `./lab/measure.ps1 -Exe lab/desktop/target/release/axis-probe.exe`，核对窗口与托盘时各子进程的资源记录。
- [ ] **绿灯**　`pnpm exec vitest run lab/v5.test.ts`，预期 passed，0 failed，本项全部断言通过。
- [ ] **核对交付物**　决策表列出版本、实测预算、许可、备选与否决理由。缺证据不得作通过结论。
- [ ] **提交**

```powershell
$paths = "lab/desktop/Cargo.toml lab/desktop/Cargo.lock lab/desktop/src/main.rs lab/desktop/build.rs lab/desktop/tauri.conf.json lab/measure.ps1 lab/score.ts docs/evidence/m0-decision.md lab/v5.test.ts".Split(" ")
git add -- $paths
git commit --only -m "V5 比较桌面资源与选型证据" -- $paths
```
