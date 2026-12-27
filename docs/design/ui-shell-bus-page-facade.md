# UI Shell / Bus / Page Facade 边界

Web 装配与存储边界核对于 2026-10-22（v0.2 C4c）。共享命令执行与回执边界更新于 2026-12-15。

## 目的

这份文档描述 `rssr-app` 当前已经落地的前端边界：

- `ui/shell`
- `ui bus`
- `page facade`
- `infra / application`

它回答的是：

- 现在 repo 里的前端真实结构是什么
- 哪些职责应该留在 `ui/shell`
- 哪些职责应该留在 `UiCommand / runtime / UiIntent`
- 哪些职责应该留在 `page facade`
- 哪些东西不应再回流到页面组件

这份文档是 [Headless Active Interface 设计目标](./headless-active-interface.md) 的当前实现版，不是愿景版。

文章列表目录的交互规则与实现边界见[文章列表目录：手动浏览与自动跟随](./entries-directory-follow.md)。页面内 Rust 状态统一管理实时活动位置、手动展开与自动跟随；手机顶部目录和桌面右侧目录分别订阅，复用 presenter 的 `Arc`。目录状态不进入文章 presenter 输入。DOM adapter 负责输入来源、测量、滚动和提交版本确认；验证与平台限制见[本次交接](../handoffs/archive/2026-10/2026-10-03-directory-follow-rust.md)。

---

## 当前分层

### 1. `rssr-domain`

负责：

- 实体
- 枚举和值对象
- query object
- repository trait

不负责：

- UI
- 平台 API
- 持久化实现

### 2. `rssr-application`

负责：

- 共享 use case
- 跨平台业务行为

当前组合入口是 `AppUseCases::compose(AppCompositionInput)`，以源码中的服务字段为准。主要包括：

- feed service
- entries list / workspace / reader services
- settings service
- refresh service
- subscription workflow
- import/export service

### 3. `rssr-infra`

负责：

- SQLite / native 实现
- browser persisted-state 实现
- parser / fetch / WebDAV / OPML / JSON codec
- 原生 / 服务器单库 `library.sqlite3`、正式 Web 的 `HttpBackend` 传输，以及 Pages 演示复用共享 SQL 的内存 SQLite；不保留 BrowserStore 持久化路径

这层实现存储、网络、解析等端口；业务结果和流程规则仍由 application 定义。

### 4. `rssr-app/src/ui`

负责：

- shell state
- shell facade
- global UI command bus
- UI intent 的宿主适配
- bus helper

当前目录：

- [共享命令](../../crates/rssr-presentation/src/commands/mod.rs)
- [runtime/mod.rs](../../crates/rssr-app/src/ui/runtime/mod.rs)
- [共享结果与投影](../../crates/rssr-presentation/src/commands/snapshot.rs)
- [helpers.rs](../../crates/rssr-app/src/ui/helpers.rs)
- [shell.rs](../../crates/rssr-app/src/ui/shell.rs)

### 5. `rssr-app/src/pages/*`

负责：

- page-local state
- reducer
- session
- facade
- semantic DOM

页面 session 还负责自己发起的异步结果归属：Entries 只接纳最新查询，Reader 按文章身份及加载代际隔离迟到结果，Settings 保存区分提交快照与后续草稿。这些均为 UI 生命周期状态，不下沉到 domain / application，也不让 CSS 决定业务命令。

`article_list::ListRequests` 控制列表的初始化、查询代次和接纳，`commands::list_completion` 安排重查与返回页码。`request_lifecycle.rs` 只用来验证这些决定对页面的影响。session 保留 Dioxus 任务作用域、命令执行及状态发布。会话内部由 `session/queries.rs`、`session/workspace.rs`、`session/articles.rs` 分别负责读取、偏好保存、文章写入；保存队列与查询代次独立，`write_feedback.rs` 只投影文案。页面通过一个装配 hook 获取会话，偏好以 `EntriesWorkspaceState` 整体传至 Backend。维护入口和生命周期约束见[会话模块说明](../../crates/rssr-app/src/pages/entries_page/session/README.md)，普通 Rust 请求规则见[原生界面前置模块](./native-ui-preparation.md)。

不再负责：

- 直接拉 `AppServices::shared()`
- 自己拼业务副作用
- 自己长期持有 runtime 层

---

## `ui/shell` 的职责

`ui/shell` 是应用壳层，不是业务层。

它负责：

