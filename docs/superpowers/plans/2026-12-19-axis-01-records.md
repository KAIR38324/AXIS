# AXIS 01 · 项目树、基线与变更记录 Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** 在本地库中往返保存项目、任务、承诺、历史，证明重复提交和中途失败不会破坏数据。

**Architecture:** 所有读写进入同一命令入口，写入先算完整影响集，再校验、提交。日期计算、覆盖授权与外部适配分卷接入。

**Tech Stack:** M0 通过后的候选 Rust 工作区、SQLite、serde_json、cargo test。

**Spec:** [产品规范 v1.0](../specs/2026-12-19-axis-product-design.md) · [UI/UX v1.0](../specs/2026-12-19-axis-ui-ux-design.md) · [总览与共用契约](2026-12-19-axis-windows.md)

## Global Constraints

- Windows 优先、单人单机、本地数据、离线可用，关闭窗口可驻留托盘，完全退出停止全部服务。
- 只允许本机 MCP，无内置 AI、云同步或自动负荷预警。原始基线不可覆盖，人工与 MCP 共用变更规则。
- 依赖 00 的选型结论。产品 §03、05、11，覆盖 T02、T04、T11，所有数据只使用临时工作区。
- 计划待执行。获准后从仓库根目录逐项运行。每项先验证失败原因，再做最小改动，按路径提交。

## Review Focus

- R1 · C1　路径含空格及中文，重开仍能读同一库。
- R2 · C2　交叠项目集和循环拖放不能让同一对象复制或成为自身祖先。
- R3 · C3　补录重试不得变成二次改写原承诺。
- R4 · C4　同键不同内容、批量中途失败与重启不能重复提交。
- R5 · C5　撤销旧操作不能擦掉用户随后的编辑。

---

## 文件与依赖

所有集成测试使用 core/tests/support/mod.rs 的 `Lab::demo()->Lab`。每个测试以 `let mut h=Lab::demo();` 开始，`h.call(op:&str,args:Value)->Value` 使用真实临时库、固定时钟和自动版本。下列代码为同名测试函数内的断言，`json!` 来自 serde_json。成功返回操作数据，失败返回含 code 的对象。字段名与样本标识见总览。

C1 建立固定的模块注册与分派入口。后续任务在所列模块内添加业务操作，并在所属库根导出命名模块。测试使用真实入口，禁止用独立测试逻辑重算答案。

| 任务 | 文件与职责 | 验证文件 |
| --- | --- | --- |
| C1 | 重开本地库与稳定标识 · `Cargo.toml`、`Cargo.lock`、`core/Cargo.toml`、`core/src/lib.rs`、`core/src/store.rs`、`core/migrations/001.sql`、`core/tests/support/mod.rs` | `core/tests/c1.rs` |
| C2 | 项目集与任意深度任务树 · `core/src/tree.rs`、`core/src/lib.rs` | `core/tests/c2.rs` |
| C3 | 冻结快照与增量补录 · `core/src/baseline.rs`、`core/src/lib.rs` | `core/tests/c3.rs` |
| C4 | 整批校验与原子提交 · `core/src/commit.rs`、`core/src/lib.rs`、`core/tests/support/mod.rs` | `core/tests/c4.rs` |
| C5 | 历史与整组撤销重做 · `core/src/history.rs`、`core/src/lib.rs` | `core/tests/c5.rs` |
| C6 | 归档与回收站恢复 · `core/src/trash.rs`、`core/src/lib.rs` | `core/tests/c6.rs` |

## 实施任务

### Task C1: 重开本地库与稳定标识

**Files:** Create `Cargo.toml`、`Cargo.lock`、`core/Cargo.toml`、`core/src/lib.rs`、`core/src/store.rs`、`core/migrations/001.sql`、`core/tests/support/mod.rs`　Test `core/tests/c1.rs`

**Interfaces:**
- Consumes: V5 确认的本地存储方案和总览样本。
- Produces: `store.rs` 定义 `Store::open(dir:&Path)->Result<Store,Fault>`，`lib.rs` 导出 `execute(s:&mut Store,c:&Context,req:Value)->Value`、Context、Fault。测试提供 `Lab::at(dir:&str)->Lab`、`reopen(&mut self)` 和本卷 Lab 契约。 Lab 同时提供 `file(&self,name:&str)->PathBuf`，在隔离目录创建合成附件。

- [ ] **准备**　获准实施且 M0 通过后才建立根 Cargo 工作区、axis-core 及测试支持。运行 `cargo metadata --no-deps` 确认工作区。 根工作区排除 lab 下的隔离工程。
- [ ] **写失败测试**　`c1`，在上列测试文件覆盖 R1。

```rust
let mut db=Lab::at("研发 甲");
let a=db.call("project.create",json!({"name":"甲"}));
db.reopen();
assert_eq!(db.call("get",json!({"id":a["id"]}))["name"],"甲");
```

