# AXIS 06 · 每日计划、任务页面与多视图 Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** 用户能在同一工作区安排工时、记录工作、编辑属性、搜索并核对历史。

**Architecture:** 清单读取每日分配，任务页与抽屉读取同一份正文。所有更新使用桌面命令与回读，关闭单页时恢复原位置。

**Tech Stack:** 沿用 05 的 React、Playwright 与本地编辑器候选，编辑器选择须核对许可证与体积。

**Spec:** [产品规范 v1.0](../specs/2026-12-19-axis-product-design.md) · [UI/UX v1.0](../specs/2026-12-19-axis-ui-ux-design.md) · [总览与共用契约](2026-12-19-axis-windows.md)

## Global Constraints

- Windows 优先、单人单机、本地数据、离线可用，关闭窗口可驻留托盘，完全退出停止全部服务。
- 只允许本机 MCP，无内置 AI、云同步或自动负荷预警。原始基线不可覆盖，人工与 MCP 共用变更规则。
- 依赖 05。产品 §06–08、11–12，T05–T09、T11、T13。仅单页面，录入时段始终可选。
- 计划待执行。获准后从仓库根目录逐项运行。每项先验证失败原因，再做最小改动，按路径提交。

## Review Focus

- R1 · W1　预计 6 小时而可用 5 小时，保存不弹警报。
- R2 · W2　单日勾选、正文清单、整项完成是三件事。
- R3 · W3　快速切换任务时自动保存不能写到后一个对象。
- R4 · W4　切换分组、增列及还原默认不应删除属性值。
- R5 · W5　长名称、已归档和空结果不能使搜索失去返回路径。

---

## 文件与依赖

每个断言片段放入同名 Playwright 测试 `test("编号",async ({page,w})=>{…})`。共用 e2e/fixtures.ts 的 `w.open(view:string):Promise<void>`、`w.call(op:string,args:Args):Promise<Data>`、`w.drag(id:string,days:number,mode:string):Promise<Data>` 与固定样本。每测打开独立库。测试页面经 Playwright 绑定调用同一 Rust 入口，绝不将测试通道打入正式包。真实窗口另按 08 验证。

| 任务 | 文件与职责 | 验证文件 |
| --- | --- | --- |
| W1 | 个人日历与每日清单 · `ui/src/Calendar.tsx`、`ui/src/Today.tsx`、`ui/src/Shell.tsx` | `e2e/w1.spec.ts` |
| W2 | 抽屉、工作日志和整项完成 · `ui/src/Details.tsx`、`ui/src/Today.tsx`、`ui/src/Shell.tsx` | `e2e/w2.spec.ts` |
| W3 | 单页正文与附件 · `ui/src/Editor.tsx`、`ui/src/SaveQueue.ts`、`ui/src/Details.tsx`、`package.json`、`pnpm-lock.yaml`、`ui/src/Shell.tsx` | `e2e/w3.spec.ts` |
| W4 | 属性管理与可保存视图 · `ui/src/Table.tsx`、`ui/src/ViewMenu.tsx`、`ui/src/Properties.tsx`、`ui/src/Shell.tsx` | `e2e/w4.spec.ts` |
| W5 | 搜索、回收站与历史回看 · `ui/src/Find.tsx`、`ui/src/History.tsx`、`ui/src/Shell.tsx` | `e2e/w5.spec.ts` |

## 实施任务

### Task W1: 个人日历与每日清单

**Files:** Create `ui/src/Calendar.tsx`、`ui/src/Today.tsx`　Modify `ui/src/Shell.tsx`　Test `e2e/w1.spec.ts`

**Interfaces:**
- Consumes: S1 calendar.set、S2 lock、S3 daily、S7 计时。
- Produces: `Calendar.tsx` 的 `Calendar():ReactElement` 及 `Today.tsx` 的 `Today({day}:{day:string}):ReactElement`。

- [ ] **写失败测试**　`w1`，在上列测试文件覆盖 R1。

```ts
await w.open("sixHours")
await expect(page.getByTestId("planned")).toHaveText("6 小时")
await expect(page.getByTestId("available")).toHaveText("5 小时")
await expect(page.getByRole("alert")).toHaveCount(0)
```