- 认证壳状态
- startup route 壳
- 顶部导航壳
- 全局搜索输入壳与 `NavMode::Normal / Search / Collapsed`
- 用户手动刷新任务的 App scope 生命周期、in-flight 去重和列表失效 revision（实际刷新仍派发 `ShellCommand::ManualRefresh`）
- 与自动刷新重叠时，由现有 host `RefreshCapability` 中共用的 `RefreshFlight` 合并请求；抓取、并发度及存储仍由原 use case / host 负责
- Web auth gate 壳

典型接口见：

- [shell.rs](../../crates/rssr-app/src/ui/shell.rs)

它可以持有：

- `Signal<String>`
- `Signal<bool>`
- `Navigator`
- 与壳渲染直接相关的状态文案

它不应负责：

- 订阅刷新的抓取、解析、持久化和资格规则
- 文章读取
- 配置导入导出
- 设置持久化

也就是说，`shell` 负责“应用壳如何运转”，不负责“阅读器业务如何执行”。

---

## `UiCommand / runtime / UiIntent`

### `UiCommand`

`UiCommand` 是统一动作入口。

它表达的是：

- 需要执行什么行为
- 行为所需输入是什么

当前定义见：

- [共享命令](../../crates/rssr-presentation/src/commands/mod.rs)

命令命名应满足：

- 和页面无关
- 和按钮文本无关
- 一个命令只表达一个清晰行为

### `runtime`

应用通过 [`execute_ui_command`](../../crates/rssr-app/src/ui/runtime/mod.rs) 取一次 `Arc<dyn Backend>` 或开库错误。独立调用者直接把 `rssr_api::Result<&dyn Backend>`、`UiCommand` 和按给定时刻转换本地时间的函数交给 [`rssr_presentation::commands::execute`](../../crates/rssr-presentation/src/commands/runtime/mod.rs)，等待有序的 `Vec<UiIntent>`。后端只在本次调用期间借用。执行器不取全局服务、不管理连接、运行时、页面生存期或重试。平台继续创建进程内或 HTTP 后端，宿主保留异步任务、排序锁、取消和通知。

- `command-types` 提供命令、页面意图、错误与结果分派，只依赖现有接口及用例类型。`commands` 在此基础上提供全套执行逻辑，并通过 `reader-html` 复用现有正文清洗。仅使用目录或消息规则时两项均无需启用。
- 开库错误走原命令的失败投影，保留动作、错误码、原因及请求标识。启动设置读取先启动自动刷新，再读设置。已触达后端的启动确认排在读取结果之前，开库失败没有该确认。只读重读不会启动刷新或发出写入。
- 解析启动失败时先交付错误，再交付 `Destination::Entries`。成功时保留原订阅 ID。Dioxus 的 `AppRoute` 只在应用拿到目的地后生成。列表与阅读页都按文章时刻取得本地偏移。时间换算只影响呈现。
- 保存设置先返回存储值再返回消息。清除同步端点成功后才用同一后端读回状态，清除失败立即结束。读回失败保留失败信息，不能自动再次清除。配置导入和 OPML 继续使用提交时冻结的操作。

独立 Cargo 工作区用 path 依赖时，完整执行器也会编译原有清洗链路。要复现本仓库的依赖版本，请在调用方根清单中同步[根清单](../../Cargo.toml)的 `[patch.crates-io]`，把 `url` 和 `html5ever` 的路径分别指向本检出的 `vendor/url` 和 `vendor/html5ever`。仅复制锁文件不能继承路径补丁。验收时用 `cargo tree --locked --edges normal` 核对来源。

下面是只解析启动目标的调用。这个命令不显示日期，因此时间函数原样返回输入。展示文章时宿主应按文章时刻换算偏移。

```rust
use rssr_api::Backend;
use rssr_presentation::commands::{ShellCommand, UiCommand, UiIntent, execute};

async fn startup(opened: rssr_api::Result<&dyn Backend>) -> Vec<UiIntent> {
    execute(opened, UiCommand::Shell(ShellCommand::ResolveStartupRoute), |at| at).await
}
```

### `UiIntent`

[结果投影](../../crates/rssr-presentation/src/commands/snapshot.rs)消费回执，把通用状态和显式失败映射到调用页面，只接纳该页专属结果。静默失败仍供全局恢复判断，页面不显示它。远端同步视图、启动同步报告和启动目标由各自接收方处理。宿主先检查整批失败，再按原顺序应用页面投影。是否可以交付给原页面仍由请求代次、访问和存活状态决定。

这些是进程内 Rust 类型。命令执行复用现有 `Backend` 和用例，不新增可序列化指令、CLI 子命令、HTTP 路径或公共远程协议。

---

## `page facade` 的职责

每个主页面现在都已有 facade：

