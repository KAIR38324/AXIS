# 我的一天 · 桌面验收记录

2026-12-21，基于 [确认稿](../superpowers/specs/2026-12-21-axis-daily-outline-design.md)。桌面应用保留原工作区，测试通过独立配置和合成数据完成。

| 检查项 | 结果 |
| --- | --- |
| 数据与权限 | Rust 工作区 231 项通过，包含 MCP 27 项。覆盖跨日、显式零工时、日勾选、版本冲突、授权隔离、原子转换、历史和备份恢复。 |
| 界面 | Playwright 26 项通过，涉及 daily-outline、connect、motion、w1、w2。覆盖输入与重开、折叠、月历溢出、跨日工时、缩小窗口、减少动效、任务详情和依赖连线。 |
| 打包 | TypeScript 检查、Vite 构建、Tauri 发布构建成功。MSI 为 5,038,080 字节。 |
| 桌面实测 | 由 MSI 解出的 EXE 在独立工作区导入 3 个并行项目，清单 5 项、195 分钟，其中 2 项未估时。日大纲和月历均通过桌面窗口检查。 |
| 双向联调 | 通过应用设置签发仅用于测试库的授权，以同一 EXE 启动 stdio 客户端通道。写入 25 分钟待办与缩进笔记，窗口勾选，MCP 读回后将待办转成项目任务。项目清单变为 6 项、220 分钟，跳转月历并重启仍能找到任务和子笔记。 |
| 覆盖安装 | 原程序正常退出，先备份数据、程序与快捷方式。安装退出码 0，旧包已被替换。启动前核对 SQLite 与备份哈希，启动后通过完整性快速检查，逐条比对对象、字段、视图、工作日历和模板。原快捷方式启动成功，实际安装实例可进入每日大纲。 |

## 重现

在 D 盘设置项目开发缓存、临时目录和独立的 AXIS_TEST_OUTPUT。使用仓库内锁定的依赖。下列桌面脚本要求传入 D 盘解包后的测试程序，会使用新的临时配置目录，测试助手的授权只在该测试配置中有效。

```powershell
cargo test --workspace --locked --offline
pnpm typecheck
pnpm exec playwright test e2e/daily-outline.spec.ts e2e/connect.spec.ts e2e/motion.spec.ts e2e/w1.spec.ts e2e/w2.spec.ts --workers=1
pnpm desktop build --bundles msi
.\qa\verify-daily.ps1 -Exe $ExtractedExe
```

MCP 的授权、参数和例子见 [工具说明](mcp-coverage.md)。项目清单由 `agenda` 读取，手写内容及任务位置由 `outline_get` 读取，同一分组的修改要携带最新修订号。通过 `outline_promote` 可将手写项和子树归入目标项目。与桌面同时修改同一组时，先保留本地输入，提示冲突。

本轮没有执行完整性能长测和最终发布审查。手写待办计时在结束后按分钟保存，项目任务继续使用原有工作区计时器。
