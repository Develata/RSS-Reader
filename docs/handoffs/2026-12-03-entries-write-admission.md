# 文章卡片与批量操作共用写入条件

- 日期　2026-12-03
- 作者　Codex
- 分支　`codex/native-rule-priorities`，主检出目录
- 实施基线　`93e14dda`。本地及远端 `main` 均核对到 `ac553f6f`。
- 实现提交　`5960796d`，本记录以单独的文档提交归档
- 发布状态　无 tag 或 release
- 验证状态　`validated`（本机）

## 工作摘要

文章卡片、批量按钮和页面会话原先分别组合写入条件。在一篇文章正在写入时，直接调用旧的批量请求构造函数，仍能为另一篇勾选的文章生成归档请求。既有页面通过额外检查挡住了这次操作。现在按钮在渲染时、会话在受理点击时，都向列表的同一份 Rust 规则查询。[阅读工作区契约](../design/frontend-command-reference.md#阅读工作区2026-10-24)

## 影响范围

改动限于 `rssr-app` 的文章卡片、批量工具栏和会话，以及相应文档和 Web 验收。Web、桌面和 Android 的 Dioxus 列表使用同一入口。任务归属、写入回执和存储继续走原来的 App 与 Backend。

## 关键变更

- 卡片操作区区分可写、该行写入在途、批量操作占用。该行正在写入才显示行级忙碌。单篇写入期间仍可改勾选、操作其他行。卡片回调复用正在显示的文章摘要，到点击时才复制命令所需的标题。[写入规则](../../crates/rssr-app/src/pages/entries_page/write_lifecycle.rs) · [卡片](../../crates/rssr-app/src/pages/entries_page/cards.rs)
- 批量按钮从渲染快照查询准入。会话在发起请求前重新读取当前状态，须有勾选且没有任何单篇或批量写入在途，才把明确选中的文章 ID 复制到请求。新回归保留一张可操作的旧快照，然后在最新状态制造冲突，检查实际请求被拒绝。[会话入口](../../crates/rssr-app/src/pages/entries_page/session/articles.rs)
- Web 的在途写入场景只暂停指定的已读或归档请求。测试核对 HTTP 方法、归档请求中的文章 ID、行与批量组的忙碌状态、勾选是否还能修改，以及失败后的重试。[浏览器场景](../../scripts/browser/rssr_workspace_acceptance.cjs)

## 验证与验收

环境为 macOS 27.2.1 arm64、Rust 1.100.1、Chrome 158.0.8127.91。下列本机回执位于 `target/entries-write-admission/`。

| 检查 | 结果 |
| --- | --- |
| `cargo test -p rssr-app --locked --test entries_state_rules a_rendered_selection_cannot_start_an_overlapping_write` | 改前在“另一篇正在写入”断言失败，见 `before-rule.log`。改后的同一场景覆盖行写入、解锁和批量写入。 |
| `python3 scripts/check_rule_boundary.py entries_state --target-dir <新目录>` | 列表状态 44 项通过，其中 10 项针对写入。实际编译依赖 70 个，检查通过，依赖图中无 Dioxus、web-sys、Wry、Tao。见 `rules/entries_state-rule-boundary.json`。 |
| `cargo test --workspace --locked` | 1,342 项通过、5 项按原标记忽略，失败为零。统计已排除时区测试子进程的重复输出。覆盖会话拒绝连续操作、两种单篇回执解锁、离页写入与补读的归属。 |
| `cargo fmt --all --check`、`cargo clippy --workspace --all-targets --locked -- -D warnings`、浏览器脚本的 `node --check`、`git diff --cached --check` | 均通过。 |
| `cargo check -p rssr-app --locked --target <目标>` | `wasm32-unknown-unknown` 与 `aarch64-linux-android` 均通过。Android 使用 NDK 30.0.16248370、API 34。 |
| `node scripts/browser/rssr_entries_lifecycle_acceptance.cjs` | 增强后的同一脚本在改前与候选各通过 9 组，均无页面异常或非预期控制台错误，各有一次用例故意拒绝的 503。两组初始截图在 1536×864 和 390×844 下分别逐字节相同。见 `web-baseline/`、`web-candidate/`。 |
| `node scripts/browser/rssr_workspace_acceptance.cjs` | 候选的 18 组工作区场景全部通过，页面异常为零。另在 390×844 视口调用同一 `pendingWrites` 场景，已验证归档请求只包含勾选的 71、72 两篇，以及故意拒绝单篇写入后可重试。见 `workspace-web.log`、`mobile-write/acceptance.json`。 |
| `bash scripts/run_server_web_regression.sh --suite acceptance --long`，指定候选静态包、服务和夹具 | 30 个场景及 142 条断言全部通过，非预期控制台错误为零。三个长场景分别为轮询退避、离页后的慢响应和后台标签超时。见 `server-acceptance/assertions.json`。 |

静态包由 `dx build --platform web --package rssr-app --locked --release --debug-symbols false` 构建，服务和夹具由 `cargo build --locked -p rssr-web --bin rssr-web -p rssr-infra --example browser_fixture_library` 构建。改前包来自 `0eb9e8d5`，产品源码与实施基线相同。已核对两个包各自的 HTML、加载脚本、实际加载的 WASM、服务和夹具摘要。候选 WASM、服务及运行日志的构建标识为 `tree-7ae17e6c101d`，对应 `5960796d` 的 Git 树。服务器摘要中的 `93e14dda` 是开跑时的 HEAD。见 `build-7ae17e6c101d/identity.json`。

## 结果

第二个宿主可以使用相同的 Rust 写入条件投影按钮状态，并在收到操作时重验。行级与批量的发起条件、请求内容及失败恢复已在现有正式 Web 入口验证。

## 风险与后续事项

桌面和手机原生 GUI、Kotlin／Swift 调用与远端 CI 尚未实测。两次标题复制的移除可由代码核对，本批没有测量端到端渲染耗时。本机 dx 0.7.10 与项目 Dioxus 0.7.9 相差一个补丁版本，Web 构建完成。

## 给下一位 Agent 的备注

复用写入条件时，按钮读取渲染快照，会话受理点击前读取当前状态。两次读取各有用途。若需复验任务时序，可复用独立规则测试及工作区的 `pendingWrites` 场景。[列表会话说明](../../crates/rssr-app/src/pages/entries_page/session/README.md)
