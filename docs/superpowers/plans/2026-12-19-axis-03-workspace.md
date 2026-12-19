# AXIS 03 · 字段、保存视图与任务内容 Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** 证明同一任务在各个视图中的内容、颜色、模板和引用始终一致。

**Architecture:** 数据定义与记录值分开，视图保存配置及稳定标识。正文、附件与引用随工作区保存，通过同一业务入口检索。

**Tech Stack:** 沿用 01 的 Rust 与 SQLite。正文使用带版本的结构化块，附件存托管内容或外部引用。

**Spec:** [产品规范 v1.0](../specs/2026-12-19-axis-product-design.md) · [UI/UX v1.0](../specs/2026-12-19-axis-ui-ux-design.md) · [总览与共用契约](2026-12-19-axis-windows.md)

## Global Constraints

- Windows 优先、单人单机、本地数据、离线可用，关闭窗口可驻留托盘，完全退出停止全部服务。
- 只允许本机 MCP，无内置 AI、云同步或自动负荷预警。原始基线不可覆盖，人工与 MCP 共用变更规则。
- 依赖 01、02。覆盖产品 §07–08、10 及 T08、T09。无通用公式、独立文档树或多标签页。
- 计划待执行。获准后从仓库根目录逐项运行。每项先验证失败原因，再做最小改动，按路径提交。

## Review Focus

- R1 · F1　显式清空与恢复继承必须可区分。
- R2 · F2　多选跨组和项目集重叠不能使合计翻倍。
- R3 · F3　相同模板应用两次后相互独立，不能泄漏原实例历史。
- R4 · F4　重命名或移入回收站不应让引用指向同名新对象。
- R5 · F5　删除外链或共享引用时不应删除用户文件。

---

## 文件与依赖

所有集成测试使用 core/tests/support/mod.rs 的 `Lab::demo()->Lab`。每个测试以 `let mut h=Lab::demo();` 开始，`h.call(op:&str,args:Value)->Value` 使用真实临时库、固定时钟和自动版本。下列代码为同名测试函数内的断言，`json!` 来自 serde_json。成功返回操作数据，失败返回含 code 的对象。字段名与样本标识见总览。 F1–F5 统一接入 C4 的事务。涉及本地文件的测试以 Lab 独立临时目录为边界。

| 任务 | 文件与职责 | 验证文件 |
| --- | --- | --- |
| F1 | 字段、继承与颜色 · `core/src/fields.rs`、`core/src/lib.rs` | `core/tests/f1.rs` |
| F2 | 五类入口与独立保存配置 · `core/src/views.rs`、`core/src/lib.rs` | `core/tests/f2.rs` |
| F3 | 复制模板和跨项目迁移 · `core/src/templates.rs`、`core/src/lib.rs` | `core/tests/f3.rs` |
| F4 | 正文块、进展与全局搜索 · `core/src/content.rs`、`core/src/lib.rs` | `core/tests/f4.rs` |
| F5 | 托管文件与外部引用 · `core/src/attachments.rs`、`core/src/lib.rs` | `core/tests/f5.rs` |

## 实施任务

### Task F1: 字段、继承与颜色

**Files:** Create `core/src/fields.rs`　Modify `core/src/lib.rs`　Test `core/tests/f1.rs`

**Interfaces:**
- Consumes: C2 tree、S4 rollup。
- Produces: `core/src/fields.rs` 的 `fields(s:&Store,req:&Value)->Result<Value,Fault>`，操作 field.define、field.edit、field.convert、field.archive、value.set、value.get、color.resolve。

- [ ] **写失败测试**　`f1`，在上列测试文件覆盖 R1。

```rust
let q=json!({"id":"T2","field":"priority"});
h.call("value.set",json!({"id":"T2","field":"priority","value":null}));
assert!(h.call("value.get",q.clone())["value"].is_null());
h.call("value.set",json!({"id":"T2","field":"priority","inherit":true}));
assert_eq!(h.call("value.get",q)["value"],"高");
```

- [ ] **红灯**　`cargo test -p axis-core --test f1`，预期 FAIL，显式清空被父值覆盖或恢复继承后仍为空。
- [ ] **最小实现**　区分全局与项目定义，支持产品 §07 所列字段。显式值优先，其次最近父级、项目、空。转换先预览，停用软归档。先取手动颜色再按视图字段着色。
- [ ] **绿灯**　`cargo test -p axis-core --test f1`，预期 test result: ok，0 failed，本项全部断言通过。
- [ ] **提交**

```powershell
$paths = "core/src/fields.rs core/src/lib.rs core/tests/f1.rs".Split(" ")
git add -- $paths
git commit --only -m "F1 字段、继承与颜色" -- $paths
```

### Task F2: 五类入口与独立保存配置

**Files:** Create `core/src/views.rs`　Modify `core/src/lib.rs`　Test `core/tests/f2.rs`

**Interfaces:**
- Consumes: C2 tree、S3 daily、S5 node.list、F1 字段。
- Produces: `core/src/views.rs` 的 `views(s:&Store,req:&Value)->Result<Value,Fault>`，操作 view.save、view.list、view.copy、view.delete、view.read。

- [ ] **写失败测试**　`f2`，在上列测试文件覆盖 R2。

```rust
let q=json!({"id":"mix","sets":["G1","G2"],"group":["labels","project"],"where":{"id":"E"}});
h.call("view.save",q);h.reopen();
let v=h.call("view.read",json!({"id":"mix"}));
assert_eq!((v["count"].as_u64(),v["minutes"].as_u64()),(Some(1),Some(240)));
```

