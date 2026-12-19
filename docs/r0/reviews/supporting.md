# 备选组件、表格和 MCP 核查

2026-12-19 · [返回 R0 报告](../README.md) · 源码链接固定到审阅提交。下列版本用于复查，项目尚未安装任何包。上游工作流结果仅说明该次作业状态。

## 甘特图的两条备选路径

### Frappe Gantt

[frappe/gantt](https://github.com/frappe/gantt) · `218b07b4ed78ad0af96b8d1c702d87857124a8d1` · [MIT](https://github.com/frappe/gantt/blob/218b07b4ed78ad0af96b8d1c702d87857124a8d1/license.txt) · [包清单](https://github.com/frappe/gantt/blob/218b07b4ed78ad0af96b8d1c702d87857124a8d1/package.json)的版本是开发占位值，复测请用 SHA。[官方文档](https://docs.frappe.io/gantt/introduction)和[发布作业](https://github.com/frappe/gantt/actions/runs/50017272784)可复查基础能力和上游活动。

- [任务预处理](https://github.com/frappe/gantt/blob/218b07b4ed78ad0af96b8d1c702d87857124a8d1/src/index.js#L145-L238)会过滤缺开始日或结束日的项。传入组件前先从完整任务集中分出待排期行，切换视图和统计时仍按项目任务全集计算。
- 对零点结束日，预处理把右端向后推一天。[拖动回传](https://github.com/frappe/gantt/blob/218b07b4ed78ad0af96b8d1c702d87857124a8d1/src/bar.js#L492-L515)又可能将结束时刻减一秒。此处不能直接复用其他组件的右端转换。测试一日任务和跨夏令时拖动，要求往返仍是同一个项目自然日。
- [绘制循环](https://github.com/frappe/gantt/blob/218b07b4ed78ad0af96b8d1c702d87857124a8d1/src/index.js#L937-L943)为传入的每个任务创建 Bar 并挂到 SVG。本次未发现现成的冻结快照或成对里程碑。基础拖动适配成本中等，补基线、双菱形和虚拟窗口成本高。仅当前两款无法满足要求时再试。发布作业成功不能证明万行流畅。

### DHTMLX Gantt 与其他候选

[DHTMLX/gantt](https://github.com/DHTMLX/gantt) · [10.1.2](https://github.com/DHTMLX/gantt/blob/3bbbd27fa14b614fe026d2b23120da40a3f61021/package.json#L1-L32) · `3bbbd27fa14b614fe026d2b23120da40a3f61021` · [MIT](https://github.com/DHTMLX/gantt/blob/3bbbd27fa14b614fe026d2b23120da40a3f61021/LICENSE.md) · [构建记录](https://github.com/DHTMLX/gantt/actions/runs/50309767150)。

[版本比较](https://docs.dhtmlx.com/gantt/guides/editions-comparison/)说明 v10 社区版的许可已变化。[基线文档](https://docs.dhtmlx.com/gantt/guides/inbuilt-baselines/)限定原生基线为 PRO。源码中[基线渲染文件](https://github.com/DHTMLX/gantt/blob/3bbbd27fa14b614fe026d2b23120da40a3f61021/src/core/ui/render/task_baselines_render.js#L1-L2)指向空图层，[图层入口](https://github.com/DHTMLX/gantt/blob/3bbbd27fa14b614fe026d2b23120da40a3f61021/src/core/data_task_layers.js#L1-L4)删除了额外任务和连线图层接口。即使类型声明或目录里存在同名文件，也无法据此采用。另建独立渲染层的维护成本高，本轮排除对这两个接口的依赖。

补查 [SVAR React Gantt 的基线文档](https://docs.svar.dev/react/gantt/guides/scheduling/baselines/)，原生能力也要求 PRO。按免费要求在文档初筛环节排除该项，未将其纳入源码候选，未下载商业包。

## 表格与虚拟滚动

### TanStack Table

[TanStack/table](https://github.com/TanStack/table) · [9.3.1](https://github.com/TanStack/table/blob/58b1e09dfb5c28f8a0b207fa39942fb37459b683/packages/react-table/package.json) · `58b1e09dfb5c28f8a0b207fa39942fb37459b683` · [MIT](https://github.com/TanStack/table/blob/58b1e09dfb5c28f8a0b207fa39942fb37459b683/LICENSE) · [发布工作流](https://github.com/TanStack/table/actions/runs/50327093153)。

[行模型](https://github.com/TanStack/table/blob/58b1e09dfb5c28f8a0b207fa39942fb37459b683/packages/table-core/src/core/row-models/createCoreRowModel.ts#L48-L84)逐行建立 ID 索引与子行。[固定列](https://github.com/TanStack/table/blob/58b1e09dfb5c28f8a0b207fa39942fb37459b683/packages/table-core/src/features/column-pinning/columnPinningFeature.ts#L50-L126)管理列位置状态。[虚拟表示例](https://github.com/TanStack/table/blob/58b1e09dfb5c28f8a0b207fa39942fb37459b683/examples/react/virtualized-rows/src/main.tsx#L208-L245)把可见范围交给单独的 Virtual。冻结列的实际定位、可编辑字段、焦点及保存视图仍需宿主实现。

**版本风险。** [Blue Mill 的 peer 依赖](https://github.com/Diederik-Henhouse-Studio/bms-gantt/blob/61cee4bbc5285620d82b0813f9f1308a47a48042/package.json#L97-L107)要求 Table 8，[Kibo 表格](https://github.com/shadcnblocks/kibo/blob/3d63cdb15b79d972e3dc38a10997987672f9b263/packages/table/package.json#L7-L12)使用 8.21.3 兼容范围。建议在同一测试页以 [v8.21.3](https://github.com/TanStack/table/blob/f4dc742b7b8bf01bb7dd10ee7d2f238400befcc0/packages/react-table/package.json) 为共同起点，提交 `f4dc742b7b8bf01bb7dd10ee7d2f238400befcc0`，[MIT](https://github.com/TanStack/table/blob/f4dc742b7b8bf01bb7dd10ee7d2f238400befcc0/LICENSE)。已复核此版[行 ID 和子行](https://github.com/TanStack/table/blob/f4dc742b7b8bf01bb7dd10ee7d2f238400befcc0/packages/table-core/src/utils/getCoreRowModel.ts#L39-L65)与[虚拟化样例](https://github.com/TanStack/table/blob/f4dc742b7b8bf01bb7dd10ee7d2f238400befcc0/examples/react/virtualized-rows/src/main.tsx#L169-L199)。先测 8.x 可减少移植，切 9.x 前需另测 API 和类型兼容。Blue Mill 使用 date-fns 3，[Kibo Gantt](https://github.com/shadcnblocks/kibo/blob/3d63cdb15b79d972e3dc38a10997987672f9b263/packages/gantt/package.json#L8-L16)使用 4。各自适配器保留相容版本，统一输入项目本地日期。

### TanStack Virtual

[TanStack/virtual](https://github.com/TanStack/virtual) · `8fdfad5ea9277a2fde2627e2b165068e69a27f6f` · [MIT](https://github.com/TanStack/virtual/blob/8fdfad5ea9277a2fde2627e2b165068e69a27f6f/LICENSE) · [React 3.15.4](https://github.com/TanStack/virtual/blob/8fdfad5ea9277a2fde2627e2b165068e69a27f6f/packages/react-virtual/package.json)、[core 3.22.2](https://github.com/TanStack/virtual/blob/8fdfad5ea9277a2fde2627e2b165068e69a27f6f/packages/virtual-core/package.json) · [发布工作流](https://github.com/TanStack/virtual/actions/runs/50344225286)。

[可见区间计算](https://github.com/TanStack/virtual/blob/8fdfad5ea9277a2fde2627e2b165068e69a27f6f/packages/virtual-core/src/index.ts#L2429-L2499)由容器尺寸、滚动位置和测量信息驱动。[官方示例](https://github.com/TanStack/virtual/blob/8fdfad5ea9277a2fde2627e2b165068e69a27f6f/examples/react/table/src/main.tsx#L82-L89)让宿主决定滚动元素和缓冲行数。[官方说明](https://tanstack.com/virtual/latest/docs/introduction)明确由宿主组织界面。

建议用同一排序和筛选结果、同一虚拟窗口驱动任务列与时间轴。通过 task_id 提供稳定键，分组行另设稳定键。固定行高接入成本中等，若需移除甘特组件内置行树和滚动逻辑则升至高。需对拖动时滚出可见区、换密度、展开子行、键盘焦点做回归。虚拟化减少渲染节点，整表筛选和位置重算仍可能耗时。

## Rust MCP SDK 与事务参考

[modelcontextprotocol/rust-sdk](https://github.com/modelcontextprotocol/rust-sdk) · [rmcp 3.16.0](https://github.com/modelcontextprotocol/rust-sdk/blob/f774ca2dc7751f14f4add88c7c1d02b87f15c491/Cargo.toml#L8-L16) · `f774ca2dc7751f14f4add88c7c1d02b87f15c491` · 工作区要求 Rust 1.88，清单标注 Apache-2.0。[许可证首页](https://github.com/modelcontextprotocol/rust-sdk/blob/f774ca2dc7751f14f4add88c7c1d02b87f15c491/LICENSE#L1-L5)说明处于 MIT 到 Apache-2.0 的过渡期，部分贡献沿用原许可。分发前按所选版本保留完整许可说明并核查依赖。上游[一致性检查](https://github.com/modelcontextprotocol/rust-sdk/actions/runs/50144719532)及[CI](https://github.com/modelcontextprotocol/rust-sdk/actions/runs/50144719582)成功。

- [Axum 示例](https://github.com/modelcontextprotocol/rust-sdk/blob/f774ca2dc7751f14f4add88c7c1d02b87f15c491/examples/servers/src/counter_streamhttp.rs#L24-L36)把 StreamableHttpService 挂到单一 /mcp 路径。[传输特性](https://github.com/modelcontextprotocol/rust-sdk/blob/f774ca2dc7751f14f4add88c7c1d02b87f15c491/crates/rmcp/Cargo.toml#L206-L223)可单独选择。服务器接入成本中等。
- [配置](https://github.com/modelcontextprotocol/rust-sdk/blob/f774ca2dc7751f14f4add88c7c1d02b87f15c491/crates/rmcp/src/transport/streamable_http_server/tower.rs#L220-L275)区分旧协议会话和新协议逐请求处理。[默认主机范围](https://github.com/modelcontextprotocol/rust-sdk/blob/f774ca2dc7751f14f4add88c7c1d02b87f15c491/crates/rmcp/src/transport/streamable_http_server/tower.rs#L339-L357)限回环。经私有反向代理时需核对准许的主机名和来源。[协商测试](https://github.com/modelcontextprotocol/rust-sdk/blob/f774ca2dc7751f14f4add88c7c1d02b87f15c491/crates/rmcp/tests/test_protocol_version_negotiation.rs#L155-L213)覆盖不同版本。M0 必须记录实际 LifeOS 协议、发现结果、重连和令牌作用域，不能以同 SDK 自测替代。
- 项目授权、提案绑定、幂等和历史由 AXIS 管理，成本高。若 LifeOS 当前只支持其他传输，记录原始拒绝原因后再评估适配，保留未通过状态。

Projex 源码缺失时可查 [SQLite 事务](https://sqlite.org/lang_transaction.html)、[撤销示例](https://www.sqlite.org/undoredo.html)、[WAL](https://sqlite.org/wal.html)和[在线备份](https://sqlite.org/backup.html)的机制。触发器记录逆操作只能说明一种撤销思路。AXIS 还需按操作主体、来源和版本保留追加式事件，验收恢复时对比原 ID、历史与基线。
