# 更新日志

## AXIS v0.2.1 · Windows 中文 EXE 安装版

**下载 [AXIS_0.2.1_x64-setup.exe](https://github.com/KAIR38324/AXIS/releases/download/v0.2.1/AXIS_0.2.1_x64-setup.exe)**，双击运行即可为当前用户安装。适用于 Windows x64，建议使用受支持的 Windows 10 或 Windows 11 系统。

### 安装体验

- 默认提供简体中文 EXE 安装向导，保留 v0.2.0 的甘特图、每日计划和 MCP 功能。
- 安装器会检测 Microsoft Edge WebView2 运行时。已有时跳过安装，缺少时用内置的微软引导程序联网下载并安装。
- 如果电脑离线且缺少 WebView2，请先在其他电脑上下载[微软官方 Evergreen 独立安装程序](https://developer.microsoft.com/microsoft-edge/webview2/)，复制到目标电脑安装，再运行 AXIS 安装包。

### 使用说明

此文件是安装向导。安装后从快捷方式启动 AXIS，MCP 客户端仍使用安装目录内的 `axis-desktop.exe --mcp`。已有安装请先导出备份并完全退出 AXIS，避免同时保留两种安装方式。

安装包未做 Windows 代码签名。可在 PowerShell 中计算 SHA-256，与附件 `SHA256SUMS.txt` 核对。

```powershell
Get-FileHash -Algorithm SHA256 -LiteralPath .\AXIS_0.2.1_x64-setup.exe
```

[上一版功能更新](https://github.com/KAIR38324/AXIS/releases/tag/v0.2.0) · [本次提交](https://github.com/KAIR38324/AXIS/compare/v0.2.0...v0.2.1)

## AXIS v0.2.0 · 甘特图排序、阶段显隐与新日历

相比 v0.1.0（UI15），这版可以直接在甘特图上调整条目顺序，按阶段收起整组工作，也能在新建任务时用月历选择日期范围。使用本地 AI 助手的用户还可以预览删除影响、核对写入结果，并在 AXIS 重启后恢复连接。

### 甘特图

- 拖动左侧条目或时间条上下排序。移动阶段时保留子树，跨项目移动先预览再确认。
- 拖动属性列与时间轴之间的分界线，调整整个左侧区域的宽度。
- 按类型筛选任务、阶段或里程碑，搜索单个条目，或只显示指定阶段及其子项。
- **修复隐藏阶段后子任务跳到上层的问题。** 点击阶段旁的眼睛会连同子项一起隐藏，恢复时保留折叠状态和原有的单项设置。只想隐藏标题时，右键选择「仅隐藏此条目」。
- 选中已排期的里程碑后，橙色竖虚线对齐对应日期，方便跨项目核对节点。

### 新建任务

- 任务、阶段和里程碑共用等高卡片。切换类型时，底部按钮保持原位。阶段显示子项汇总规则。
- 起止日期默认今天，从甘特图框选新建时沿用所选区间。可一键切换到「暂不排期」。
- 新月历支持跨月选取、日期区间高亮、手动输入和键盘操作。按 Esc 收起日历，点击卡片外部会取消新建并放弃未提交内容。

### MCP 与本地助手

- 已授权的客户端可以先启动。AXIS 重启后，下次调用会尝试重新连接。离线请求不排队，已发出的写操作不会自动重放。
- `tree_move` 支持移动里程碑和已完成任务。明确 `before`、`after`、`index` 的定位规则，补充字段类型、枚举和错误提示。
- 用 `trash_preview` 预览移入回收站的条目及相关依赖。写入后可查看 `changes` 回执，在「本地设置 → 助手连接」检查最近 100 条桌面请求。
- `duration` 可按自然日或个人工作日历计算工期。大小周与手动调休生效，法定节假日需自行设置。

### 安装与升级

1. 下载 **AXIS_0.2.0_x64_zh-CN.msi**。适用于 Windows x64，需已安装 Microsoft Edge WebView2 运行时。安装包未做 Windows 代码签名。
2. 升级前建议导出备份，在「本地设置」中选择「完全退出」。若正在使用 MCP，先断开助手中的 AXIS 连接，再运行安装包。
3. 升级后重新打开 AXIS，在助手端重连一次并刷新工具列表，以加载新版 MCP 进程。

下载后可在 PowerShell 中核对文件哈希，结果应与同一版本的 `SHA256SUMS.txt` 一致。

```powershell
Get-FileHash -Algorithm SHA256 -LiteralPath .\AXIS_0.2.0_x64_zh-CN.msi
```

[MCP 工具与示例](https://github.com/KAIR38324/AXIS/blob/v0.2.0/docs/evidence/mcp-coverage.md) · [完整提交记录](https://github.com/KAIR38324/AXIS/compare/v0.1.0...v0.2.0)

## AXIS v0.1.0 · UI15

[首次发布说明与安装包](https://github.com/KAIR38324/AXIS/releases/tag/v0.1.0)
