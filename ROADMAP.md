# AXIS 开发路线图

[查看待办](https://github.com/KAIR38324/AXIS/issues) · [已完成的工作](https://github.com/KAIR38324/AXIS/issues?q=is%3Aissue%20is%3Aclosed) · [版本里程碑](https://github.com/KAIR38324/AXIS/milestones) · [下载 v0.1.0 · UI15](https://github.com/KAIR38324/AXIS/releases/tag/v0.1.0)

截至 2026-12-22，Windows 私有体验版已交付。首轮整理共归档 15 项，另有 13 项开放，其中 3 项是候选需求，2 项按决定暂缓。v0.1.1 已开始开发，未设发布日期。实时状态以各 Issue 为准。

| 版本 | 目标 | 首次同步的进度 |
| --- | --- | --- |
| [v0.1.0](https://github.com/KAIR38324/AXIS/milestone/1?closed=1) | 多项目甘特图、我的一天、本地 MCP 和 Windows 安装包 | 15 项已交付 |
| [v0.1.1](https://github.com/KAIR38324/AXIS/milestone/2) | 日常体验与升级维护 | 2 项待验证，2 项维护 |
| [v0.2.0](https://github.com/KAIR38324/AXIS/milestone/3) | 个人跨项目排期 | 3 个方向待评估 |
| [v1.0.0](https://github.com/KAIR38324/AXIS/milestone/4) | 正式分发准备 | 2 项待验证，2 项维护，2 项暂缓 |

## 后续安排

### v0.1.1 · 日常使用与升级

| 工作 | 状态 | 要核对的结果 |
| --- | --- | --- |
| [#16 在 Windows 桌面复验 UI15 的新增交互](https://github.com/KAIR38324/AXIS/issues/16) | 待验证 | [信息区拖宽与上下排序](docs/evidence/ui16-reorder.md) 已通过浏览器测试，仍需用 WebView2 复验拖动、每日阶段和抽屉退出。 |
| [#17 避免覆盖升级后积累旧程序副本](https://github.com/KAIR38324/AXIS/issues/17) | 维护 | 确认回滚需要与回收时机，避免旧副本持续占用系统盘。 |
| [#18 核对升级后的 MCP 重连与工具刷新](https://github.com/KAIR38324/AXIS/issues/18) | 待验证 | [自动重连](docs/evidence/mcp-coverage.md) 已通过隔离桌面测试，仍需验证助手跨版本升级后的工具刷新。 |
| [#19 整理尚未纳入版本库的验收脚本](https://github.com/KAIR38324/AXIS/issues/19) | 维护 | 逐项核对本地验收示例与六个脚本，区分待保留内容和临时文件。 |

### v0.2.0 · 个人跨项目排期

以下问题先评估现有操作是否够用，再决定是否调整产品。

| 方向 | 状态 | 判断依据 |
| --- | --- | --- |
| [#20 评估多项目改期后每天的投入是否容易核对](https://github.com/KAIR38324/AXIS/issues/20) | 待评估 | 例如三天共投入四小时，移动排期后仍能看清每天的安排，保留手工分配。 |
| [#21 评估已完成项目追加需求和返工的操作路径](https://github.com/KAIR38324/AXIS/issues/21) | 待评估 | 能区分重开原任务和另加变更，保留既有完成记录。 |
| [#22 评估本地助手协助跨项目排期的完整流程](https://github.com/KAIR38324/AXIS/issues/22) | 待评估 | 在授权范围内读计划、确认变更、核对结果和撤销。 |

### v1.0.0 · 正式分发准备

| 工作 | 状态 | 验收范围 |
| --- | --- | --- |
| [#23 Q1 · 验证全新 Windows 用户离线安装与卸载](https://github.com/KAIR38324/AXIS/issues/23) | 待验证 | 物理断网、缺少 WebView2、安装和卸载。 |
| [#24 Q3 · 验证跨账号与第二台电脑的备份恢复](https://github.com/KAIR38324/AXIS/issues/24) | 待验证 | 跨账号和跨电脑恢复，核对附件、授权和改期结果。 |
| [#25 Q4 · 完整性能长测与资源预算](https://github.com/KAIR38324/AXIS/issues/25) | 暂缓 | 使用合成工作区测量启动、资源、输入延迟和呈现帧时间。 |
| [#26 Q5 · 汇总许可、验收证据与最终发布审查](https://github.com/KAIR38324/AXIS/issues/26) | 暂缓 | 对照产品与界面验收项，复核许可、恢复路径与遗留风险。 |
| [#27 核对 Windows 分发包的代码签名与发布者身份](https://github.com/KAIR38324/AXIS/issues/27) | 维护 | 明确发布者，验证签名、校验和与分发检查。 |
| [#28 确认更新源、更新取消与失败回退行为](https://github.com/KAIR38324/AXIS/issues/28) | 维护 | 验证下载、取消、失败回退和数据保留。 |

## v0.1.0 · 已交付内容

[原始开发计划](docs/superpowers/plans/2026-12-19-axis-windows.md) 按实现步骤编排。这里按交付成果归档，点击各项可查对应提交或验收记录。不同条目的工作量不等，不能用关闭比例推算产品完成度。

M0 选定的 Rust、Tauri、React 和 WebView2 已用于桌面版本。下表仅记录有依据的交付范围。第 08 卷的 Q1 和 Q3 仍有待补测场景，Q4 和 Q5 继续暂缓。

| 交付内容 | 来源 | 范围 |
| --- | --- | --- |
| [#1 项目树、历史与批量变更](https://github.com/KAIR38324/AXIS/issues/1) | 01 · C1–C6 | 项目集、嵌套任务、撤销重做、归档和回收站。 |
| [#2 大小周、每日工时分配与排期规则](https://github.com/KAIR38324/AXIS/issues/2) | 02 · S1–S7 | 双周日历、按天锁定、可选时间段和实耗。 |
| [#3 自定义字段、保存视图、模板与附件](https://github.com/KAIR38324/AXIS/issues/3) | 03 · F1–F5 | 字段继承与颜色、视图、模板、正文和附件。 |
| [#4 Windows 桌面宿主、本地设置与备份](https://github.com/KAIR38324/AXIS/issues/4) | 04 · D1–D5 | 托盘、完全退出、存储位置、自动备份和整库恢复。 |
| [#5 多项目甘特图与交互式排期](https://github.com/KAIR38324/AXIS/issues/5) | 05 · U1–U6 | 同一时间轴、折叠、缩放、拖动、键盘和跨项目迁移。 |
| [#6 个人日程、任务详情与工作区视图](https://github.com/KAIR38324/AXIS/issues/6) | 06 · W1–W5 | 清单、日程、任务详情、日志、搜索和历史。 |
| [#7 本机 MCP 服务、分项目授权与工具目录](https://github.com/KAIR38324/AXIS/issues/7) | 07 · M1–M5 | 本地 stdio、授权与撤销、批量编辑和操作确认。 |
| [#8 Windows 安装包、界面回归与双工作区恢复记录](https://github.com/KAIR38324/AXIS/issues/8) | 08 · Q1–Q3 已测部分 | 安装包载荷、键盘与多尺寸回归、同一用户双工作区恢复。 |
| [#9 独立开始页、并行示例与项目总览](https://github.com/KAIR38324/AXIS/issues/9) | 产品迭代 · 导航 | 空库默认空白，可导入三个并行项目，支持总览与单项目切换。 |
| [#10 依赖连线、冲突着色与双向解除](https://github.com/KAIR38324/AXIS/issues/10) | 产品迭代 · 依赖 | 虚线依赖、日期冲突变红、前后置展示与 Ctrl 解除。 |
| [#11 每日大纲、月历和助手读写](https://github.com/KAIR38324/AXIS/issues/11) | 产品迭代 · 我的一天 | 嵌套 Markdown、月历勾选、未估时任务和 MCP 操作。 |
| [#12 页面切换与日常甘特图滚动优化](https://github.com/KAIR38324/AXIS/issues/12) | 体验专项 · UI4 至 UI5 | 切换动效、弹窗焦点与示范项目滚动专项。 |
| [#13 自动原始基线、手动快照与可选每日属性](https://github.com/KAIR38324/AXIS/issues/13) | UI14 · 计划对比 | 首次排期保留原始日期，支持手动快照和每日属性选择。 |
| [#14 整列拖宽、阶段标签与遮罩退出](https://github.com/KAIR38324/AXIS/issues/14) | UI15 · 交互修订 | 整列拖动与复位、所属阶段、点击遮罩滑出。 |
| [#15 发布首个私有 Windows x64 安装包](https://github.com/KAIR38324/AXIS/issues/15) | v0.1.0 · 发布 | 私有中文 MSI 与 SHA-256 校验文件，当前版本未签名。 |

## 进度更新方式

新增工作先关联里程碑，写清范围与完成条件。验证后把复现步骤、结果或提交链接记入 Issue，再关闭对应项。版本交付时更新本页摘要，尚未验证的场景单独保留。
