<a name="film"></a>
<h1 align="center">
  <a href="https://kair38324.github.io/AXIS/">
    <picture>
      <source media="(max-width: 600px)" srcset="docs/readme/cover-small.png">
      <img src="docs/readme/cover.png" width="100%" alt="AXIS · 多项目甘特图与每日计划。点击播放 40 秒宣传片《统筹全局，排好今天。》">
    </picture>
  </a>
</h1>

<p align="center">
  <a href="https://github.com/KAIR38324/AXIS/releases/latest"><img src="docs/readme/download.png" width="126" alt="下载 Windows x64 应用"></a>
  <a href="#quick-start"><img src="docs/readme/start.png" width="126" alt="快速开始"></a>
  <a href="#mcp-setup"><img src="docs/readme/connect.png" width="126" alt="连接 AI 助手"></a>
  <a href="#development"><img src="docs/readme/code.png" width="126" alt="参与开发"></a>
</p>

**三个项目同时推进，今天先做哪件事？**

AXIS 把多个项目排在同一张甘特图上。拖动任务改期，原计划仍然可见，「我的一天」也会跟着更新。项目、附件和备份保存在本机。

[观看 40 秒宣传片](https://kair38324.github.io/AXIS/)　·　[Windows 安装版](https://github.com/KAIR38324/AXIS/releases/latest)　·　[开发路线图](ROADMAP.md)　·　[MIT 许可](LICENSE)

## 多项目排期

[![AXIS 项目总览。样机交付、工作室改造和作品集上线共享一条时间轴，展开的阶段展示任务进度与依赖。](docs/readme/overview.png)](docs/readme/overview.png)

**12 月 24 日作品集上线，25 日交付样机，26 日验收工位。** 三个项目单独看都排得开，放到一起，才能看出哪几天最忙。展开「空间与照明」，就能看到灯具安装要等照明布局确认。

- **调整排期**　拖动彩色任务条改期。首次排期会留下原始基线，之后仍能看出提前或推迟了几天。
- **跟踪依赖**　从任务条尾部拖到下一项的头部建立依赖。按住 <kbd>Ctrl</kbd> 再连一次即可解除。
- **聚焦交付**　打开「仅看未完成」保留项目与阶段层级，或按类型筛选，只看各项目的里程碑。

## 我的一天

**3 个项目，5 项待办，已估时 3 小时 15 分。** 性能测试、确认照明布局和核对项目文案都有预计工时。资料核对和外观复查还没估时，也会出现在清单里。

[![我的一天。按项目分组的每日大纲列出所属阶段、原始基线、偏差和预计工时，左侧月历可以切换日期。](docs/readme/day.png)](docs/readme/day.png)

用「显示属性」挑选想看的字段，在「随手记录」里写 Markdown 大纲。点开「当天工时」就能按小时填写预计投入和实际投入。还没估时的任务可以先留空。

<a name="quick-start"></a>

## 快速开始

1. 在 [Releases](https://github.com/KAIR38324/AXIS/releases/latest) 下载 `AXIS_0.2.1_x64-setup.exe`，双击按中文向导安装。若缺少 WebView2，安装器会联网补装。离线电脑可先安装[微软 WebView2 独立运行时](https://developer.microsoft.com/microsoft-edge/webview2/)。
2. 打开 AXIS，选择 **从参考样式开始** 体验上图的三个示范项目，或选择 **新建项目** 从空白开始。
3. 在「总览」中展开一个阶段，给任务排上今天的日期，再打开「我的一天」查看。

> 截图来自 `main` 分支，使用示范数据。查看 [更新日志](CHANGELOG.md) 了解各版本的功能与升级说明。

<details>
<summary><strong>安装包校验与升级</strong></summary>

v0.2.1 安装包未做 Windows 代码签名。下载后，在安装包所在目录打开 PowerShell，计算 SHA-256 并与同一版本的 `SHA256SUMS.txt` 核对。

```powershell
Get-FileHash -Algorithm SHA256 -LiteralPath .\AXIS_0.2.1_x64-setup.exe
```

升级前建议先导出备份，再选择「本地设置 → 完全退出」并运行安装包。点击窗口右上角的关闭按钮会让 AXIS 留在托盘。

</details>

<details>
<summary><strong>为什么有些任务条拖不动？</strong></summary>

已完成任务的排期会锁定。新增工作可以在原项目下另建任务。原任务需要返工时，在详情里重新打开，或调低手动设置的完成度。

</details>

<a name="mcp-setup"></a>

## 连接 AI 助手

保持 AXIS 运行，在「本地设置 → 助手连接」中选择允许访问的项目和操作，再把生成的配置保存到助手的本机设置中。接下来可以试试这条指令。

> 帮我列出本周三个项目的里程碑，按日期排序。再找出今天还没估时的任务，先不要修改排期。

客户端通过 `axis-desktop.exe --mcp` 使用 stdio 通信。调用 `tools/list` 查看已授权工具，或阅读 [MCP 工具与示例](docs/evidence/mcp-coverage.md)。

项目、附件、备份和授权凭据由本机管理。**请勿将含令牌的配置提交到 Git。**

<a name="development"></a>

## 参与开发

[开发路线图](ROADMAP.md)　·　[问题与建议](https://github.com/KAIR38324/AXIS/issues)　·　[版本里程碑](https://github.com/KAIR38324/AXIS/milestones)　·　[UI15 验收记录](docs/evidence/ui15-interactions.md)

在 Windows x64 上准备好 Rust 稳定版（MSVC）、Visual Studio C++ 生成工具、WebView2、Node.js 22.12+ 和 pnpm 10.5.2。克隆仓库后，在根目录打开 PowerShell 运行以下命令。

```powershell
pnpm install --frozen-lockfile
pnpm desktop dev
```

开发模式会先构建前端，再启动桌面程序。打包中文安装版可运行 `pnpm desktop build --bundles nsis`。

<details>
<summary><strong>运行测试</strong></summary>

界面测试使用本机 Google Chrome 和独立的临时目录。首次运行前请先安装前端依赖并完成 Rust 构建，让测试能够离线启动本地驱动。

```powershell
cargo test --workspace --locked
pnpm build
node --test qa/installer.test.mjs
$env:AXIS_TEST_OUTPUT = Join-Path $env:TEMP ("axis-test-" + [guid]::NewGuid())
New-Item -ItemType Directory -Path $env:AXIS_TEST_OUTPUT | Out-Null
pnpm exec playwright test
```

</details>

<details>
<summary><strong>源码目录</strong></summary>

| 目录 | 内容 |
| --- | --- |
| [core](core) | Rust 排期、进度汇总、日程与本地存储 |
| [desktop](desktop) | Tauri 桌面宿主、托盘、备份与打包 |
| [ui](ui) | React 和 TypeScript 界面 |
| [mcp](mcp) | MCP 工具、权限和本机通信 |
| [e2e](e2e) | Playwright 交互测试 |

</details>

## 许可证

AXIS 源代码采用 [MIT 许可证](LICENSE)，允许商用、修改和闭源分发。分发软件副本或实质性部分时，请保留版权与许可声明。

[第三方组件](THIRD_PARTY_NOTICES.txt) 按各自的许可证使用。宣传片和配乐另行保留权利。代码许可不授予 AXIS 名称和标志的商标权。
