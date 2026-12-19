# AXIS 02 · 排期、个人工时与工作日历 Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** 可重现整组改期、大小周分配、提前完成与父项直接工时的全部边界。

**Architecture:** 统一业务入口计算变更草案，预览和正式提交使用同一运算。输入输出按自然日、整数分钟和稳定标识保存。

**Tech Stack:** Rust、SQLite、日期库与可注入本地时钟，依赖 01。

**Spec:** [产品规范 v1.0](../specs/2026-12-19-axis-product-design.md) · [UI/UX v1.0](../specs/2026-12-19-axis-ui-ux-design.md) · [总览与共用契约](2026-12-19-axis-windows.md)

## Global Constraints

- Windows 优先、单人单机、本地数据、离线可用，关闭窗口可驻留托盘，完全退出停止全部服务。
- 只允许本机 MCP，无内置 AI、云同步或自动负荷预警。原始基线不可覆盖，人工与 MCP 共用变更规则。
- 产品 §03–06、08，覆盖 T03–T07、T16–T18。无超额预警或自动顺延。保留手动值，工作量只计一次。
- 计划待执行。获准后从仓库根目录逐项运行。每项先验证失败原因，再做最小改动，按路径提交。

## Review Focus

- R1 · S1　跨年与锚点前一周的负数余数仍保持两周循环。
- R2 · S2　只有休息日、手动锁零或总量不能整除时分钟守恒。
- R3 · S3　同一任务分段及提前完成后反复重开，合计不能翻倍。
- R4 · S4　最后一个已排期子项移走，父项自己的手动工作仍占原日期。
- R5 · S6　父子多选和固定节点同时存在时不会重复移动。

---

## 文件与依赖

所有集成测试使用 core/tests/support/mod.rs 的 `Lab::demo()->Lab`。每个测试以 `let mut h=Lab::demo();` 开始，`h.call(op:&str,args:Value)->Value` 使用真实临时库、固定时钟和自动版本。下列代码为同名测试函数内的断言，`json!` 来自 serde_json。成功返回操作数据，失败返回含 code 的对象。字段名与样本标识见总览。 各模块接收 C1 入口的同一请求，返回查询结果或待提交差异。互相依赖的批量变更均在内存草案中演算，最终只调用一次 C4。

| 任务 | 文件与职责 | 验证文件 |
| --- | --- | --- |
| S1 | 双周日历与日期边界 · `core/src/calendar.rs`、`core/src/lib.rs` | `core/tests/s1.rs` |
| S2 | 预计工时均分与锁定 · `core/src/allocation.rs`、`core/src/lib.rs` | `core/tests/s2.rs` |
| S3 | 时间块与完成状态 · `core/src/daily.rs`、`core/src/lib.rs` | `core/tests/s3.rs` |
| S4 | 父级跨度和进度 · `core/src/rollup.rs`、`core/src/lib.rs` | `core/tests/s4.rs` |
| S5 | 节点绑定与依赖 · `core/src/links.rs`、`core/src/lib.rs` | `core/tests/s5.rs` |
| S6 | 整体平移、边界调整与撤销 · `core/src/shift.rs`、`core/src/lib.rs` | `core/tests/s6.rs` |
| S7 | 手工实耗与计时 · `core/src/timer.rs`、`core/src/lib.rs` | `core/tests/s7.rs` |

## 实施任务

### Task S1: 双周日历与日期边界

**Files:** Create `core/src/calendar.rs`　Modify `core/src/lib.rs`　Test `core/tests/s1.rs`

**Interfaces:**
- Consumes: C1 的工作区时钟。
- Produces: `core/src/calendar.rs` 的 `calendar(s:&Store,req:&Value)->Result<Value,Fault>`，操作 calendar.set、day、override、duration。

- [ ] **写失败测试**　`s1`，在上列测试文件覆盖 R1。

