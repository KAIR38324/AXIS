# AXIS 04 · 桌面宿主、离线运行与恢复 Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** 交付可离线唤起、驻留和明确退出的 Windows 外壳，并可从独立备份恢复。

**Architecture:** 一个安装单元持有唯一工作区与命令通道，界面与托盘共享它。备份一致性与恢复切换分开测试。

**Tech Stack:** 候选 Tauri 2、Rust、WebView2、SQLite、React、TypeScript、Vite。版本由 V5 的实测锁定。

**Spec:** [产品规范 v1.0](../specs/2026-12-19-axis-product-design.md) · [UI/UX v1.0](../specs/2026-12-19-axis-ui-ux-design.md) · [总览与共用契约](2026-12-19-axis-windows.md)

## Global Constraints

- Windows 优先、单人单机、本地数据、离线可用，关闭窗口可驻留托盘，完全退出停止全部服务。
- 只允许本机 MCP，无内置 AI、云同步或自动负荷预警。原始基线不可覆盖，人工与 MCP 共用变更规则。
- 依赖 01–03。产品 §02、10、11 的 T01、T12。关闭主窗口继续计时，完全退出停止所有相关进程。
- 计划待执行。获准后从仓库根目录逐项运行。每项先验证失败原因，再做最小改动，按路径提交。

## Review Focus

- R1 · D1　同一目录第二次启动聚焦原会话，不创建另一个写库者。
- R2 · D2　保存失败时退出不能静默丢输入。
- R3 · D3　休眠数日后唤醒补一份，保留手工备份。
- R4 · D4　损坏包与丢失外链不会破坏现库。
- R5 · D5　迁移中目标断开，旧目录仍是可信数据源。

---

## 文件与依赖

使用 `desktop/tests/support/mod.rs` 的 `Rig::demo()->Rig`，在独立临时目录装入总览样本。每个 Rust 用例以 `let mut r=Rig::demo();` 开始。`r.call(op:&str,args:Value)->Value` 通过真实宿主命令路径操作隔离库，仅替换系统时钟、启动注册与更新源。

| 任务 | 文件与职责 | 验证文件 |
| --- | --- | --- |
| D1 | 本机窗口与单一写入入口 · `Cargo.toml`、`Cargo.lock`、`package.json`、`pnpm-lock.yaml`、`desktop/Cargo.toml`、`desktop/build.rs`、`desktop/tauri.conf.json`、`desktop/src/lib.rs`、`desktop/src/main.rs`、`desktop/tests/support/mod.rs`、`ui/index.html`、`ui/src/main.tsx`、`ui/src/bridge.ts`、`ui/vite.config.ts`、`ui/tsconfig.json` | `desktop/tests/d1.rs` |
| D2 | 托盘、计时与安全退出 · `desktop/src/lifecycle.rs`、`desktop/src/lib.rs`、`desktop/src/tray.rs` | `desktop/tests/d2.rs` |
| D3 | 每日与手动一致性备份 · `desktop/src/backup.rs`、`desktop/src/lib.rs` | `desktop/tests/d3.rs` |
| D4 | 隔离校验与整库恢复 · `desktop/src/restore.rs`、`desktop/src/lib.rs` | `desktop/tests/d4.rs` |
| D5 | 存储迁移与本地设置 · `desktop/src/preferences.rs`、`desktop/src/lib.rs`、`ui/src/Preferences.tsx`、`ui/src/main.tsx` | `desktop/tests/d5.rs` |

## 实施任务

### Task D1: 本机窗口与单一写入入口

**Files:** Create `desktop/Cargo.toml`、`desktop/build.rs`、`desktop/tauri.conf.json`、`desktop/src/lib.rs`、`desktop/src/main.rs`、`desktop/tests/support/mod.rs`、`ui/index.html`、`ui/src/main.tsx`、`ui/src/bridge.ts`、`ui/vite.config.ts`、`ui/tsconfig.json`　Modify `Cargo.toml`、`Cargo.lock`、`package.json`、`pnpm-lock.yaml`　Test `desktop/tests/d1.rs`

**Interfaces:**
- Consumes: C1 execute、S7 timer、F2 view.read。
- Produces: `desktop/src/lib.rs` 定义 `Host::open(path:&Path)->Result<Host,Fault>` 和 `Host::dispatch(&mut self,req:Value)->Value`。`bridge.ts` 导出 `call(op:string,args:Args):Promise<Data>` 与 `subscribe(fn:(event:Change)=>void):()=>void`，类型见总览。 Rig 提供 `fail(&mut self,point:&str)`、`advance_days(&mut self,n:u32)`。

