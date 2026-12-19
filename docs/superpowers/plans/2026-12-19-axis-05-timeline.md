# AXIS 05 · 跨项目甘特图与界面基准 Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** 从项目选择到拖动、预览、撤销，交付可交互的单项目和跨项目工作区。

**Architecture:** 以稳定对象标识共用冻结列和时间网格，预览只存在于当前手势。外观和动作沿用 D0.1，删除原型中的内置 AI 入口。

**Tech Stack:** D1 的桌面桥、React、TypeScript、Playwright 和 V2 验证通过的渲染路线。

**Spec:** [产品规范 v1.0](../specs/2026-12-19-axis-product-design.md) · [UI/UX v1.0](../specs/2026-12-19-axis-ui-ux-design.md) · [总览与共用契约](2026-12-19-axis-windows.md)

## Global Constraints

- Windows 优先、单人单机、本地数据、离线可用，关闭窗口可驻留托盘，完全退出停止全部服务。
- 只允许本机 MCP，无内置 AI、云同步或自动负荷预警。原始基线不可覆盖，人工与 MCP 共用变更规则。
- 依赖 04。产品 §03–05、07、12，UI §02–09，T02–T04、T13。浅色、标准行 41 px、条 21 px、框 25 px，允许减弱动态。
- 计划待执行。获准后从仓库根目录逐项运行。每项先验证失败原因，再做最小改动，按路径提交。

## Review Focus

- R1 · U1　985 px 下收放侧栏，偏差和负责人标题不能丢字。
- R2 · U2　重叠项目集及深层折叠后仍能定位节点。
- R3 · U3　闰日、跨年、改变冻结列宽度后缩放锚点不漂移。
- R4 · U4　极短条手柄相互覆盖，必须留出整体移动入口。
- R5 · U5　反向跨格和 Esc 后不可遗留提示或历史。

---

## 文件与依赖

每个断言片段放入同名 Playwright 测试 `test("编号",async ({page,w})=>{…})`。共用 e2e/fixtures.ts 的 `w.open(view:string):Promise<void>`、`w.call(op:string,args:Args):Promise<Data>`、`w.drag(id:string,days:number,mode:string):Promise<Data>` 与固定样本。每测打开独立库。测试页面经 Playwright 绑定调用同一 Rust 入口，绝不将测试通道打入正式包。真实窗口另按 08 验证。

| 任务 | 文件与职责 | 验证文件 |
| --- | --- | --- |
| U1 | 工作区外壳与品牌 · `package.json`、`pnpm-lock.yaml`、`playwright.config.ts`、`e2e/fixtures.ts`、`desktop/examples/ui_driver.rs`、`ui/src/main.tsx`、`ui/src/Shell.tsx`、`ui/src/base.css`、`ui/src/Marks.tsx` | `e2e/u1.spec.ts` |
| U2 | 项目组合、树与固定列 · `ui/src/Portfolio.tsx`、`ui/src/TaskTree.tsx`、`ui/src/Shell.tsx` | `e2e/u2.spec.ts` |
| U3 | 日历与连续尺度 · `ui/src/Timeline.tsx`、`ui/src/axis.ts`、`ui/src/Portfolio.tsx` | `e2e/u3.spec.ts` |
| U4 | 绘制进度和冻结日期 · `ui/src/PlanBar.tsx`、`ui/src/Baselines.tsx`、`ui/src/Timeline.tsx` | `e2e/u4.spec.ts` |
| U5 | 指针、键盘与撤销闭环 · `ui/src/drag.ts`、`ui/src/PlanBar.tsx`、`ui/src/Timeline.tsx` | `e2e/u5.spec.ts` |
| U6 | 快捷创建、拖层级和批量动作 · `ui/src/Selection.tsx`、`ui/src/TaskTree.tsx`、`ui/src/Timeline.tsx` | `e2e/u6.spec.ts` |

## 实施任务

### Task U1: 工作区外壳与品牌

**Files:** Create `playwright.config.ts`、`e2e/fixtures.ts`、`desktop/examples/ui_driver.rs`、`ui/src/Shell.tsx`、`ui/src/base.css`、`ui/src/Marks.tsx`　Modify `package.json`、`pnpm-lock.yaml`、`ui/src/main.tsx`　Test `e2e/u1.spec.ts`