```rust
for (d,on) in [("2026-12-19",false),("2026-12-26",true),("2027-01-02",false)] {
    assert_eq!(h.call("day",json!({"date":d}))["work"],on);
}
assert_eq!(h.call("duration",json!({"start":"2028-02-28","end":"2028-03-01"}))["days"],3);
```

- [ ] **红灯**　`cargo test -p axis-core --test s1`，预期 FAIL，跨锚点时工作日判断或闰日跨度不符。
- [ ] **最小实现**　按本地日期差对 14 取欧几里得余数，单日例外优先。周起点与单双周可设，可用分钟缺值和 0 分开。纯日期不经 UTC 移日。普通任务含首尾，节点 0 天。
- [ ] **绿灯**　`cargo test -p axis-core --test s1`，预期 test result: ok，0 failed，本项全部断言通过。
- [ ] **提交**

```powershell
$paths = "core/src/calendar.rs core/src/lib.rs core/tests/s1.rs".Split(" ")
git add -- $paths
git commit --only -m "S1 双周日历与日期边界" -- $paths
```

### Task S2: 预计工时均分与锁定

**Files:** Create `core/src/allocation.rs`　Modify `core/src/lib.rs`　Test `core/tests/s2.rs`

**Interfaces:**
- Consumes: S1 day 与工作区当前日。
- Produces: `core/src/allocation.rs` 的 `allocation(s:&Store,req:&Value)->Result<Value,Fault>`，操作 allocate、lock、unlock、allocation。

- [ ] **写失败测试**　`s2`，在上列测试文件覆盖 R2。

```rust
assert_eq!(h.call("allocate",json!({"id":"E","min":5}))["days"],json!([2,2,1]));
h.call("allocate",json!({"id":"E","min":240}));
assert_eq!(h.call("lock",json!({"id":"E","date":"2026-12-21","min":120}))["days"],json!([120,60,60]));
assert_eq!(h.call("allocate",json!({"id":"OFF","min":90}))["unassigned"],90);
assert_eq!(h.call("lock",json!({"id":"E","date":"2026-12-23","min":0}))["days"],json!([120,120,0]));
```

- [ ] **补测 T16**　同一文件另测 `assert_eq!(h.call("lock",json!({"id":"Y","date":"2026-12-21","min":180}))["total"],300);` 昨日 120 分钟保留。加测 E 周三锁零后分配为 [120,120,0]。
- [ ] **红灯**　`cargo test -p axis-core --test s2`，预期 FAIL，余数分配偏离 [2,2,1] 或全休息日余额丢失。
- [ ] **最小实现**　锁定与过去分配按日期去重，保留量超额则上调总量。差额用整分钟在未锁工作日均分，余数按最早工作日分配。工期缩短回收越界份额，延长保留锁值。修改日历只重算今天及以后自动日。
- [ ] **绿灯**　`cargo test -p axis-core --test s2`，预期 test result: ok，0 failed，本项全部断言通过。
- [ ] **提交**

```powershell
$paths = "core/src/allocation.rs core/src/lib.rs core/tests/s2.rs".Split(" ")
git add -- $paths
git commit --only -m "S2 预计工时均分与锁定" -- $paths
```

### Task S3: 时间块与完成状态

**Files:** Create `core/src/daily.rs`　Modify `core/src/lib.rs`　Test `core/tests/s3.rs`

**Interfaces:**
- Consumes: S2 allocation，C4 原子写入。
- Produces: `core/src/daily.rs` 的 `daily(s:&Store,req:&Value)->Result<Value,Fault>`，操作 block.set、block.remove、daily、daily.check、complete、reopen。

- [ ] **写失败测试**　`s3`，在上列测试文件覆盖 R3。

```rust
let q=json!({"id":"E","date":"2026-12-22"});
h.call("block.set",json!({"id":"E","date":"2026-12-22","slots":[["09:00","10:00"],["13:00","14:00"]]}));
h.call("daily.check",q.clone());
assert_eq!(h.call("daily",q.clone())["min"],120);
h.call("complete",json!({"id":"E"}));
assert_eq!(h.call("daily",q.clone())["min"],0);
h.call("reopen",json!({"id":"E"}));
assert_eq!(h.call("daily",q)["min"],120);
```

