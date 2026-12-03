# 文章列表勾选、筛选与分页的共享 Rust 规则

- 日期　2026-12-03
- 作者　Codex
- 分支　`codex/native-rule-priorities`，主检出目录
- 实施基线　`56bd34a7`。开工时本地与远端 `main` 均为 `ac553f6f`。
- 实现提交　`0eb9e8d5`（本记录另行提交）
- 状态　`validated`，本机验证。本批未发布或打 tag。

## 工作摘要

文章列表原先在勾选、分组和目录跳转三处各自计算分页，搜索范围变化时还需页面依序派发清空勾选和回首页两个意图。本批先补充行为契约，再让这些入口共用列表自己的 Rust 规则。列表状态现在可以脱离 Dioxus 独立编译和测试。[设计契约](../design/native-ui-preparation.md#文章列表的勾选筛选与分页)

## 影响范围

产品改动位于 `rssr-app` 的文章列表与状态筛选按钮回调。Web、桌面与 Android 继续使用同一个页面入口。现有 CI 的 `rssr-api` 检查增加了列表状态的独立编译。本批沿用现有布局、文案、可访问性属性和样式。

## 关键变更

- 单篇勾选、整页勾选、卡片分组和目录定位共用页码与区间计算。实际换页清空勾选，同页目录定位保留勾选。刷新移除行时按当前页的文章 ID 核对剩余勾选。[分页](../../crates/rssr-app/src/pages/entries_page/pagination.rs) · [状态转换](../../crates/rssr-app/src/pages/entries_page/reducer.rs)
- 阅读状态与收藏状态各自切换。按钮上报点击的选项，Rust 依据界面展示的当前值决定切换或取消。恢复已存筛选时仍直接应用存储值。[意图](../../crates/rssr-app/src/pages/entries_page/intent.rs)
- 首次挂载沿用恢复页码，随后打开其他订阅或更改搜索词时，单次状态更新同时清空勾选和回到首页。会话持有响应式信号并核对异步回执，宿主执行查询、任务取消和滚动。[会话](../../crates/rssr-app/src/pages/entries_page/session.rs) · [页面入口](../../crates/rssr-app/src/pages/entries_page/mod.rs)

## 验证与验收

环境为 macOS 27.2.1 arm64、Rust 1.100.1、Chrome 158.0.8127.91。下面的本机证据位于 `target/entries-state-rules/`。

| 检查 | 实际结果 |
| --- | --- |
| `python3 scripts/check_rule_boundary.py entries entries_state feeds settings reader --target-dir <新目录>` | 改前将生产 reducer 纳入独立编译，在 Dioxus 导入及 `Signal` 处失败。改后从实现提交的 Git 树导出源码，在全新目标目录运行，五组分别通过 5、43、37、23、38 项。列表状态的已编译依赖中无 Dioxus、web-sys、Wry、Tao。见 `boundary-before.log`、`final-rules/*-rule-boundary.json`。 |
| `cargo test -p rssr-app --locked --bin rssr-app 'pages::entries_page::'` 与 `cargo test --workspace --locked` | 列表页 143 项通过、1 项忽略。工作区 1,340 项通过、5 项按原标记忽略，失败为零。工作区统计已扣除时区测试子进程的重复输出。 |
| `cargo fmt --all --check`、`cargo clippy --workspace --all-targets --locked -- -D warnings`、`actionlint .github/workflows/ci.yml`、浏览器脚本的 `node --check` | 全部通过。 |
| `cargo check -p rssr-app --locked --target <目标>` | `wasm32-unknown-unknown` 与 `aarch64-linux-android` 均通过。Android 使用 NDK 30.0.16248370、API 34。 |
| `node scripts/browser/rssr_entries_lifecycle_acceptance.cjs` | 相同脚本在改前与候选构建各通过 9 组。覆盖四个筛选按钮的相互独立与重复点击、跨页搜索回首页，以及搜索后刚勾选的文章仍可见时清空勾选。两次页面异常和非预期控制台错误均为零，各有一次按用例注入的预期写入失败。 |
| `node scripts/browser/rssr_workspace_acceptance.cjs` 与 `node scripts/browser/rssr_directory_page_order_acceptance.cjs` | 候选工作区通过 18 组，页面异常为零。5,000 篇文章的目录夹具通过 26 条检查，覆盖 1278、760、390 像素宽度、同页勾选和跨页定位。 |
| `bash scripts/run_server_web_regression.sh --suite acceptance --long`，指定候选静态包、服务与夹具 | 30 个场景、142 条断言全部通过，非预期控制台错误为零。三个长场景分别是轮询退避、离页后慢响应和后台标签超时。见 `server-acceptance/assertions.json`。 |

正式 Web 静态包取自 `dx build --platform web --package rssr-app --locked --release --debug-symbols false`，服务和夹具取自 `cargo build --locked -p rssr-web --bin rssr-web -p rssr-infra --example browser_fixture_library`。已核对改前与候选的 HTML、加载脚本、WASM、服务和夹具的 SHA-256。候选的 WASM 和服务均带有 `tree-07f1455b8ddf`，对应实现提交的 Git 树。浏览器摘要里的 `56bd34a7` 是构建尚在暂存区时的 HEAD。见 `build-07f1455b8ddf/identity.json`。

1536×864 和 390×844 的列表初始截图均与第一次基线逐字节相同。第二次基线的移动截图有 59 个像素各相差一个色阶，两次基线之间也有相同差异。见 `screenshot-comparison.json`。

## 结果

已在正式 Web 的页面入口验证同一份列表状态转换。原生宿主可以按同一契约处理勾选、筛选和分页，已有的查询代次、写入回执与偏好恢复继续由原会话协调。

## 风险与后续事项

本次原生覆盖到编译，桌面和手机 GUI、Kotlin／Swift 实际调用以及远端 CI 尚未实测。本机 dx 0.7.10 提示与仓库 Dioxus 0.7.9 有补丁版本差异，构建完成。Cargo 输出中另有既有的 `getrandom` 声明、`block` 未来兼容及 Android 未使用常量提示。

## 给下一位 Agent 的备注

验证列表行为从现有独立入口开始。涉及离页后的迟到响应时，还应运行真实浏览器的列表和服务器长场景，两者分别覆盖状态规则和任务时序。[列表规则测试入口](../../crates/rssr-app/tests/entries_state_rules.rs) · [验收说明](../testing/native-control-acceptance.md#当前入口)