- [ ] **红灯**　`cargo test -p axis-core --test c1`，预期 尚无 project.create 或重开后找不到项目。
- [ ] **最小实现**　在 store.rs 使用工作区内版本化迁移，001.sql 定义对象、修订、父路径、事件、回执和快照约束。lib.rs 先支持项目创建及 get。测试库隔离于真实用户目录。 Lab::demo 通过预置快照加载总览样本，无须依赖后续创建操作。
- [ ] **绿灯**　`cargo test -p axis-core --test c1`，预期 test result: ok，0 failed，本项全部断言通过。
- [ ] **提交**

```powershell
$paths = "Cargo.toml Cargo.lock core/Cargo.toml core/src/lib.rs core/src/store.rs core/migrations/001.sql core/tests/support/mod.rs core/tests/c1.rs".Split(" ")
git add -- $paths
git commit --only -m "C1 重开本地库与稳定标识" -- $paths
```

### Task C2: 项目集与任意深度任务树

**Files:** Create `core/src/tree.rs`　Modify `core/src/lib.rs`　Test `core/tests/c2.rs`

**Interfaces:**
- Consumes: C1 的 execute、Store、Context 与全局唯一对象标识。
- Produces: `tree.rs` 的 `tree(s:&Store,req:&Value)->Result<Value,Fault>` 生成查询或变更草案。提供 project、set、stage、task 的创建与编辑、rename以及 tree.move、tree.list。

- [ ] **写失败测试**　`c2`，在上列测试文件覆盖 R2。

```rust
assert_eq!(h.call("tree.list",json!({"sets":["G1","G2"]}))["projects"],json!(["A","B"]));
assert_eq!(h.call("tree.move",json!({"id":"P","parent":"D4"}))["code"],"CYCLE");
assert_eq!(h.call("get",json!({"id":"D4"}))["depth"],4);
```

- [ ] **红灯**　`cargo test -p axis-core --test c2`，预期 FAIL，A 在集合中重复，或将 P 移入 D4 未被拒绝。
- [ ] **最小实现**　按项目标识去重。阶段可空可嵌套，任务层数只数任务祖先。使用迭代遍历，保持手工顺序。跨项目迁移直至 F3 完成前关闭入口，集合移除只删成员关系。
- [ ] **绿灯**　`cargo test -p axis-core --test c2`，预期 test result: ok，0 failed，本项全部断言通过。
- [ ] **提交**

```powershell
$paths = "core/src/tree.rs core/src/lib.rs core/tests/c2.rs".Split(" ")
git add -- $paths
git commit --only -m "C2 项目集与任意深度任务树" -- $paths
```

### Task C3: 冻结快照与增量补录

**Files:** Create `core/src/baseline.rs`　Modify `core/src/lib.rs`　Test `core/tests/c3.rs`

**Interfaces:**
- Consumes: C2 的 tree 与标识，时间均用 ISO 日期。
- Produces: `baseline.rs` 的 `baseline(s:&Store,req:&Value)->Result<Value,Fault>` 提供 freeze、supplement、compare、snapshot。

- [ ] **写失败测试**　`c3`，在上列测试文件覆盖 R3。

```rust
let q=json!({"id":"N","base":"B0"});
assert!(h.call("compare",q.clone())["delta"].is_null());
assert_eq!(h.call("supplement",q.clone())["added"],true);
assert_eq!(h.call("supplement",q)["code"],"ALREADY_FROZEN");
assert_eq!(h.call("compare",json!({"id":"T2","base":"B0"}))["delta"],1);
assert_eq!(h.call("compare",json!({"id":"DONE","base":"B0"}))["actualDelta"],3);
```

- [ ] **红灯**　`cargo test -p axis-core --test c3`，预期 FAIL，N 缺失偏差被当作零，或同项补录可覆盖。
- [ ] **最小实现**　冻结保存成员、类型和日期，补录只可追加已排期缺项。不同项目独立选快照，不能按名称匹配。原计划、当前与实际结束偏差分别计算，节点按单日。
- [ ] **绿灯**　`cargo test -p axis-core --test c3`，预期 test result: ok，0 failed，本项全部断言通过。
- [ ] **提交**

```powershell
$paths = "core/src/baseline.rs core/src/lib.rs core/tests/c3.rs".Split(" ")
git add -- $paths
git commit --only -m "C3 冻结快照与增量补录" -- $paths
```

### Task C4: 整批校验与原子提交

**Files:** Create `core/src/commit.rs`　Modify `core/src/lib.rs`、`core/tests/support/mod.rs`　Test `core/tests/c4.rs`

**Interfaces:**
- Consumes: C1 execute，C2、C3 草案。
- Produces: `commit.rs` 的 `commit(s:&mut Store,c:&Context,req:&Value,changes:&Value)->Result<Value,Fault>`。Lab 提供 `fail_next(point:&str)`。