- [ ] **补测重入**　对同一记录重复重开，断言 `assert_eq!(h.call("daily",json!({"id":"E","date":"2026-12-22"}))["min"],120);` 只还原一次。
- [ ] **红灯**　`cargo test -p axis-core --test s3`，预期 FAIL，完成后仍有明日工时，或重开时重复计入。
- [ ] **最小实现**　时间块锁定日值，超出时只补差额，删除块保留预计。区分正文、单日、整项完成。整项完成次日起隐藏未来工时和块，保留原计划、当日、过去及实际。重开只恢复尚有效的安排。
- [ ] **绿灯**　`cargo test -p axis-core --test s3`，预期 test result: ok，0 failed，本项全部断言通过。
- [ ] **提交**

```powershell
$paths = "core/src/daily.rs core/src/lib.rs core/tests/s3.rs".Split(" ")
git add -- $paths
git commit --only -m "S3 时间块与完成状态" -- $paths
```

### Task S4: 父级跨度和进度

**Files:** Create `core/src/rollup.rs`　Modify `core/src/lib.rs`　Test `core/tests/s4.rs`

**Interfaces:**
- Consumes: C2 tree、S2 allocation、S3 daily。
- Produces: `core/src/rollup.rs` 的 `rollup(s:&Store,req:&Value)->Result<Value,Fault>`，操作 rollup、override.parent、clear.parent。

- [ ] **写失败测试**　`s4`，在上列测试文件覆盖 R4。

```rust
h.call("tree.move",json!({"id":"K","parent":"A"}));
let a=h.call("rollup",json!({"id":"R"}));
assert_eq!(a["range"],json!(["2026-12-21","2026-12-21"]));
assert_eq!(a["direct"],60);
assert_eq!(h.call("rollup",json!({"id":"P"}))["progress"],50);
```

- [ ] **红灯**　`cargo test -p axis-core --test s4`，预期 FAIL，移走 K 后 R 丢失 12/21 的 60 分钟。
- [ ] **最小实现**　自底向上合并子项区间与父项正值手动工作日、时间块。自动份额及锁零不撑开范围。无日期则退至未排期。末级任务等权，排除节点，直接工时只加一次。日期与进度允许分开覆盖和恢复默认。
- [ ] **绿灯**　`cargo test -p axis-core --test s4`，预期 test result: ok，0 failed，本项全部断言通过。
- [ ] **提交**

```powershell
$paths = "core/src/rollup.rs core/src/lib.rs core/tests/s4.rs".Split(" ")
git add -- $paths
git commit --only -m "S4 父级跨度和进度" -- $paths
```

### Task S5: 节点绑定与依赖

**Files:** Create `core/src/links.rs`　Modify `core/src/lib.rs`　Test `core/tests/s5.rs`

**Interfaces:**
- Consumes: C2 tree、C3 compare，S4 rollup。
- Produces: `core/src/links.rs` 的 `links(s:&Store,req:&Value)->Result<Value,Fault>`，操作 node.create、node.bind、node.detach、node.move、dependency.set、node.list。

- [ ] **写失败测试**　`s5`，在上列测试文件验证主路径。

```rust
assert_eq!(h.call("node.move",json!({"id":"MB","date":"2026-12-10"}))["code"],"DETACH_REQUIRED");
assert_eq!(h.call("node.detach",json!({"id":"MB"}))["date"],"2026-12-06");
```

- [ ] **红灯**　`cargo test -p axis-core --test s5`，预期 FAIL，拖动绑定节点没有请求解除绑定。
- [ ] **最小实现**　每个容器可挂多个独立零工期节点。绑定起止日，解除时保留日期，目标未排期则待定。目标移入回收站保留最后日期及失效标记。依赖可跨项目，只建关系。
- [ ] **绿灯**　`cargo test -p axis-core --test s5`，预期 test result: ok，0 failed，本项全部断言通过。
- [ ] **提交**

