# 订阅页任务归属与离页回执

- 日期：2026-12-03
- 作者 / Agent：Codex
- 分支：`codex/native-rule-priorities`
- 实施基线：`4733879d`。已核对本地和远端 `main` 同为 `ac553f6f`
- 相关 commit：`1d7e1a54` 实现、契约及浏览器场景，`41931c47` 补充快照取消回归（交接前 HEAD）
- 相关 tag / release：无
- 状态：`validated`（本地）

## 工作摘要

订阅页原先在会话内分别判断哪些命令交给 App、哪种命令需要工作区锁，以及页面关闭后如何处理回执。这些决定现由订阅功能的普通 Rust 模块负责。会话继续执行命令，并持有页面实例、App 作用域和锁。[本批需求与排序依据](./2026-12-03-next-shared-rules-assessment.md)

## 影响范围

- `rssr-app` 的订阅页。Web、桌面和 Android 走同一条生产路径。
- 更新订阅命令契约、原生规则索引，以及正式服务器模式的浏览器回归。界面布局、交互文案与 Penpot 沿用原版。

## 关键变更

- 请求规则逐项匹配 `FeedsCommand`。添加、单来源刷新、配置导入、来源保存由 App 持有。只有来源保存取得与文章列表共用的排序锁。“刷新全部”直接进入 Shell 的手动刷新入口。只有快照完成时才读取发起页的查询代次。[请求规则](../../crates/rssr-presentation/src/commands/request_policy.rs)
- 发起页已卸载时，按回执顺序应用每份设置，再发布最后一条全局提示。类型化失败沿用现有错误与结果未知的区分。回执直接遍历一次，重新进入的页面独立持有自己的草稿、候选及提交状态。[离页规则](../../crates/rssr-presentation/src/commands/off_page.rs) · [生产装配](../../crates/rssr-app/src/pages/feeds_page/session.rs)
- 浏览器夹具提供含两个真实 RSS 发现链接的网页。测试暂缓该页响应，离开订阅页、重新进入并输入另一个地址后再放行。断言全局提示可见、新输入保留、无候选、提交按钮可用，随后从新页面重新提交原地址并核对两个候选 URL。[浏览器场景](../../scripts/browser/rssr_server_acceptance.mjs)

## 验证与验收

环境为 macOS 27.2.1 arm64、Rust 1.100.1、Chrome 158.0.8127.91。下表的日志位于本机 `target/feeds-task-ownership/`。

| 检查 | 结果与证据 |
| --- | --- |
| `cargo test -p rssr-app --locked --bin rssr-app 'pages::feeds_page::'` | 改前 44 项、最终 50 项通过。会话测试实际卸载发起页，分别检查快照等待被释放、App 作业继续、导入设置和通知仍生效。见 `feeds-final.log` |
| 普通 Rust 独立编译 | `cargo build -p rssr-api --locked` 后直接用 `rustc --edition=2024 --test --deny=warnings` 编译实际命令、回执、请求及错误模块。11 项订阅规则、1 项共用错误规则通过。显式链接 `rssr_api`、`rssr_application`、`rssr_domain`、`url`，依赖图不含 Dioxus、web-sys、Wry 或 Tao。重跑入口及完整参数见 `rules/check.py`、`rules/receipt.json` |
| `cargo test --workspace --locked` | 1246 项通过、5 项按原标记忽略。应用目标 429 项通过、1 项忽略。统计排除时区测试的子进程重复输出，见 `workspace-final.log` |
| `cargo fmt --all --check`、`git diff --cached --check`、`cargo clippy --workspace --all-targets --locked -- -D warnings` | 均通过 |
| `cargo check -p rssr-app --locked --target wasm32-unknown-unknown` 及 `--target aarch64-linux-android` | 均通过。Android 使用 NDK 30.0.16248370、API 34 |
| 改前正式 Web | 核对上一批 `tree-b718c2609fa0` 构建与本批基线的产品源码一致。已有 4 个任务离页场景及新增的订阅发现回归均通过，见 `baseline/assertions.json`、`baseline-discovery-verified/assertions.json` |
| 候选正式 Web | `bash scripts/run_server_web_regression.sh --suite acceptance --long`，使用已核对的服务、夹具与静态目录。30 个场景、142 条断言全部通过，非预期控制台错误为零。覆盖重开订阅页后的两类迟到回执，以及轮询退避、慢离页响应、后台标签页超时三个长场景。见 `web/assertions.json` |
| 候选工作区 Web | `node scripts/browser/rssr_workspace_acceptance.cjs` 的 18 组场景通过，页面异常为零，包括来源编辑提交中返回、读取新 URL 后保存筛选。见 `workspace/run.log` |

候选通过 `dx build --platform web --package rssr-app --locked --release --debug-symbols false` 构建。服务与夹具使用 `cargo build --locked -p rssr-web --bin rssr-web -p rssr-infra --example browser_fixture_library`。沿实际加载的 HTML、JS、WASM 核对构建标识，服务与页面均为 `tree-f0fe91e91c8a`，对应实现提交 `1d7e1a54` 的 Git 树。验收脚本在提交前运行，`web/summary.md` 的 commit 字段记录了当时的 HEAD `4733879d`。实际产物摘要见 `candidate-build/identity.json`。后续提交 `41931c47` 仅增补 `#[cfg(test)]` 会话回归。

新增浏览器用例初次编写时把提示片段当成外层通知的完整文本，等待超时。改为在该通知的状态元素内核对提示内容、语气和可见性后，同一基线构建通过。初次运行的页面和日志保留在 `baseline-discovery/`。

## 结果

请求归属和离页回执均已接入现有订阅页，并可独立于 UI 框架运行。

## 风险与后续事项

本次未运行桌面或移动设备的原生 GUI，也未接入 Kotlin 或 Swift 宿主。dx 0.7.10 报告与仓库 Dioxus 0.7.9 的补丁版本有差异，随后完成上述构建。Cargo 报告了既有的 `getrandom` 声明、`block` 未来兼容性和 Android 目标的未使用常量提示。

## 给下一位 Agent 的备注

接入其他宿主时，把回执交给发起操作的页面实例，并区分 App 作业和页面任务。下一批候选是设置页四个数值字段的编辑校验和草稿更新。[订阅命令契约](../design/frontend-command-reference.md#订阅相关) · [后续候选](./2026-12-03-next-shared-rules-assessment.md)
