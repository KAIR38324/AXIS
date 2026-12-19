# AXIS R0 · 操作层证据附录

2026-12-19 ｜ PRD v1.2 第 8、9、17 页 ｜ 仅静态审阅，未安装依赖、编译或启动上游应用。两项均未取得 AXIS 运行验收结论。

**路线建议**　借鉴 Taskboard 的工具分派和共用写入入口，在 AXIS 的 Rust 领域层自行定义权限、事务和历史规则。暂不纳入 Projex 代码。两者都不能据此承诺 LifeOS 兼容、可撤销写入或双基线保护。

## 核查矩阵

| 关注点 | [Taskboard](https://github.com/tcarac/taskboard) | [Projex](https://github.com/nickdu2009/projex) |
| --- | --- | --- |
| 工具与传输 | 本机 stdio，21 个工具，Web 与 MCP 共用 Store | MCP 和工具清单未知 |
| 项目授权 | 所查调用链未见主体、项目 scope 或二次确认 | 未知，成员角色描述不能证明授权 |
| SQLite 事务 | 迁移和清库使用事务，工单多表更新与批量子任务未统一提交 | 旧 README 提及同步事务，业务写入未知 |
| 历史及撤销 | 可直接更新或删除，未找到追加事件表与补偿命令 | 旧 README 宣称追加状态历史，撤销、字段历史和基线语义未知 |
| 证据及成本 | 只取设计思路，梳理工具映射成本低，移植实现成本高 | 缺源码，无法可靠估算移植成本，暂缓 |

成本按需改写的边界定性判断。低指仅整理名称、参数和路由映射。高指需跨语言重建协议适配、权限检查、持久化和回归测试，不含 UI 与同步。传递依赖许可待核，暂不建议引入代码。

## Taskboard · 已固定源码

审阅 [c3db6eba367edce32c9942362f707dd7f91ea689](https://github.com/tcarac/taskboard/commit/c3db6eba367edce32c9942362f707dd7f91ea689)，提交日期 2026-02-16。[MIT](https://github.com/tcarac/taskboard/blob/c3db6eba367edce32c9942362f707dd7f91ea689/LICENSE#L1-L12) 要求保留版权及许可声明。[初始化响应](https://github.com/tcarac/taskboard/blob/c3db6eba367edce32c9942362f707dd7f91ea689/internal/mcp/mcp.go#L97-L113) 自报服务版本 0.6.0、协议 2024-11-05。该字符串仅代表握手响应，未核实对应发布标签。

1. **入口与路由**　[CLI](https://github.com/tcarac/taskboard/blob/c3db6eba367edce32c9942362f707dd7f91ea689/internal/cli/root.go#L88-L99) 打开数据库、创建 Store 并启动 MCP。[标准输入输出循环](https://github.com/tcarac/taskboard/blob/c3db6eba367edce32c9942362f707dd7f91ea689/internal/mcp/mcp.go#L65-L96) 解析请求，[方法分派](https://github.com/tcarac/taskboard/blob/c3db6eba367edce32c9942362f707dd7f91ea689/internal/mcp/mcp.go#L97-L150) 将 `tools/list` 与 `tools/call` 分开。[README 标题](https://github.com/tcarac/taskboard/blob/c3db6eba367edce32c9942362f707dd7f91ea689/README.md#L107-L136) 写 22，表格逐项、[工具定义](https://github.com/tcarac/taskboard/blob/c3db6eba367edce32c9942362f707dd7f91ea689/internal/mcp/mcp.go#L346-L605) 的 Name 和 [callTool](https://github.com/tcarac/taskboard/blob/c3db6eba367edce32c9942362f707dd7f91ea689/internal/mcp/mcp.go#L170-L345) 的 case 各计 21 项。项目 5、团队 5、工单 6、看板 1、子任务 4。
2. **写入与授权**　[update_ticket](https://github.com/tcarac/taskboard/blob/c3db6eba367edce32c9942362f707dd7f91ea689/internal/mcp/mcp.go#L265-L286) 和 [HTTP 更新](https://github.com/tcarac/taskboard/blob/c3db6eba367edce32c9942362f707dd7f91ea689/internal/server/server.go#L310-L325) 都进入 Store.UpdateTicket。前者未检查参数反序列化错误，仅传 ID 与请求体。删除同样按 ID 直接调用。所查路径没有传入调用者、检查项目授权或预览确认。共用 Store 可借鉴，但不能直接暴露为私有 HTTP MCP。
3. **事务边界**　[SQLite 打开参数](https://github.com/tcarac/taskboard/blob/c3db6eba367edce32c9942362f707dd7f91ea689/internal/db/db.go#L30-L41) 启用 WAL 和外键。[迁移](https://github.com/tcarac/taskboard/blob/c3db6eba367edce32c9942362f707dd7f91ea689/internal/db/db.go#L96-L113) 与 [ClearData](https://github.com/tcarac/taskboard/blob/c3db6eba367edce32c9942362f707dd7f91ea689/internal/db/store.go#L21-L45) 有显式事务。[工单更新](https://github.com/tcarac/taskboard/blob/c3db6eba367edce32c9942362f707dd7f91ea689/internal/db/store.go#L359-L414) 先写主表，再删建标签和依赖，关联语句忽略执行错误，主表也没有 expected_revision 条件。[批量子任务](https://github.com/tcarac/taskboard/blob/c3db6eba367edce32c9942362f707dd7f91ea689/internal/mcp/mcp.go#L306-L325) 逐条调用 [AddSubtask](https://github.com/tcarac/taskboard/blob/c3db6eba367edce32c9942362f707dd7f91ea689/internal/db/store.go#L513-L526)，中途出错会返回，之前写入可能保留。此为代码推断，未做故障注入。
4. **变更与撤销**　[初始表](https://github.com/tcarac/taskboard/blob/c3db6eba367edce32c9942362f707dd7f91ea689/internal/db/migrations/001_initial.sql#L1-L55) 和 [第二次迁移](https://github.com/tcarac/taskboard/blob/c3db6eba367edce32c9942362f707dd7f91ea689/internal/db/migrations/002_add_project_description.sql#L1) 未见操作事件或基线表。[移动与删除](https://github.com/tcarac/taskboard/blob/c3db6eba367edce32c9942362f707dd7f91ea689/internal/db/store.go#L416-L438) 直接修改或删除当前行。更新时戳无法重建旧值。工具列表没有历史查询、预览提交、撤销或幂等回执接口。
5. **运行与维护**　[上游看板截图](https://github.com/tcarac/taskboard/blob/c3db6eba367edce32c9942362f707dd7f91ea689/screenshots/board.png) 为仓库所附 1440 × 900 PNG，仅支持界面展示。[CI 配置](https://github.com/tcarac/taskboard/blob/c3db6eba367edce32c9942362f707dd7f91ea689/.github/workflows/ci.yml#L26-L42) 含前端构建、Go 构建和 go test。固定提交的 push 工作流查询返回空，仓库未找到 Go 单测文件，无法确认权限、回滚或 MCP 协议测试通过。手写协议响应、工具定义与分派分开维护，加上计数已失配，存在版本和文档漂移风险。

## Projex · 公开源码不可复核

[PRD 指定仓库](https://github.com/nickdu2009/projex) 在 GitHub 插件 HEAD、公开网页、[main README](https://raw.githubusercontent.com/nickdu2009/projex/main/README.md) 和 main、master 两个分支的 codeload 请求均返回 404，浅克隆提示 Repository not found，公开 REST 仓库元数据请求返回 403。不能据此判定已删除、改名或转私有。

网页检索曾返回标注约三个月前抓取的该仓库 README 摘要，提及 MIT、Tauri + Rust、SQLite、追加状态日志、同步时事务应用，以及 src-tauri/tests 下 13 个文件、250 个用例。原页无法再次打开。**这些仅为历史索引声明**，未核实版本、SHA、许可证文本、截图、CI、源码行号及测试结果。没有证据说明状态变更与事件原子写入、可补偿撤销，或有 MCP 接口。恢复公开访问后需先固定提交，再沿 Tauri 命令、业务服务、迁移及集成测试核实，期间排除代码与同步实现复用。

## 待审定的 M0 最小验证

- 用真实 LifeOS 在私有 Streamable HTTP 上握手、列工具、读项目并发起写入。验证跨项目 ID、只读令牌、过期提案及非法参数均被拒绝，日志无凭证。
- 用同一数据分别从 Web 与 MCP 提交变更，检查预览与提交结果一致。并发使用旧 revision 应冲突，同一幂等键重放只产生一次提交。
- 在批量第二条、关联写入和追加事件阶段分别模拟失败，确认任务、关系、事件与回执全部回滚。成功后按 operation_id 撤销并核查新增补偿事件、旧事件仍在、冻结基线不变。

以上为待产品负责人审定的测试清单，R0 未执行。