```powershell
$paths = "core/src/links.rs core/src/lib.rs core/tests/s5.rs".Split(" ")
git add -- $paths
git commit --only -m "S5 节点绑定与依赖" -- $paths
```

### Task S6: 整体平移、边界调整与撤销

**Files:** Create `core/src/shift.rs`　Modify `core/src/lib.rs`　Test `core/tests/s6.rs`

**Interfaces:**
- Consumes: C4 commit、C5 history、S1–S5。
- Produces: `core/src/shift.rs` 的 `shift(s:&Store,req:&Value)->Result<Value,Fault>`，操作 preview、shift、resize、unschedule。

- [ ] **写失败测试**　`s6`，在上列测试文件覆盖 R5。

```rust
let r=h.call("shift",json!({"ids":["P","T2"],"days":3}));
assert_eq!(r["ends"],json!({"T2":"2026-12-09","MB":"2026-12-09"}));
assert_eq!(h.call("get",json!({"id":"MF"}))["date"],"2026-12-10");
assert_eq!(h.call("get",json!({"id":"DONE"}))["end"],"2026-12-09");
h.call("undo",json!({"opId":r["opId"]}));
assert_eq!(h.call("get",json!({"id":"T2"}))["end"],"2026-12-06");
```

- [ ] **红灯**　`cargo test -p axis-core --test s6`，预期 FAIL，选型被重复移动或固定节点随动。
- [ ] **最小实现**　展开选中范围并去重，跳过完成项、未排期、独立节点。先移手动范围和日分配，含休息日及时间块，再重算父级与绑定日。移动整个父项与子项间接改期有别。左右端仅改对应边，移出具体时段先确认。
- [ ] **跨年复测**　对 X 平移两日，断言 `assert_eq!(h.call("shift",json!({"ids":["X"],"days":2}))["ends"]["X"],"2027-01-02");` 基线和实际记录不变。
- [ ] **绿灯**　`cargo test -p axis-core --test s6`，预期 test result: ok，0 failed，本项全部断言通过。
- [ ] **提交**

```powershell
$paths = "core/src/shift.rs core/src/lib.rs core/tests/s6.rs".Split(" ")
git add -- $paths
git commit --only -m "S6 整体平移、边界调整与撤销" -- $paths
```

### Task S7: 手工实耗与计时

**Files:** Create `core/src/timer.rs`　Modify `core/src/lib.rs`　Test `core/tests/s7.rs`

**Interfaces:**
- Consumes: S1 个人日界、C4 commit 与 S3 完成动作。
- Produces: `core/src/timer.rs` 的 `timer(s:&Store,req:&Value)->Result<Value,Fault>`，操作 actual.add、timer.start、timer.stop、timer.resumeCheck。

- [ ] **写失败测试**　`s7`，在上列测试文件验证主路径。

```rust
h.call("timer.start",json!({"id":"E","at":"2026-12-21T23:50:00+08:00"}));
let t=h.call("timer.stop",json!({"at":"2026-12-22T00:10:00+08:00"}));
assert_eq!(t["minutes"],json!([10,10]));
```

- [ ] **红灯**　`cargo test -p axis-core --test s7`，预期 FAIL，跨午夜未拆为两段各 10 分钟。
- [ ] **最小实现**　只运行一个计时器，切换时结清前段。实际投入不反写预计、进度或日勾选。按个人日历拆分跨日记录，异常中断留待核对。
- [ ] **绿灯**　`cargo test -p axis-core --test s7`，预期 test result: ok，0 failed，本项全部断言通过。
- [ ] **核对交付物**　运行 `cargo test -p axis-core`，T03–T07、T16–T18 的业务用例全部通过。
- [ ] **提交**

```powershell
$paths = "core/src/timer.rs core/src/lib.rs core/tests/s7.rs".Split(" ")
git add -- $paths
git commit --only -m "S7 手工实耗与计时" -- $paths
```