- [ ] **准备**　在现有 C1 工作区注册 axis-desktop，创建候选最小清单和本地资源配置，注册根 pnpm dev、build、typecheck、desktop 命令及受版本控制的锁文件。
- [ ] **写失败测试**　`d1`，在上列测试文件覆盖 R1。

```rust
let a=r.call("host.launch",json!({}));
let b=r.call("host.launch",json!({}));
assert_eq!(a["workspace"],b["workspace"]);
assert_eq!(b["writers"],1);
```

- [ ] **红灯**　`cargo test -p axis-desktop --test d1`，预期 FAIL，第二个启动请求创建第二个写入实例。
- [ ] **最小实现**　同一用户再次启动聚焦原窗口。仅本机窗口向宿主发受控调用，绑定本地身份，业务变更提交后发布 Change。首次打开可离线查看空项目并创建记录。
- [ ] **绿灯**　`cargo test -p axis-desktop --test d1`，预期 test result: ok，0 failed，本项全部断言通过。
- [ ] **核对交付物**　运行 `pnpm desktop dev` 两次，只出现一个可操作工作区。断网重新打开，刚创建的项目仍在。
- [ ] **提交**

```powershell
$paths = "Cargo.toml Cargo.lock package.json pnpm-lock.yaml desktop/Cargo.toml desktop/build.rs desktop/tauri.conf.json desktop/src/lib.rs desktop/src/main.rs desktop/tests/support/mod.rs ui/index.html ui/src/main.tsx ui/src/bridge.ts ui/vite.config.ts ui/tsconfig.json desktop/tests/d1.rs".Split(" ")
git add -- $paths
git commit --only -m "D1 本机窗口与单一写入入口" -- $paths
```

### Task D2: 托盘、计时与安全退出

**Files:** Create `desktop/src/lifecycle.rs`、`desktop/src/tray.rs`　Modify `desktop/src/lib.rs`　Test `desktop/tests/d2.rs`

**Interfaces:**
- Consumes: D1 Host，S7 timer.stop，F4 document.save。
- Produces: `lifecycle.rs` 提供 `transition(host:&mut Host,action:&str)->Result<Value,Fault>`，支持 hide、reopen、login、quit、status。tray.rs 接入原生事件。

- [ ] **写失败测试**　`d2`，在上列测试文件覆盖 R2。

```rust
r.call("timer.start",json!({"id":"E"}));
assert_eq!(r.call("hide",json!({}))["timer"],"running");
r.fail("flush");
assert_eq!(r.call("quit",json!({}))["code"],"UNSAVED");
assert_eq!(r.call("status",json!({}))["alive"],true);
```

- [ ] **补测正常退出**　另建独立测试 quit_ok，先启动计时再断言 `assert_eq!(r.call("quit",json!({}))["activeServices"],0);` 计时段只结清一次。
- [ ] **红灯**　`cargo test -p axis-desktop --test d2`，预期 FAIL，写入失败时窗口与服务仍退出。
- [ ] **最小实现**　关闭先提交编辑再释放界面，显式退出先阻止新写入，再处理未决写入、计时和服务。失败允许重试。登录启动可选且默认关闭。
- [ ] **绿灯**　`cargo test -p axis-desktop --test d2`，预期 test result: ok，0 failed，本项全部断言通过。
- [ ] **核对交付物**　运行 `cargo test -p axis-desktop --test d2 quit_ok` 至少一个通过，关闭主窗口后重开未重复计时。
- [ ] **提交**

```powershell
$paths = "desktop/src/lifecycle.rs desktop/src/lib.rs desktop/src/tray.rs desktop/tests/d2.rs".Split(" ")
git add -- $paths
git commit --only -m "D2 托盘、计时与安全退出" -- $paths
```

### Task D3: 每日与手动一致性备份

**Files:** Create `desktop/src/backup.rs`　Modify `desktop/src/lib.rs`　Test `desktop/tests/d3.rs`

**Interfaces:**
- Consumes: D1 Host 与 F5 托管附件索引。
- Produces: `backup.rs` 定义 `backup(host:&mut Host,kind:&str)->Result<Value,Fault>`，kind 为 manual 或 daily。

- [ ] **写失败测试**　`d3`，在上列测试文件覆盖 R3。

```rust
r.call("backup",json!({"kind":"manual"}));
r.advance_days(33);\nlet b=r.call("backup",json!({"kind":"daily"}));\nassert_eq!(b["created"],1);\nassert_eq!(r.call("backup",json!({"kind":"daily"}))["created"],0);
assert_eq!(r.call("backup.list",json!({}))["manual"],1);
```