**Interfaces:**
- Consumes: D1 call、subscribe，D5 Preferences，界面规范 §02–04。
- Produces: `Shell.tsx` 的 `Shell():ReactElement`，`Marks.tsx` 的 `Mark({id,size}:{id:string,size:number}):ReactElement`。fixtures.ts 提供本卷 w 方法。

- [ ] **准备**　挂载 D1 页面和隔离测试驱动，Playwright 按次通过标准输入输出连接 desktop/examples/ui_driver.rs。安装测试依赖时同步锁文件，先验证能加载不含新布局的页面。
- [ ] **写失败测试**　`u1`，在上列测试文件覆盖 R1。

```ts
await page.setViewportSize({width:985,height:889}); await w.open("gantt")
await expect(page.getByRole("columnheader",{name:"负责人"})).toBeVisible()
expect(await page.getByRole("columnheader",{name:"偏差"}).evaluate(e=>e.scrollWidth<=e.clientWidth)).toBe(true)
await expect(page.getByRole("button",{name:"AXIS AI"})).toHaveCount(0)
```

- [ ] **补测缩放**　985 宽来回拖动分隔线再双击复位，断言 `expect(await page.getByTestId("side").evaluate(e=>e.getBoundingClientRect().width)).toBe(205)`。
- [ ] **红灯**　`pnpm exec playwright test e2e/u1.spec.ts`，预期 FAIL，985 窗宽表头缺失或裁字。
- [ ] **最小实现**　复用母版与图标，建立 68/205 双导航、64/55 顶部、三档密度与 900 px 折叠断点。985 宽默认冻结区 322，1440 宽 358，列过多仅固定名称。保留 F 专注与底栏任务聚焦。
- [ ] **绿灯**　`pnpm exec playwright test e2e/u1.spec.ts`，预期 passed，0 failed，本项全部断言通过。
- [ ] **提交**

```powershell
$paths = "package.json pnpm-lock.yaml playwright.config.ts e2e/fixtures.ts desktop/examples/ui_driver.rs ui/src/main.tsx ui/src/Shell.tsx ui/src/base.css ui/src/Marks.tsx e2e/u1.spec.ts".Split(" ")
git add -- $paths
git commit --only -m "U1 工作区外壳与品牌" -- $paths
```

### Task U2: 项目组合、树与固定列

**Files:** Create `ui/src/Portfolio.tsx`、`ui/src/TaskTree.tsx`　Modify `ui/src/Shell.tsx`　Test `e2e/u2.spec.ts`

**Interfaces:**
- Consumes: F2 view.read、S4 rollup、S5 node.list、C2 tree.list。
- Produces: `Portfolio.tsx` 的 `Portfolio({view}:{view:Data}):ReactElement`，`TaskTree.tsx` 的 `visibleRows(view:Data,open:Set<string>):Data[]`。

- [ ] **写失败测试**　`u2`，在上列测试文件覆盖 R2。

```ts
await w.open("mixTree")
await expect(page.getByTestId("project-A")).toHaveCount(1)
await expect(page.getByTestId("row-D4")).toHaveCount(0)
await page.getByTestId("fold-D3").click()
await expect(page.getByTestId("row-D4")).toBeVisible()
```

- [ ] **补测节点**　折叠 P 后点击其节点标记，断言 `await expect(page.getByTestId("node-MF")).toBeVisible()`。
- [ ] **红灯**　`pnpm exec playwright test e2e/u2.spec.ts`，预期 FAIL，A 重复出现或第四级无法展开。
- [ ] **最小实现**　按项目分区。初次展示三级任务，阶段另算。行虚拟化共用纵坐标，折叠时保留跨度、进度和节点。同日节点聚合计数可展开，恢复时读视图偏好。
- [ ] **绿灯**　`pnpm exec playwright test e2e/u2.spec.ts`，预期 passed，0 failed，本项全部断言通过。
- [ ] **提交**