- [ ] **补测中性反馈**　编辑后保存相同总量并重新打开清单，断言 `await expect(page.getByRole("alert")).toHaveCount(0)`。
- [ ] **红灯**　`pnpm exec playwright test e2e/w1.spec.ts`，预期 FAIL，6 小时与 5 小时未并列显示或错误报警。
- [ ] **最小实现**　两周锚点、单日调休、每日可用时长、分配锁与解除、时间块、计时与手工实际投入共用日历。默认清单不要求具体时段，按范围显示未分配余额。
- [ ] **绿灯**　`pnpm exec playwright test e2e/w1.spec.ts`，预期 passed，0 failed，本项全部断言通过。
- [ ] **提交**

```powershell
$paths = "ui/src/Calendar.tsx ui/src/Today.tsx ui/src/Shell.tsx e2e/w1.spec.ts".Split(" ")
git add -- $paths
git commit --only -m "W1 个人日历与每日清单" -- $paths
```

### Task W2: 抽屉、工作日志和整项完成

**Files:** Create `ui/src/Details.tsx`　Modify `ui/src/Today.tsx`、`ui/src/Shell.tsx`　Test `e2e/w2.spec.ts`

**Interfaces:**
- Consumes: W1 Today，S3 daily.check、complete、reopen，F4 log.append。
- Produces: `Details.tsx` 的 `Details({id}:{id:string}):ReactElement`。

- [ ] **写失败测试**　`w2`，在上列测试文件覆盖 R2。

```ts
await w.open("today")
await page.getByTestId("daily-E").click()
expect(await w.call("get",{id:"E"})).toMatchObject({progress:0})
await page.getByTestId("complete-E").click()
expect(await w.call("daily",{id:"E",date:"2026-12-22"})).toMatchObject({min:0})
await page.getByTestId("reopen-E").click()
expect(await w.call("daily",{id:"E",date:"2026-12-22"})).toMatchObject({min:80})
```

- [ ] **红灯**　`pnpm exec playwright test e2e/w2.spec.ts`，预期 FAIL，当日勾选误改进度或整项完成后次日仍有安排。
- [ ] **最小实现**　450 px 右抽屉承载路径、属性、进度、实际日、基线对照和工作日志。列出影响当前与未来安排的区别。详情支持重开任务。
- [ ] **绿灯**　`pnpm exec playwright test e2e/w2.spec.ts`，预期 passed，0 failed，本项全部断言通过。
- [ ] **提交**

```powershell
$paths = "ui/src/Details.tsx ui/src/Today.tsx ui/src/Shell.tsx e2e/w2.spec.ts".Split(" ")
git add -- $paths
git commit --only -m "W2 抽屉、工作日志和整项完成" -- $paths
```

### Task W3: 单页正文与附件

**Files:** Create `ui/src/Editor.tsx`、`ui/src/SaveQueue.ts`　Modify `ui/src/Details.tsx`、`package.json`、`pnpm-lock.yaml`、`ui/src/Shell.tsx`　Test `e2e/w3.spec.ts`

**Interfaces:**
- Consumes: F4 document.save、reference.list，F5 attachment.add，D1 call。
- Produces: `Editor.tsx` 的 `Editor({id}:{id:string}):ReactElement` 与 `SaveQueue.ts` 的 `flush(id:string):Promise<void>`。

- [ ] **写失败测试**　`w3`，在上列测试文件覆盖 R3。

```ts
await w.open("editor-E")
await page.getByTestId("body").fill("检查图纸")
await page.getByTestId("open-T2").click()
expect(await w.call("document.get",{id:"E"})).toMatchObject({text:"检查图纸"})
expect((await w.call("document.get",{id:"T2"})).text).not.toBe("检查图纸")
```

- [ ] **补测正文清单**　另开独立的 editor-E 场景，点击 E 的正文勾选框后断言 `expect(await w.call("get",{id:"E"})).toMatchObject({progress:0})`，每日未勾选。
- [ ] **红灯**　`pnpm exec playwright test e2e/w3.spec.ts`，预期 FAIL，切换任务将 E 的输入写入 T2。
- [ ] **最小实现**　支持 §08 的富文本与 Markdown 快捷、清单、表格、@、拖入、粘贴及两种附件模式。队列按任务标识合并，失焦、导航和退出时冲刷。失败保留输入。单页返回到原行。
- [ ] **绿灯**　`pnpm exec playwright test e2e/w3.spec.ts`，预期 passed，0 failed，本项全部断言通过。
- [ ] **提交**