- [ ] **补测失败回退**　独立用例先生成日备份，时钟推进 33 日，注入 `r.fail("backup.verify");` 后触发备份。断言 `assert_eq!(r.call("backup.list",json!({}))["daily"],1);`，成功重试后仅保留新副本。
- [ ] **红灯**　`cargo test -p axis-desktop --test d3`，预期 FAIL，补跑多次、重复生成日备份或误清手工副本。
- [ ] **最小实现**　同一修订取得数据库与附件快照。清单含格式版本、对象计数、文件校验和外链说明。排除凭据、临时状态和其他备份。核验成功后按可调 30 天策略清理自动副本，失败保留最后可用版本。
- [ ] **绿灯**　`cargo test -p axis-desktop --test d3`，预期 test result: ok，0 failed，本项全部断言通过。
- [ ] **提交**

```powershell
$paths = "desktop/src/backup.rs desktop/src/lib.rs desktop/tests/d3.rs".Split(" ")
git add -- $paths
git commit --only -m "D3 每日与手动一致性备份" -- $paths
```

### Task D4: 隔离校验与整库恢复

**Files:** Create `desktop/src/restore.rs`　Modify `desktop/src/lib.rs`　Test `desktop/tests/d4.rs`

**Interfaces:**
- Consumes: D3 backup、D2 transition，C4 回执。
- Produces: `restore.rs` 定义 `restore(host:&mut Host,path:&Path,confirmed:bool)->Result<Value,Fault>`。确认只来自本机授权流程。

- [ ] **写失败测试**　`d4`，在上列测试文件覆盖 R4。

```rust
let before=r.call("status",json!({}))["workspace"].clone();
assert_eq!(r.call("restore.preview",json!({"fixture":"broken"}))["code"],"INVALID_BACKUP");
assert_eq!(r.call("status",json!({}))["workspace"],before);
```

- [ ] **补测有效包**　测试夹具建立托管文件和一条已失效外链，恢复有效包后断言 `assert_eq!(r.call("attachment.list",json!({"id":"E"}))["missing"],1);` 托管文件仍能打开。
- [ ] **红灯**　`cargo test -p axis-desktop --test d4`，预期 FAIL，损坏包未被拒绝或原工作区发生变化。
- [ ] **最小实现**　校验格式、清单、空间及目标路径，拒绝目录外成员。先展示覆盖影响和失联引用，本机确认后保留回退副本，暂停写入和计时，独立目录核验后切换。旧会话、旧授权和撤销栈失效。
- [ ] **绿灯**　`cargo test -p axis-desktop --test d4`，预期 test result: ok，0 failed，本项全部断言通过。
- [ ] **提交**

```powershell
$paths = "desktop/src/restore.rs desktop/src/lib.rs desktop/tests/d4.rs".Split(" ")
git add -- $paths
git commit --only -m "D4 隔离校验与整库恢复" -- $paths
```

### Task D5: 存储迁移与本地设置

**Files:** Create `desktop/src/preferences.rs`、`ui/src/Preferences.tsx`　Modify `desktop/src/lib.rs`、`ui/src/main.tsx`　Test `desktop/tests/d5.rs`

**Interfaces:**
- Consumes: D1 call，D3 backup，D4 restore。
- Produces: `preferences.rs` 的 `preferences(host:&mut Host,req:&Value)->Result<Value,Fault>` 提供 storage.move、settings、update.check。`Preferences.tsx` 导出 `Preferences():ReactElement`。

- [ ] **写失败测试**　`d5`，在上列测试文件覆盖 R5。

```rust
let old=r.call("settings",json!({}))["root"].clone();
r.fail("copy");
assert_eq!(r.call("storage.move",json!({"to":"second"}))["code"],"MOVE_FAILED");
assert_eq!(r.call("settings",json!({}))["root"],old);
```

- [ ] **红灯**　`cargo test -p axis-desktop --test d5`，预期 FAIL，迁移失败后工作目录已指向新位置。
- [ ] **最小实现**　设置页面提供数据目录、备份保留天数、手动备份、恢复预览、开机启动和更新检查。核验通过才切换路径。旧目录不可达时提示重新定位。断网不阻塞，安装需用户选择。
- [ ] **绿灯**　`cargo test -p axis-desktop --test d5`，预期 test result: ok，0 failed，本项全部断言通过。
- [ ] **核对交付物**　运行 `pnpm typecheck` 及 `cargo test -p axis-desktop`，类型无误且所有桌面测试通过。
- [ ] **提交**

```powershell
$paths = "desktop/src/preferences.rs desktop/src/lib.rs ui/src/Preferences.tsx ui/src/main.tsx desktop/tests/d5.rs".Split(" ")
git add -- $paths
git commit --only -m "D5 存储迁移与本地设置" -- $paths
```
