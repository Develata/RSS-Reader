# 文章页会话维护入口

`EntriesPageSession` 是当前页面的命令接口。页面组件通过 `use_entries_page_session` 装配会话，
每个页面实例只创建一次状态、查询协调器和保存队列。业务调用仍走 `UiCommand → runtime → Backend`。

## 按职责定位

| 要修改的行为 | 入口 | 不应混入的职责 |
| --- | --- | --- |
| 会话装配、状态发布、写入后使旧读取失效 | `../session.rs` | 文案、具体保存循环 |
| 初始化、重新读取、列表请求与返回页码 | `rssr-presentation::article_list::ListRequests`、`commands::list_completion`、`queries.rs`（回归在 `../request_lifecycle.rs`） | 保存队列、文章写入回执 |
| 偏好队列与事务回填 | `rssr-presentation::browsing_preferences` | 页面信号、App 任务和锁 |
| 执行偏好写入、与来源编辑排序、记住打开的订阅 | `workspace.rs` | 查询代次、文章勾选范围 |
| 单篇与批量写入的准入、完成顺序 | `rssr-presentation::article_writes` | 网络请求、提示文案 |
| 写入回执的页面与全局归属 | `rssr-presentation::write_receipts` | 页面句柄、全局重读的执行 |
| 执行单篇已读／收藏与批量已读／归档 | `articles.rs` | 偏好字段拆装、全局通用任务框架 |
| 文章写入的提示文案与错误类别投影 | `rssr_presentation::commands::EntriesPageIntent` 与 `article_writes` | Dioxus signal、任务生命周期、Shell 状态 |
| 保持上述行为的延迟／卸载回归 | `tests.rs` | 以新预期替换已有行为契约 |

## 数据与生命周期

- 筛选与分组操作在会话入口同步派发，仅将操作明确修改的字段放入 App 写入队列。初始化、重读和保存回执只更新页面状态。
- 连续选择按字段合并，同一字段最后一次赋值生效。保存期间，队列在页面销毁后仍由 App 持有。成功回执提供事务实际保存的工作区，已经受理的后续选择继续按顺序写入。
- 初始化／重新读取先等待 App 的工作区写入边界，再发出读取；读取期间不持有锁，仍允许新代次替换旧读取。
- 文章写入后的补充读取必须走 `reread()`，由恢复规则保留读取失败期间用户选择的筛选；
  替换在途读取时也要读取完整设置与偏好，不能用只读订阅的初始化请求顶替。
- 偏好保存连续处理已受理的字段赋值，在这一轮保存结束前持有同一写入边界；来源 URL 编辑不能插队。
- 单篇、批量、偏好和记住打开订阅的写入属于 App。回执只投递给发起操作的页面，且先回到该页面作用域，保证补充查询仍随页面销毁。
  原页面已卸载时沿用全局提示及重新读取；关闭 App 结束客户端等待。结果未知不自动重试。
- `entries_page/mod.rs` 继续声明查询的响应式依赖；会话内部不新增 effect、定时轮询或另一套文章状态。

## 验证

- `cargo test -p rssr-app --locked`：保留原有 session 测试路径与断言，含旧请求、连续选择、未知结果、离页和关闭 App。
- 构建当前 Web 包后运行 `scripts/browser/rssr_workspace_acceptance.cjs`：真实服务器上的来源编辑、偏好保存、批量操作和切页。
- `cargo clippy --workspace --all-targets --locked -- -D warnings`；Web release 构建覆盖 wasm 目标与优化器。

目录渲染、平台测量和页面展示继续使用各自现有模块；不要为了会话内部整理而改变它们的交互契约。