```powershell
$paths = "ui/src/Editor.tsx ui/src/SaveQueue.ts ui/src/Details.tsx package.json pnpm-lock.yaml ui/src/Shell.tsx e2e/w3.spec.ts".Split(" ")
git add -- $paths
git commit --only -m "W3 单页正文与附件" -- $paths
```

### Task W4: 属性管理与可保存视图

**Files:** Create `ui/src/Table.tsx`、`ui/src/ViewMenu.tsx`、`ui/src/Properties.tsx`　Modify `ui/src/Shell.tsx`　Test `e2e/w4.spec.ts`

**Interfaces:**
- Consumes: F1 fields、F2 view.save、F3 template.apply、C3 compare。
- Produces: `Table.tsx` 的 `Table({view}:{view:Data}):ReactElement`，`ViewMenu.tsx` 的 `ViewMenu():ReactElement` 和 `Properties.tsx` 的 `Properties({id}:{id:string}):ReactElement`。

- [ ] **写失败测试**　`w4`，在上列测试文件覆盖 R4。

```ts
await w.open("table")
await page.getByTestId("hide-priority").click()
await page.getByTestId("reset-columns").click()
expect(await w.call("value.get",{id:"T2",field:"priority"})).toMatchObject({value:"中"})
```

- [ ] **红灯**　`pnpm exec playwright test e2e/w4.spec.ts`，预期 FAIL，隐藏列重置后原优先级丢失。
- [ ] **最小实现**　实现表格与节点视图，管理选项、继承、优先级、手动颜色、固定列、多级分组、筛选、条件保存、模板及项目属性。复用项目预设、图片裁切与恢复默认。
- [ ] **绿灯**　`pnpm exec playwright test e2e/w4.spec.ts`，预期 passed，0 failed，本项全部断言通过。
- [ ] **核对交付物**　逐项复核 UI §04 的 12 个预设、PNG/JPG/WebP、100%–300% 裁切、取消及跨位置一致性。
- [ ] **提交**

```powershell
$paths = "ui/src/Table.tsx ui/src/ViewMenu.tsx ui/src/Properties.tsx ui/src/Shell.tsx e2e/w4.spec.ts".Split(" ")
git add -- $paths
git commit --only -m "W4 属性管理与可保存视图" -- $paths
```

### Task W5: 搜索、回收站与历史回看

**Files:** Create `ui/src/Find.tsx`、`ui/src/History.tsx`　Modify `ui/src/Shell.tsx`　Test `e2e/w5.spec.ts`

**Interfaces:**
- Consumes: F4 search、C6 restore、C5 history、U2 visibleRows。
- Produces: `Find.tsx` 的 `Find():ReactElement` 与 `History.tsx` 的 `History():ReactElement`。

- [ ] **写失败测试**　`w5`，在上列测试文件覆盖 R5。

```ts
await w.open("gantt")
await page.keyboard.press("Control+k")
await page.getByRole("searchbox").fill("没有这条记录")
await page.keyboard.press("Escape")
await expect(page.getByTestId("row-T2")).toBeVisible()
```

- [ ] **补测已归档长标题**　打开归档检索，断言 `await expect(page.getByTestId("search-LONG")).toHaveAccessibleName(/尾部标识/)`，跳转返回仍在原视图。
- [ ] **红灯**　`pnpm exec playwright test e2e/w5.spec.ts`，预期 FAIL，取消搜索后原行不可达或归档结果无完整名称。
- [ ] **最小实现**　从搜索结果展开祖先并定位正文、备注或字段。历史支持来源与差异、撤销重做，归档和回收站单独检索、恢复及本机高风险确认。
- [ ] **绿灯**　`pnpm exec playwright test e2e/w5.spec.ts`，预期 passed，0 failed，本项全部断言通过。
- [ ] **核对交付物**　运行 `pnpm typecheck` 和 `pnpm exec playwright test e2e`。通过键盘、无权限、未保存、空数据和减少动态检查。
- [ ] **提交**

```powershell
$paths = "ui/src/Find.tsx ui/src/History.tsx ui/src/Shell.tsx e2e/w5.spec.ts".Split(" ")
git add -- $paths
git commit --only -m "W5 搜索、回收站与历史回看" -- $paths
```
