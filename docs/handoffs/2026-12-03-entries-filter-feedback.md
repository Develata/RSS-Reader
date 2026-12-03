# 文章查询、筛选摘要与空结果提示共用范围

- 日期　2026-12-03
- 作者　Codex
- 分支　`codex/native-rule-priorities`，主检出目录
- 实施基线　`d47f9a8f`，本地与远端 `main` 均为 `ac553f6f`
- 实现提交　`c8229e42`，本记录以单独的文档提交归档
- 发布状态　无 tag 或 release
- 验证状态　`validated`（本机）

## 工作摘要

全局文章列表可以按保存的订阅 URL 筛选。删除唯一选中的订阅后，查询应返回零篇，并让用户清除筛选。此前查询与空列表提示各解析一次 URL，筛选摘要又从控件选项查找名称。现在列表只解析一次来源，普通 Rust 规则直接读取即将提交的查询，生成摘要和空结果原因。[设计契约](../design/native-ui-preparation.md#文章列表的勾选筛选与分页)

## 影响范围

改动集中在 `rssr-app` 的文章列表，以及对应的独立规则和浏览器验收入口。Web、桌面和 Android 共用这一页面装配。现有 Backend 查询、工作区存储及原生输入接口沿用各自的契约。

## 关键变更

- `EntryQuery.feed_ids` 保留三种情况。未指定来源时按路由查询，包含 ID 时按这些订阅查询，显式空列表匹配零篇。摘要从查询读取标题、已读、收藏和实际来源 ID，单一有效来源显示当前名称，部分或全部已删除时保留原选择数量。[筛选反馈](../../crates/rssr-app/src/pages/entries_page/filter_feedback.rs)
- 页面将同一份查询传给读取任务，摘要和空列表中的清除按钮共用同一筛选结果。首次列表读取完成后，当前结果为空时才显示提示。打开单订阅、返回全部文章和清除筛选继续使用原有控件。[页面入口](../../crates/rssr-app/src/pages/entries_page/mod.rs)
- 增加真实删除来源后的往返场景，并在标题无匹配时断言摘要、提示和清除入口。测试读取浏览器发给服务器的查询参数，同时核对屏幕上的结果。[Web 场景](../../scripts/browser/rssr_entries_lifecycle_acceptance.cjs)

## 验证与验收

环境为 macOS 27.2.1 arm64、Rust 1.100.1、Chrome 158.0.8127.91。以下路径相对于本机 `target/entries-filter-feedback/`。

| 检查 | 实测结果 |
| --- | --- |
| `python3 scripts/check_rule_boundary.py entries_state --target-dir <目录>` | 47 项通过，包括此次新增的 3 项。独立编译的 70 个依赖中没有 Dioxus、web-sys、Wry 或 Tao。见 `rules/entries_state-rule-boundary.json`。 |
| `cargo test --workspace --locked` | 1,348 项通过、5 项按原标记忽略、0 项失败。统计按各测试程序最终结果汇总，排除了时区测试的子进程重复输出。见 `workspace.log`。 |
| `cargo fmt --all --check`、`cargo clippy --workspace --all-targets --locked -- -D warnings`、`node --check scripts/browser/rssr_entries_lifecycle_acceptance.cjs`、`git diff --cached --check` | 均通过。 |
| `cargo check -p rssr-app --locked --target <目标>` | `wasm32-unknown-unknown` 和 `aarch64-linux-android` 均通过。Android 使用 NDK 30.0.16248370、API 34。 |
| `node scripts/browser/rssr_entries_lifecycle_acceptance.cjs` | 正式 Web 改前、改后各通过 11 组。两份 `acceptance.json` 内容相同，均只记录测试故意触发的一次 503。初始页面在 1536×864 和 390×844 的截图分别逐字节相同。见 `web-baseline/` 和 `web-candidate/`。 |
| `node scripts/browser/rssr_workspace_acceptance.cjs` | 候选通过 18 组工作区场景，页面异常为零。见 `workspace-web.log`。 |
| `bash scripts/run_server_web_regression.sh --suite acceptance --long`，指定候选静态包、服务和夹具 | 30 个场景、142 条断言通过，非预期控制台错误为零。轮询退避、离页慢响应、后台标签页超时三个长场景分别用时 32、37、37 秒。见 `server-acceptance/assertions.json`。 |

改前使用 `5960796d` 的正式 Web 构建，已核对其产品源码与本批基线相同，并逐项验证原构建清单中的五个 SHA-256。候选以 `dx build --platform web --package rssr-app --locked --release --debug-symbols false` 构建，服务与夹具以 `cargo build --locked -p rssr-web --bin rssr-web -p rssr-infra --example browser_fixture_library` 构建。候选清单沿 HTML 和加载脚本找到实际运行的 WASM，并记录服务及夹具的摘要。服务日志和 WASM 均含标识 `tree-d3d4dcbea00e`，对应实现提交 `c8229e42` 的 Git 树。服务器验收摘要还记录了开跑时的 HEAD `d47f9a8f`。见 `build-d3d4dcbea00e/identity.json`。

## 结果

在 1536 和 390 像素宽度下，选择 Alpha 得到 12 篇。删除 Alpha 后，浏览器发出显式空来源集合，列表显示零篇并提示清除。打开 Bravo 的请求只指定其订阅 ID，显示 12 篇。返回全部文章后仍是零篇，点击空提示中的清除按钮才恢复剩余 60 篇。每一步的查询参数均保存在对应的 Web 回执中。

## 风险与后续事项

原生桌面、手机 GUI、Kotlin／Swift 调用与远端 CI 尚未实测。dx 0.7.10 提示与项目 Dioxus 0.7.9 有补丁版本差异，正式 Web 构建与浏览器测试均已完成。

## 给下一位 Agent 的备注

其他 Rust 宿主接入时，用构造该查询的同一份状态快照生成反馈。筛选摘要需要保存的原始选择数，部分来源已删除时，该数量会大于有效 ID 数。查询与失效来源的行为可直接用独立规则和 Web 场景复验。[验收入口](../testing/native-control-acceptance.md)
