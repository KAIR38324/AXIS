# Windows 首版验证 · Q1

2026-12-21 在本机 Windows 上执行。先运行 `pnpm desktop build`，再设置 AXIS_INSTALLER 为本次中文 MSI 的绝对路径，运行 `pwsh -NoProfile -File qa/offline.ps1 -Installer $env:AXIS_INSTALLER` 与 `pwsh -NoProfile -File qa/check.ps1 offline`。报告保存在 output/acceptance/offline.json。

| 检查 | 实测 |
| --- | --- |
| 产物 | x64 中文 MSI 共 4,943,872 字节。只读解包，经核对打包类型标识及哈希后启动包内程序 |
| 首次打开 | 新建独立的中文目录，未使用项目账号。Windows UI Automation 创建项目、检查更新、退出并重新打开。默认登录启动关闭 |
| 页面切换 | 使用真实侧栏依次进入任务表格、里程碑、甘特图和我的一天。检查标题和计时控件。切换连续性另见 Q2 |
| 托盘 | 在界面中开始计时，关闭本进程的 AXIS 窗口，通过打包程序的 stdio MCP 读回合成任务与 running 状态，窗口仍隐藏 |
| 重复启动及退出 | 第二次启动唤回原窗口，剩一个主进程。界面停止计时，设置中完全退出，包含 WebView2 在内的已采样进程树归零 |
| 断言 | Pester 先用零写入者负样本确认失败，再读实测结果，6 项通过，0 项跳过 |

运行依赖为系统 WebView2。安装包不在线拉取运行时，缺失运行时会在打开项目之前给出中文提示。本地构建尚未配置更新源，检查更新会显示不可用，未安装更新。

## 未验证

本轮使用当前 Windows 用户下的独立数据、配置与 WebView2 目录。WebView2 外部 HTTP 代理指向未提供服务的回环端口。未切换 Windows 用户、未更改物理网络、未执行 MSI 对系统的注册或卸载动作。全新用户物理断网安装、无运行时环境、真实更新下载与取消均未验证。不得据此批准发布。