- [entries_page/facade.rs](../../crates/rssr-app/src/pages/entries_page/facade.rs)
- [reader_page/facade.rs](../../crates/rssr-app/src/pages/reader_page/facade.rs)
- [feeds_page/facade.rs](../../crates/rssr-app/src/pages/feeds_page/facade.rs)
- [settings_page/facade.rs](../../crates/rssr-app/src/pages/settings_page/facade.rs)

facade 是页面边界对象，不是简单 DTO。

它负责三类事：

### 1. snapshot accessors

例如：

- `status_message()`
- `status_tone()`
- `total_feed_count()`
- `visible_entries_len()`
- `published_at()`

### 2. action slots

例如：

- `toggle_read(...)`
- `toggle_starred(...)`
- `set_grouping_mode(...)`
- `save()`
- `push()`
- `pull()`
- `remove_feed(...)`

### 3. 默认展示策略

例如：

- `status_message()` / `status_tone()`（动态 live region 持续挂载，不按空消息卸载）
- `save_button_label()`
- `config_import_button_label()`
- `remove_feed_button_label(...)`
- `theme_card_state(...)`
- `theme_apply_button_label(...)`

也就是说，页面和 section/card/control 不应再自己散落地决定：

- 某个按钮当前显示什么文案
- 某个危险态按钮现在用什么 class
- 某段默认状态文案是什么

这些默认策略应尽量先收进 facade。

但 facade 的边界也应保持克制：

- 可以承接语义状态和默认文案
- 可以承接默认动作入口
- 不应重新长成视觉 class 计算中心
- 不应替代 CSS 做布局职责

---

## 页面组件现在应该做什么

页面组件现在应只做：

- 挂 facade/workspace
- 输出语义 DOM
- 使用稳定的 `data-*`
- 渲染 facade 暴露的值
- 调用 facade 暴露的动作

当前这套语义 DOM 应优先围绕：

- `data-page`
- `data-layout`
- `data-slot`
- `data-nav`
- `data-action`
- `data-field`
- `data-state`
- `data-variant`
- `data-density`（已弃用，0.2.x 固定为 `comfortable`，0.3.x 移除；不再投影设置状态）

也就是说，页面组件应该更像：

- semantic shell
- default page skin

而不是：

- 行为实现中心
- 展示策略散落地
- 直接依赖 service 的 controller

---

## CSS 与页面结构的关系

当前目标不是“让页面完全没有结构”，而是：

- 页面只保留语义结构
- CSS 决定视觉和布局
- facade 决定默认行为语义与默认展示策略

因此：

- DOM 可以继续存在 card / rail / toolbar / section
- 但这些结构不应绑死真实行为
- 只要 `data-page` / `data-nav` / `data-action` / `data-field` 稳定，CSS 就应能自由重排

---

## 不应该再回流的反模式

后续改动中，应避免重新出现这些模式：

### 1. 页面组件里直接 `AppServices::shared()`

这会绕过 bus，重新把页面变回行为中心。

### 2. 页面组件里新建 page-local runtime

当前已经完成从 `page-local runtime + runtime` 向“薄 session + facade + runtime”迁移。

除非有非常强的本地浏览器能力理由，否则不要再回到每页一套 runtime。

### 3. 组件内部自己长期决定默认展示策略

例如：

- 删除确认文案
- 危险态按钮 class
- 默认状态 banner 是否显示

这些应优先进 facade。

### 4. 让 CSS 反推业务状态

CSS 可以控制显示，不应承担业务判断。

---

## 继续演进时的优先顺序

如果后续继续沿这条线推进，优先顺序应是：

1. 保持 `UiCommand` 命名与边界稳定
2. 保持 facade 的 `snapshot + action + default strategy` 结构稳定
3. 只在 facade 无法表达时，才考虑新增壳层 helper
4. 最后才考虑是否继续抽更高层的共享 page boundary trait

不建议现在做：

- 巨型全局 reducer/store
- 让所有页面强制同构
- 重新把 application 语义搬回 UI 状态层

---

## 当前状态判断

到目前为止，`rssr-app` 的页面层已经从：

- page-local runtime
- 页面自己调 service
- 页面自己决定大量默认展示策略

演进到：

- `ui/shell`
- `UiCommand / runtime / UiIntent`
- `page facade`
- semantic page shell

这已经是比较明确的：

- `headless active interface`
- CSS 负责呈现，语义和状态留在 Rust
- application 定义用例语义，infra 实现平台端口

方向实现版。

PR #40 的页面规则接入继续遵循上述 Backend 边界；Settings 使用逐字段补丁及 stored/submitted/pending 投影，Entries 补读沿用完整 Reread。详见[原生控件适配契约](./native-control-adapter-contracts.md)。
