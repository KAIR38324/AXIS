# AXIS

AXIS 是一款在 Windows 本地运行的多项目排期工具。在甘特图上对齐多个项目的计划，再到「我的一天」查看当天要做的事和预计投入。

**[下载最新版本](https://github.com/KAIR38324/AXIS/releases/latest)** · [MCP 工具与示例](docs/evidence/mcp-coverage.md) · [UI15 验收记录](docs/evidence/ui15-interactions.md)

[开发路线图](ROADMAP.md) · [待办清单](https://github.com/KAIR38324/AXIS/issues) · [版本里程碑](https://github.com/KAIR38324/AXIS/milestones)

## 安装与升级

在 Release 的附件中选择 x64 中文版 `.msi`。运行需要 Microsoft Edge WebView2。首版 v0.1.0 对应 UI15，安装包未做 Windows 代码签名。下载后可在 PowerShell 中计算 SHA-256，与同一版本的 `SHA256SUMS.txt` 核对。

```powershell
Get-FileHash -Algorithm SHA256 -LiteralPath .\AXIS_0.1.0_x64_zh-CN.msi
```

升级前建议先导出备份，选择「本地设置 → 完全退出」后再运行安装包。单击窗口右上角的关闭按钮会让 AXIS 留在托盘。

## 第一次使用

1. **打开项目总览。** 从开始页新建项目，或导入示范项目。在总览中切换「仅看未完成」可以保留未完成任务的项目和阶段层级。
2. **安排任务。** 拖动彩色时间条调整日期。首次排期记录原始基线，后续改期仍保留这组日期。按住 Ctrl 重连已有依赖可以解除关系。
3. **查看今天。** 每日大纲按项目分组，任务显示所属阶段、基线和偏差。「显示属性」可调整字段。已排期但未估时的任务也会出现在当天清单中。
4. **处理变更。** 已完成任务的排期会锁定。新增工作可在原项目下另建任务，原任务需要返工时可在详情里重新打开，或把手动设置的完成度调低。

## 连接本地 AI 助手

保持 AXIS 运行，在「本地设置 → 助手连接」中选择允许访问的项目和操作。把生成的配置保存在助手的本机设置中。客户端通过 `axis-desktop.exe --mcp` 使用 stdio 通信，连接后可调用 `tools/list` 查看获准使用的工具。

仓库保存源代码与开发文档。项目、附件、备份和授权凭据由本机管理。请勿把含令牌的配置提交到 Git。

## 源码导航

| 目录 | 内容 |
| --- | --- |
| [core](core) | Rust 排期、进度汇总、日程与本地存储 |
| [desktop](desktop) | Tauri 桌面宿主、托盘、备份与打包 |
| [ui](ui) | React 和 TypeScript 界面 |
| [mcp](mcp) | MCP 工具、权限和本机通信 |
| [e2e](e2e) | Playwright 交互测试 |
