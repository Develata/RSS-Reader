# 文章列表浏览偏好的共享保存规则

- 日期：2026-12-03
- 作者 / Agent：Codex
- 分支：`codex/native-rule-priorities`，使用现有检出目录
- 评估基线：`main` 的 `ac553f6f`，前置评估文稿 `c9af768e`
- 产品提交：`f3d4bd370c79fbafef17e5600fb6f4e2b62588ec`，tree 为 `b718c2609fa0228d405f36a903123be5537eaeab`
- 相关 tag / release：无
- 状态：`validated`（本地规则、工作区、Web 验收和编译检查）

## 工作摘要

用户在第一笔保存期间连续切换筛选，发起页还可能在回执抵达前关闭。本批将收到新选择和写入回执时的决定收进文章列表的普通 Rust 模块。现有界面和未来宿主都可以直接使用同一套决定。[候选评估](./2026-12-03-next-shared-rules-assessment.md)

## 影响范围

- 模块为 `rssr-app` 文章列表的偏好保存策略与会话，以及前端命令和原生化设计文稿。
- Web、桌面、Android 共用这一生产入口。本次实现只涉及视图背后的偏好保存。

## 关键变更

- 先按现行行为修正命令参考。页面受理时同步登记用户选择，App 持有任务直到本轮待写选择处理完毕。加载时捕获的默认值和恢复读取产生的那次回填都不能触发保存。[命令契约](../design/frontend-command-reference.md)
- `preferences_policy.rs` 只依赖 `rssr_domain::EntriesWorkspaceState`。它判断跳过、替换等待中的选择或开始保存，并指出是否要消费一次回填。写入完成后，根据最后的确认值或未知结果更新已知存储值，只有等待中的选择仍需保存才继续。明确失败沿用上一已知值。[生产策略与直接测试](../../crates/rssr-app/src/pages/entries_page/preferences_policy.rs)
- 会话持有跨页保存所需的队列与排序锁，调用原有 `UiCommand` 并把回执投递给原页面或 Shell。比较回填值时直接借用，发布页面状态前结束借用。新增装配回归覆盖「全部 → 仅未读 → 全部 → 仅未读」，在第一笔等待期间登记后两个选择，断言仅一次调用、资料库最终为「仅未读」、页面等待值已清空。[保存会话](../../crates/rssr-app/src/pages/entries_page/session/workspace.rs) · [装配测试](../../crates/rssr-app/src/pages/entries_page/session/tests.rs)

## 验证与验收

本机为 macOS 27.2.1 arm64，Rust 1.100.1，Chrome 158.0.8127.91。原始日志和补充验证脚本在本机 `target/workspace-save-policy/`。

| 验证 | 实际结果 |
| --- | --- |
| 改前 `cargo test -p rssr-app --locked --bin rssr-app pages::entries_page::session::tests::` | 32 项全部通过 |
| 独立编译生产策略 | `cargo build -p rssr-domain --locked` 后，使用 `rustc --edition=2024 --test --deny=warnings` 引入生产文件。仅显式链接 `rssr_domain`，依赖图无 Dioxus、web-sys、Wry 或 Tao。4 项全部通过，完整参数见 `rules/receipt.json` |
| `cargo test --workspace --locked` | 1240 项通过，5 项按原标记忽略。统计排除了时区测试启动的子进程重复输出。应用目标 423 项通过、1 项忽略 |
| `cargo fmt --all --check`、`git diff --cached --check`、`cargo clippy --workspace --all-targets --locked -- -D warnings` | 均通过 |
| `cargo check -p rssr-app --target wasm32-unknown-unknown --locked` 及 `--target aarch64-linux-android` | 均通过。Android 使用 NDK 30.0.16248370、API 34 |
| 基线和候选分别执行 `node scripts/browser/rssr_workspace_acceptance.cjs` | 两次均为相同的 18 项通过，页面异常均为零。包括连续选择、离页保存、修改来源地址后重开，以及读取失败后的筛选恢复。[场景入口](../../scripts/browser/rssr_workspace_acceptance.cjs) |

基线复用 PR #77 的 `tree-23c3824736b7` Web 包与服务，已比对评估基线的产品源码、依赖与资源。候选以 `RSSR_BUILD_ID=tree-b718c2609fa0` 运行 `dx build --platform web --package rssr-app --locked --release --debug-symbols false`，服务及夹具由 `cargo build --locked -p rssr-web --bin rssr-web -p rssr-infra --example browser_fixture_library` 构建。已核对候选 WASM、服务二进制和运行日志的标识。

### Web 写入结果未知

在隔离的真实服务器上用 Playwright 转发第一笔工作区 PUT，等到 HTTP 200 后另行读取资料库，确认「仅未读」已经保存。向浏览器交付无法解析的响应正文，再离页、重开并查询资料库。两种操作分别使用刚初始化的资料库。

| 等待第一笔响应期间的操作 | 浏览器发出的 PUT，按顺序 | 实测结果 |
| --- | --- | --- |
| 无后续选择 | `unread_only` | 页面显示「结果未知」。重开后筛选和资料库均为「仅未读」 |
| 用户切回「全部」 | `unread_only`、`all` | 释放第一笔响应后才发送第二笔，返回 HTTP 200。重开后筛选和资料库均为「全部」 |

两组页面异常均为零。可重跑脚本和结果分别在 `unknown-receipt/check.cjs` 与 `unknown-receipt/assertions.json`。

## 结果

两个决定均可在没有界面框架的 Rust 进程中直接运行。当前 Web 宿主对连续编辑、离页和结果未知的行为已通过上述场景验收。

## 风险与后续事项

本次没有运行桌面或移动原生 GUI。Web 构建使用本机 dx 0.7.10，CLI 报告与仓库依赖 Dioxus 0.7.9 有补丁版本差异，随后成功生成上述已验收的包。Cargo 另提示已有 `getrandom` 工作区声明、`block` 的未来兼容性和 Android 目标的 `LOCAL_DATA_DIR_NAME` 未使用。

## 给下一位 Agent 的备注

接入新宿主时，在事件受理时登记选择。按写入前后的已知值核对实际写入次数，并保留 App 的待写队列与来源 URL 编辑之间的顺序。[会话维护入口](../../crates/rssr-app/src/pages/entries_page/session/README.md)