- [ ] **写失败测试**　`c4`，在上列测试文件覆盖 R4。

```rust
let q=json!({"key":"k","ops":[{"op":"rename","id":"T2","name":"甲"}]});
h.fail_next("receipt");
assert_eq!(h.call("batch",q.clone())["code"],"WRITE_FAILED");
h.reopen();
assert_eq!(h.call("history",json!({}))["count"],0);
let a=h.call("batch",q.clone());
assert!(a["opId"].is_string());
assert_eq!(h.call("batch",q),a);
assert_eq!(h.call("batch",json!({"key":"k","ops":[]}))["code"],"KEY_REUSE");
```

- [ ] **红灯**　`cargo test -p axis-core --test c4`，预期 FAIL，写回执失败已留下历史或同键产生第二次写入。
- [ ] **最小实现**　将全部写操作迁至 commit。按授权主体、工作区和唯一键定位回执，先校验访问权及同键内容，再核版本。以同一事务写全部差异、一个事件组及回执，错误完整回滚。
- [ ] **绿灯**　`cargo test -p axis-core --test c4`，预期 test result: ok，0 failed，本项全部断言通过。
- [ ] **提交**

```powershell
$paths = "core/src/commit.rs core/src/lib.rs core/tests/support/mod.rs core/tests/c4.rs".Split(" ")
git add -- $paths
git commit --only -m "C4 整批校验与原子提交" -- $paths
```

### Task C5: 历史与整组撤销重做

**Files:** Create `core/src/history.rs`　Modify `core/src/lib.rs`　Test `core/tests/c5.rs`

**Interfaces:**
- Consumes: C4 commit 与事件前后值。
- Produces: `history.rs` 的 `history(s:&Store,req:&Value)->Result<Value,Fault>` 提供 history、undo、redo、history.clear。

- [ ] **写失败测试**　`c5`，在上列测试文件覆盖 R5。

```rust
let a=h.call("rename",json!({"id":"T2","name":"甲"}));
h.call("rename",json!({"id":"T2","name":"乙"}));
assert_eq!(h.call("undo",json!({"opId":a["opId"]}))["code"],"CONFLICT");
assert_eq!(h.call("get",json!({"id":"T2"}))["name"],"乙");
assert_eq!(h.call("history",json!({}))["count"],2);
```

- [ ] **红灯**　`cargo test -p axis-core --test c5`，预期 FAIL，撤销甲覆盖了后写入的乙。
- [ ] **最小实现**　按实际受影响字段核对当前值，撤销和重做追加补偿事件。新写入关闭旧重做分支。永久保留历史，主动清理先列不可恢复范围并确认。保存来源、原因、时间与影响对象。
- [ ] **绿灯**　`cargo test -p axis-core --test c5`，预期 test result: ok，0 failed，本项全部断言通过。
- [ ] **提交**

```powershell
$paths = "core/src/history.rs core/src/lib.rs core/tests/c5.rs".Split(" ")
git add -- $paths
git commit --only -m "C5 历史与整组撤销重做" -- $paths
```

### Task C6: 归档与回收站恢复

**Files:** Create `core/src/trash.rs`　Modify `core/src/lib.rs`　Test `core/tests/c6.rs`

**Interfaces:**
- Consumes: C2 tree、C4 commit、C5 history。
- Produces: `trash.rs` 的 `trash(s:&Store,req:&Value)->Result<Value,Fault>` 提供 archive、unarchive、trash、restore、purge。

- [ ] **写失败测试**　`c6`，在上列测试文件验证主路径。

```rust
h.call("trash",json!({"id":"P"}));
assert_eq!(h.call("purge",json!({"id":"P"}))["code"],"CONFIRM_REQUIRED");
h.call("restore",json!({"id":"P"}));
assert_eq!(h.call("get",json!({"id":"D4"}))["depth"],4);
```

- [ ] **红灯**　`cargo test -p axis-core --test c6`，预期 FAIL，未确认永久删除没有返回 CONFIRM_REQUIRED。
- [ ] **最小实现**　归档离开活动视图。回收站处理实际子树，恢复缺失父级时要求重选。永久删除须本机确认，清除可恢复正文与无引用托管附件并保留必要冻结事实。不删除外部原文件。
- [ ] **绿灯**　`cargo test -p axis-core --test c6`，预期 test result: ok，0 failed，本项全部断言通过。
- [ ] **核对交付物**　运行 `cargo test -p axis-core`，重启后历史、回执与树结构断言均通过。
- [ ] **提交**

```powershell
$paths = "core/src/trash.rs core/src/lib.rs core/tests/c6.rs".Split(" ")
git add -- $paths
git commit --only -m "C6 归档与回收站恢复" -- $paths
```
