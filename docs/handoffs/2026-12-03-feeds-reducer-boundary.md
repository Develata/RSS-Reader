# 订阅页状态转换独立编译与四组共享规则验证

- 日期：2026-12-03
- 作者 / Agent：Codex
- 分支：`codex/native-rule-priorities`，主检出目录
- 实施基线：`822463d2`。开始时本地及远端 `main` 同为 `ac553f6f`。
- 相关 commit：`23f09d1e`（实现、规则测试、CI 与契约）。本记录随其后的文档提交。
- 相关 tag / release：无
- 状态：`validated`（本机）

## 工作摘要

此前的独立测试覆盖订阅任务和离页回执，但没有编译负责确认删除、配置导入及来源编辑的页面 reducer。把它加入独立测试后，编译在 Dioxus 导入和 `Signal` 类型处失败。整个 reducer 只有一个调用方需要信号写入，已将这一步收回页面会话。[状态更新与命令执行](../design/native-ui-preparation.md#订阅页的状态更新与命令执行)

## 影响范围

产品改动限于 `rssr-app` 订阅页的状态更新入口。Web、桌面与 Android 共用它。验证工具涉及文章列表、订阅、设置和阅读四组规则，以及现有 CI 的原生 crate 检查。

## 关键变更

- 会话在一次信号写入中取得 reducer 返回的命令，释放借用后执行。普通 Rust 复用现有的页面状态、意图、命令和错误类型。来源编辑、快照代次及离页回执仍分别由其所属模块处理。[reducer](../../crates/rssr-app/src/pages/feeds_page/reducer.rs) · [会话](../../crates/rssr-app/src/pages/feeds_page/session.rs)
- 原测试从空状态请求配置导入，缺少快照指纹，实际没有进入待确认状态。修订后的测试检查删除和导入各自确已等待确认，并在打开编辑的当次状态更新后断言确认已清除。
- 列表和订阅的独立测试入口随源码提交。每组声明自己的直接依赖，订阅与设置在同次调用中共用一次 API 构建。Reader、Settings 原脚本继续接受原参数并生成同名回执。CI 复用现有 job。[独立编译入口](../../scripts/check_rule_boundary.py) · [验收说明](../testing/native-control-acceptance.md#当前入口)

## 验证与验收

环境为 macOS 27.2.1 arm64、Rust 1.100.1、Chrome 158.0.8127.91。下列本地日志和回执位于 `target/native-rule-boundaries/`。

| 检查 | 实际结果 |
| --- | --- |
| `python3 scripts/check_rule_boundary.py feeds`，使用本次隔离目标目录 | 迁移前在生产 reducer 上复现 E0433 与 E0425，见 `boundary-before.log`。迁移后相同生产模块通过。 |
| 从候选 Git 树导出源码，以全新目标目录运行 `python3 scripts/check_rule_boundary.py entries feeds settings reader --target-dir <目录>` | 列表 5 项、订阅 37 项、设置 23 项、阅读 38 项全部通过。订阅包括 17 项 reducer、8 项编辑、7 项请求、4 项离页回执和 1 项错误映射。四个本机依赖图均无 Dioxus、web-sys、Wry、Tao。见 `clean-rules/*-rule-boundary.json`。 |
| 原有 `check_reader_rule_boundary.py`、`check_settings_rule_boundary.py`，传入 `--target-dir` | 38、23 项分别通过。已逐项比对改前回执的测试名、显式依赖和编译依赖清单。 |
| `cargo test -p rssr-app --locked --bin rssr-app 'pages::feeds_page::'` | 改前及改后各 50 项通过，包括订阅快照取消、App 作业在离页后继续和重开页面的回执归属。 |
| `cargo test --workspace --locked` | 1294 项通过，5 项按原标记忽略。已排除时区子进程重复输出。新测试入口也会在工作区中运行相同的规则用例。 |
| `cargo fmt --all --check`、`git diff --cached --check`、`cargo clippy --workspace --all-targets --locked -- -D warnings`、`actionlint .github/workflows/ci.yml` | 均通过。 |
| `cargo check -p rssr-app --locked` 分别指定目标 `wasm32-unknown-unknown` 和 `aarch64-linux-android` | 两个目标均通过。Android 使用 NDK 30.0.16248370、API 34。 |
| `node scripts/browser/rssr_workspace_acceptance.cjs` | 已核对上一批构建的五份文件摘要及产品源码，基线和候选各 18 组通过，页面异常均为零。覆盖编辑来源时撤销待确认删除、离页保存及偏好写入顺序。见 `web-before.log`、`workspace-web.log`。 |
| `node scripts/browser/rssr_native_preparation_acceptance.cjs` | 候选在 1536 和 390 像素视口合计 10 组通过，页面异常与控制台错误均为零。见 `settings-web/acceptance.json`。 |
| `bash scripts/run_server_web_regression.sh --suite acceptance --long`，指定候选静态包、服务和夹具 | 30 个场景及 142 条断言全部通过，非预期控制台错误为零。包括重开订阅页后收到旧发现结果，以及轮询退避、慢离页响应和后台标签超时三个长场景。见 `server-acceptance/assertions.json`。 |

正式 Web 由 `dx build --platform web --package rssr-app --locked --release --debug-symbols false` 构建，服务与夹具由 `cargo build --locked -p rssr-web --bin rssr-web -p rssr-infra --example browser_fixture_library` 构建。按 HTML、JS 中的引用找到实际加载的 WASM，核对其内嵌标识与服务二进制、运行日志均为 `tree-bf565461ba54`。它对应实现提交的 Git 树，文件摘要在 `build-bf565461ba54/identity.json`。浏览器摘要的 commit 字段记录运行时的 HEAD `822463d2`，当时上述候选改动仍在暂存区。

## 结果

同一份订阅状态转换现在可在普通 Rust 测试程序和现有 Dioxus 应用中运行。页面写入一次状态后再调度副作用，两个入口的实际行为分别通过规则测试和正式 Web 验收。

## 风险与后续事项

本次未运行原生桌面或移动 GUI，Kotlin、Swift 调用接口及系统交互仍待相应宿主接入验证。CI 工作流已做本地静态检查，结果未经过远端执行。本机 dx 0.7.10 报告与仓库 Dioxus 0.7.9 的补丁版本差异，随后完成构建。Cargo 另报告既有的 `getrandom` 声明、`block` 未来兼容性及 Android 上的未使用常量。

## 给下一位 Agent 的备注

列表的独立编译当前覆盖卡片解析及偏好保存。若下一批需要复用多选、筛选和翻页的完整状态转换，可从列表 reducer 与会话之间的信号写入入口开始，核对分页和查询回执归属。[列表 reducer](../../crates/rssr-app/src/pages/entries_page/reducer.rs) · [列表会话](../../crates/rssr-app/src/pages/entries_page/session.rs)