```powershell
$paths = "ui/src/Portfolio.tsx ui/src/TaskTree.tsx ui/src/Shell.tsx e2e/u2.spec.ts".Split(" ")
git add -- $paths
git commit --only -m "U2 项目组合、树与固定列" -- $paths
```

### Task U3: 日历与连续尺度

**Files:** Create `ui/src/Timeline.tsx`、`ui/src/axis.ts`　Modify `ui/src/Portfolio.tsx`　Test `e2e/u3.spec.ts`

**Interfaces:**
- Consumes: U2 visibleRows、S1 工作日和个人日历。
- Produces: `axis.ts` 的 `dayAt(x:number):string`、`zoomAt(x:number,ratio:number):void`，`Timeline.tsx` 的 `Timeline({view}:{view:Data}):ReactElement`。

- [ ] **写失败测试**　`u3`，在上列测试文件覆盖 R3。

```ts
await w.open("leap")
const grid=page.getByTestId("axis")
await grid.hover(); await page.keyboard.down("Control")
await page.mouse.wheel(0,-120); await page.keyboard.up("Control")
await expect(grid).toHaveAttribute("data-anchor","2028-02-29")
```

- [ ] **补测跨年**　另开含 X 的 gantt 视图，改变冻结列宽并缩放后断言 `await expect(page.getByTestId("bar-X")).toHaveAttribute("data-end","2026-12-31")`。
- [ ] **红灯**　`pnpm exec playwright test e2e/u3.spec.ts`，预期 FAIL，缩放后关注日偏离 2028/02/29。
- [ ] **最小实现**　日、周、月、季度、年及Ctrl 加滚轮连续缩放共享自然日坐标。用实际列宽和滚动位置反查日期。渲染跨年区间、今日日期与竖虚线，保持键盘和减少动态模式可用。
- [ ] **绿灯**　`pnpm exec playwright test e2e/u3.spec.ts`，预期 passed，0 failed，本项全部断言通过。
- [ ] **提交**

```powershell
$paths = "ui/src/Timeline.tsx ui/src/axis.ts ui/src/Portfolio.tsx e2e/u3.spec.ts".Split(" ")
git add -- $paths
git commit --only -m "U3 日历与连续尺度" -- $paths
```

### Task U4: 绘制进度和冻结日期

**Files:** Create `ui/src/PlanBar.tsx`、`ui/src/Baselines.tsx`　Modify `ui/src/Timeline.tsx`　Test `e2e/u4.spec.ts`

**Interfaces:**
- Consumes: U3 dayAt、C3 compare、F1 color.resolve。
- Produces: `PlanBar.tsx` 的 `PlanBar({item}:{item:Data}):ReactElement` 和 `Baselines.tsx` 的 `Baselines({project}:{project:string}):ReactElement`。

- [ ] **写失败测试**　`u4`，在上列测试文件覆盖 R4。

```ts
await w.open("month")
await expect(page.getByTestId("bar-ONE").locator("[data-edge]")).toHaveCount(0)
await expect(page.getByTestId("baseline-T2").locator("rect")).toHaveCSS("stroke-dasharray","3px, 4px")
```

- [ ] **补测偏好**　在设置切换实线框后重新打开，断言 `await expect(page.getByTestId("baseline-T2").locator("rect")).toHaveCSS("stroke-dasharray","none")`。
- [ ] **红灯**　`pnpm exec playwright test e2e/u4.spec.ts`，预期 FAIL，13 px 条仍有命中手柄或灰框间距不符。
- [ ] **最小实现**　实现无基线、重合、部分覆盖、分离、节点双菱形与灰色边界。默认 1 px 描边线 3 空 4，实线与下方 3 px 灰条共享偏好。宽不足 24 px 禁用手柄。完成度位置和手动颜色按 UI §06。
- [ ] **绿灯**　`pnpm exec playwright test e2e/u4.spec.ts`，预期 passed，0 failed，本项全部断言通过。
- [ ] **提交**

```powershell
$paths = "ui/src/PlanBar.tsx ui/src/Baselines.tsx ui/src/Timeline.tsx e2e/u4.spec.ts".Split(" ")
git add -- $paths
git commit --only -m "U4 绘制进度和冻结日期" -- $paths
```

