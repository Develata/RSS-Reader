# 多端共用规则的下一批候选

- 日期：2026-12-03
- 作者 / Agent：Codex
- 分支：`codex/native-rule-priorities`，使用主检出目录
- 评估基线：本地 `main` 与远端 `refs/heads/main` 均为 `ac553f6fc7053d9456b23bb04c5da0ca074fcd61`（PR #77）
- 相关 commit：本记录及索引所在的文档提交
- 相关 tag / release：无
- 状态：`validated`（源码核对与现有 Rust 回归）

## 工作摘要

建议下一批只做文章列表的**浏览偏好保存规则**。连续改筛选、读回已存偏好、写入结果未知和离页，都影响是否应再保存一次。第二个界面宿主要遵循同一套决定。当前端已经显示正确的最后一次选择时，单看画面仍可能漏掉多写一次或将旧值写回的问题。

## 影响范围

评估覆盖 `rssr-app` 的文章列表、订阅页和设置页，以及文章列表调用的既有应用服务。当前 Web、桌面和 Android 共用 Dioxus 页面。未来 Kotlin、Swift 或 Rust 原生视图可把用户操作交给对应功能的 Rust 规则。

## 关键变更

交接文稿及索引记录以下三项候选与建议顺序。

### 1. 文章列表的浏览偏好保存

页面把偏好读取状态和当前筛选交给会话。`can_schedule_save` 已独立检查捕获时与执行时的就绪状态。随后要丢弃一次恢复产生的回填、与已知存储值比对、替换等待中的选择，还是立刻保存，这些决定仍在 Dioxus 会话里。收到回执后，同一循环还决定是否失去对存储值的把握，以及是否继续保存等待中的选择。[页面入口](../../crates/rssr-app/src/pages/entries_page/mod.rs) · [现有准入](../../crates/rssr-app/src/pages/entries_page/preferences_policy.rs) · [保存循环](../../crates/rssr-app/src/pages/entries_page/session/workspace.rs)

建议复用 `EntriesWorkspaceState` 与原有页面状态，在 `entries_page` 内提取收到新选择和写入结束时的决定。保留 App 持有的写入任务与排序锁。页面上展示的等待值和能在页面销毁后继续工作的队列各有生命周期。原页面仍在时向它发布回执，离页后由 Shell 报告失败并在队列处理完毕后重读。实际落盘仍经 `UiCommand`、`Backend` 和现有应用服务。[会话约束](../../crates/rssr-app/src/pages/entries_page/session/README.md) · [新页面读取顺序](../../crates/rssr-app/src/pages/entries_page/session/queries.rs) · [持久化入口](../../crates/rssr-application/src/entries_workspace_service.rs)

**建议先校准命令参考。** 其中写的是任务执行前再核对页面当前选择。源码实际在接受选择时同步登记，即使原页面在写入等待期间卸载，App 也会完成已经接受的最后一次选择。现有卸载测试明确断言了写入次数和最终值。[命令参考](../design/frontend-command-reference.md) · [卸载与顺序测试](../../crates/rssr-app/src/pages/entries_page/session/tests.rs)

下列四组事件可用来同时检查生产规则输出和实际写入次数。

| 事件 | 要验证的结果 |
| --- | --- |
| 首次读取失败，用户改筛选，后来读取恢复 | 保留用户选择，恢复动作自身产生零次保存 |
| 第一笔写入在途，用户又连续切换两次 | 第一笔结束后只比较最后的选择，与已确认值相同时停止 |
| 写入结果未知 | 将存储值标为未知，不自动重放该请求。排队的后续用户选择仍可保存 |
| 已登记最后一次选择后离页，又编辑来源 URL 或重开列表 | 已接受的保存先完成，来源编辑与新页面读取按现有顺序执行。旧回执只归原页面或 Shell |

现有 Web 验收可直接复用 `preferenceOrdering`、`preferencesSurviveNavigation`、`reopeningDuringSourceEdit` 和 `preferencesRecoveredAfterArticleWrites`。[浏览器场景](../../scripts/browser/rssr_workspace_acceptance.cjs)

### 2. 订阅页任务的归属与离页回执

`FeedsRequestPlan` 已管理快照代次和刷新类别。会话另行判定哪些命令由 App 持有、哪种需等待工作区写入锁，以及发起页已关闭时哪些结果仍须生效。例如配置导入返回的新设置仍应用到全局，添加订阅得到多个候选时则给出全局提示，让用户回到订阅页重新选择。建议在订阅页已有策略旁集中这些决定，由会话执行任务、按原顺序更新主题和发布提示。验收可复用订阅页卸载、重新进入和关闭 App 的测试。[请求规则](../../crates/rssr-app/src/pages/feeds_page/request_policy.rs) · [命令执行和回执分发](../../crates/rssr-app/src/pages/feeds_page/session.rs)

### 3. 设置页四个数值字段的输入规则

刷新间隔、归档月数、分页大小和阅读字号的控件都在输入回调中判断能否解析。失败时保留上一个可解析值，标记本字段当前代次的提示，并使更早的 CSS 文件导入失效。建议让普通 Rust 接收字段与输入值，决定草稿及提示如何更新。键盘、输入法组词和焦点归控件，回填代次及保存时归一化复用已有规则。例如每页数量输入 `0` 时，草稿保留 `0`，提交时才换为默认值。独立设置面板若纳入数值编辑，可把这项提前。[四个输入回调](../../crates/rssr-app/src/pages/settings_page/preferences.rs) · [编辑入口](../../crates/rssr-app/src/pages/settings_page/facade.rs) · [保存规则](../../crates/rssr-app/src/pages/settings_page/save_policy.rs) · [字段回填验收](../../scripts/browser/rssr_native_preparation_acceptance.cjs)

## 验证与验收

- `git rev-parse main` 与 `git ls-remote origin refs/heads/main` 核对至上述同一提交。
- `cargo test -p rssr-app --locked --bin rssr-app --test settings_rules --quiet` 在本机 macOS 通过。应用目标 419 项通过、1 项忽略，Settings 规则目标 20 项通过。Cargo 提示工作区已有 `getrandom` 依赖声明未使用。
- 本次未运行浏览器或原生 GUI。下一批可使用上面列出的浏览器场景。上一批的 Web 验收已有单独记录。[PR #77 交接](./2026-12-03-shared-native-rules.md)

## 结果

下一批建议只提取文章列表偏好的写入决定。文稿先描述受理选择的实际时机与离页保证，代码提取后用普通 Rust 直接运行同一份生产规则，再通过现有页面核对写入次数与最终值。

## 风险与后续事项

渲染侧已有文章分组与分页投影、Reader 正文选择和阅读位置控制器，可按需直接复用。原生正文渲染的 CSS、选择复制、输入法与无障碍仍需要候选宿主实测。[列表投影](../../crates/rssr-app/src/pages/entries_page/presenter.rs) · [正文边界](../design/reader-rendering-boundary.md)

## 给下一位 Agent 的备注

这批提取可以在现有页面背后完成。若另行推进可见视图，先知会维护者，再依次更新 Penpot、文稿与代码。[多端分工](../design/native-ui-preparation.md)