- [ ] **红灯**　`cargo test -p axis-core --test f2`，预期 FAIL，跨组后重复累计超过 240 分钟。
- [ ] **最小实现**　按标识去重后再聚合，按属性分组不重写层级。保存范围、相对日期、列序与冻结、筛选、排序、分组、着色、基线、尺度、密度和折叠。解析本周用当前日历。
- [ ] **绿灯**　`cargo test -p axis-core --test f2`，预期 test result: ok，0 failed，本项全部断言通过。
- [ ] **提交**

```powershell
$paths = "core/src/views.rs core/src/lib.rs core/tests/f2.rs".Split(" ")
git add -- $paths
git commit --only -m "F2 五类入口与独立保存配置" -- $paths
```

### Task F3: 复制模板和跨项目迁移

**Files:** Create `core/src/templates.rs`　Modify `core/src/lib.rs`　Test `core/tests/f3.rs`

**Interfaces:**
- Consumes: C2 tree.move、C3 基线、S5 links、F1 字段。
- Produces: `core/src/templates.rs` 的 `templates(s:&Store,req:&Value)->Result<Value,Fault>`，操作 template.save、template.apply、move.preview、move.commit。

- [ ] **写失败测试**　`f3`，在上列测试文件覆盖 R3。

```rust
let q=json!({"id":"tpl","target":"B"});
let x=h.call("template.apply",q.clone());
let y=h.call("template.apply",q);
assert!(x["newId"].is_string() && y["newId"].is_string());
assert_ne!(x["newId"],y["newId"]);
assert_eq!(x["copiedActualMin"],0);
```

- [ ] **红灯**　`cargo test -p axis-core --test f3`，预期 FAIL，模板副本共用标识或带入实际工时。
- [ ] **最小实现**　四类模板复制结构、定义、正文骨架与相对排期，内部引用重新关联，外链和附件显式选择。跨项目移动保留原标识，预览字段映射、双端权限及原基线归属，未映射旧值可找回。
- [ ] **绿灯**　`cargo test -p axis-core --test f3`，预期 test result: ok，0 failed，本项全部断言通过。
- [ ] **提交**

```powershell
$paths = "core/src/templates.rs core/src/lib.rs core/tests/f3.rs".Split(" ")
git add -- $paths
git commit --only -m "F3 复制模板和跨项目迁移" -- $paths
```

### Task F4: 正文块、进展与全局搜索

**Files:** Create `core/src/content.rs`　Modify `core/src/lib.rs`　Test `core/tests/f4.rs`

**Interfaces:**
- Consumes: C4 commit、C5 history 和 F1 字段。
- Produces: `core/src/content.rs` 的 `content(s:&Store,req:&Value)->Result<Value,Fault>`，操作 document.save、document.get、reference.list、log.append、search。

- [ ] **写失败测试**　`f4`，在上列测试文件覆盖 R4。

```rust
h.call("document.save",json!({"id":"P","blocks":[{"type":"mention","target":"T2"}]}));
h.call("rename",json!({"id":"T2","name":"新选型"}));
assert_eq!(h.call("reference.list",json!({"id":"T2"}))["from"],json!(["P"]));
assert_eq!(h.call("search",json!({"text":"新选型"}))["first"],"T2");
```

- [ ] **补测失效引用**　回收 T2，创建同名新任务，断言 `assert_eq!(h.call("document.get",json!({"id":"P"}))["blocks"][0]["target"],"T2");`
- [ ] **红灯**　`cargo test -p axis-core --test f4`，预期 FAIL，改名后找不到引用或命中旧名称。
- [ ] **最小实现**　持久化 §08 全部块类型、反向引用、工作日志及备注。搜索项目、任务、正文、备注、字段，区分归档和回收站。引用只跟随标识，目标失效保留可重连提示。
- [ ] **绿灯**　`cargo test -p axis-core --test f4`，预期 test result: ok，0 failed，本项全部断言通过。
- [ ] **提交**

```powershell
$paths = "core/src/content.rs core/src/lib.rs core/tests/f4.rs".Split(" ")
git add -- $paths
git commit --only -m "F4 正文块、进展与全局搜索" -- $paths
```

### Task F5: 托管文件与外部引用

**Files:** Create `core/src/attachments.rs`　Modify `core/src/lib.rs`　Test `core/tests/f5.rs`

**Interfaces:**
- Consumes: C6 purge 和 F4 正文。
- Produces: `core/src/attachments.rs` 的 `attachments(s:&Store,req:&Value)->Result<Value,Fault>`，操作 attachment.add、attachment.list、attachment.remove、attachment.relink。

- [ ] **写失败测试**　`f5`，在上列测试文件覆盖 R5。

```rust
let p=h.file("样机 01.png");
let a=h.call("attachment.add",json!({"id":"E","mode":"link","path":p}));
h.call("attachment.remove",json!({"id":"E","ref":a["ref"]}));
assert!(p.is_file());
```

- [ ] **补测共享**　样本 E 和 K 共用托管附件 SHARED，调用 `h.call("attachment.remove",json!({"id":"K","ref":"SHARED"}));` 后断言 `assert_eq!(h.call("attachment.list",json!({"id":"E"}))["available"],1);`
- [ ] **红灯**　`cargo test -p axis-core --test f5`，预期 FAIL，解除引用后临时源文件消失。
- [ ] **最小实现**　用户选取路径仅适用于桌面授权上下文。托管内容按共享标识管理，验证写入后再关联，清理最后一个引用前核对存活记录。绝不移除外链源。
- [ ] **绿灯**　`cargo test -p axis-core --test f5`，预期 test result: ok，0 failed，本项全部断言通过。
- [ ] **提交**

```powershell
$paths = "core/src/attachments.rs core/src/lib.rs core/tests/f5.rs".Split(" ")
git add -- $paths
git commit --only -m "F5 托管文件与外部引用" -- $paths
```