### Task U5: 指针、键盘与撤销闭环

**Files:** Create `ui/src/drag.ts`　Modify `ui/src/PlanBar.tsx`、`ui/src/Timeline.tsx`　Test `e2e/u5.spec.ts`

**Interfaces:**
- Consumes: S6 preview、shift、resize，C5 undo 与 D1 call。
- Produces: `drag.ts` 的 `beginDrag(e:PointerEvent,id:string,edge:"body"|"start"|"end"):void`。w.drag 通过真实事件返回提示实例数、日期、偏差和提交次数。

- [ ] **写失败测试**　`u5`，在上列测试文件覆盖 R5。

```ts
await w.open("gantt")
expect(await w.drag("T2",3,"reverse-cancel")).toMatchObject({tips:1,writes:0})
expect(await w.drag("T2",3,"drop")).toMatchObject({tips:1,writes:1,delta:4,end:"2026-12-09"})
await page.keyboard.press("Control+z")
expect(await w.call("get",{id:"T2"})).toMatchObject({end:"2026-12-06"})
```

- [ ] **红灯**　`pnpm exec playwright test e2e/u5.spec.ts`，预期 FAIL，取消仍有写入、提示重建或偏差未变为 +4。
- [ ] **最小实现**　0.16 日阈值，保持指针捕获与唯一提示节点，连续位移、整日吸附、跨格更新文字。手柄各 7 px，Esc、pointercancel、写失败全部回退。松手防误点 150 ms。聚焦左右键改期，Shift 调结束日。
- [ ] **绿灯**　`pnpm exec playwright test e2e/u5.spec.ts`，预期 passed，0 failed，本项全部断言通过。
- [ ] **核对交付物**　按 UI §06–09 检查拖动帧、减弱动态、焦点和回读，快照对比 1440 与 985 宽，误差说明随评审提供。
- [ ] **提交**

```powershell
$paths = "ui/src/drag.ts ui/src/PlanBar.tsx ui/src/Timeline.tsx e2e/u5.spec.ts".Split(" ")
git add -- $paths
git commit --only -m "U5 指针、键盘与撤销闭环" -- $paths
```

### Task U6: 快捷创建、拖层级和批量动作

**Files:** Create `ui/src/Selection.tsx`　Modify `ui/src/TaskTree.tsx`、`ui/src/Timeline.tsx`　Test `e2e/u6.spec.ts`

**Interfaces:**
- Consumes: U2 visibleRows、U5 beginDrag、F3 move.preview、C4 batch。
- Produces: `Selection.tsx` 的 `selection(ids:string[],anchor:string,action:string):string[]` 与 `BatchBar({ids}:{ids:string[]}):ReactElement`。

- [ ] **写失败测试**　`u6`，在上列测试文件验证主路径。

```ts
await w.open("gantt")
await page.getByTestId("select-P").click()
await page.getByTestId("select-T2").click({modifiers:["Control"]})
await w.drag("P",3,"drop")
expect(await w.call("get",{id:"T2"})).toMatchObject({end:"2026-12-09"})
```

- [ ] **红灯**　`pnpm exec playwright test e2e/u6.spec.ts`，预期 FAIL，多选父子导致结束日超出 12/09。
- [ ] **最小实现**　名称区拖动排序、换父级、跨项目操作先列影响。Ctrl 多选、Shift 连选、批量属性与整体改期交给核心去重。空行双击、拖空白日期、N、主按钮均可创建。 使用独立行选择区域，点击名称保留详情入口。
- [ ] **绿灯**　`pnpm exec playwright test e2e/u6.spec.ts`，预期 passed，0 failed，本项全部断言通过。
- [ ] **核对交付物**　运行 `pnpm exec playwright test e2e/u1.spec.ts e2e/u6.spec.ts`，树变更和快捷新建后仍保持列对齐。
- [ ] **提交**

```powershell
$paths = "ui/src/Selection.tsx ui/src/TaskTree.tsx ui/src/Timeline.tsx e2e/u6.spec.ts".Split(" ")
git add -- $paths
git commit --only -m "U6 快捷创建、拖层级和批量动作" -- $paths
```
