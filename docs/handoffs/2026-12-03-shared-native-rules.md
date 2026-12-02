# 多端界面共享的主题预览、Reader 回执与卡片解析

- 日期：2026-12-03
- 作者 / Agent：Codex
- 分支：`codex/shared-native-rules`，沿用主 checkout
- 起点：`main` 的 `3cdf2cc8`
- 产品及设计文档 commit：`317cdb6f`，已核对 Git tree 为 `23c3824736b798460835b365746d221169fa2b9b`。本记录单独提交。
- 相关 tag / release：N/A
- 状态：`validated`

## 工作摘要

按维护者要求先核对现有代码、宿主契约与既有回归，再更新[多端分工](../design/native-ui-preparation.md#多端分工与三个共享规则2026-12-03)，随后提取三个规则。共享 Rust 持有决定，平台适配器提供输入并执行效果。此次交付仅涉及现有界面背后的实现。

## 影响范围

- 模块为 `rssr-app` 的 Theme、Settings、Reader 和 Entries。桌面、Android 和正式 Web 共用这些调用路径。
- 现有 Dioxus 组件继续持有响应式状态。视图、样式、手势、Penpot、数据库和 API 均无改动。

## 关键变更

- [主题预览](../../crates/rssr-app/src/theme/preview.rs)从草稿、已存设置及显式 CSS 计算外观，只复制最终采用的 CSS。空 CSS 可显式预览，输入中的无效字号使用已存值。当前页面取得预览所有权，旧页面更新或卸载、同值预览均不触发发布。
- [Reader 回执归属](../../crates/rssr-app/src/pages/reader_page/result_lifecycle.rs)复用现有文章 ID 和访问代次。session 在异步写入完成后取得决定，再发布结果。同一次访问按序处理后解除对应标记的门禁。离页后只向 Shell 转交状态与失败并重读，原有 App 任务仍持有该写入。
- [卡片引用](../../crates/rssr-app/src/pages/entries_page/groups/card_ref.rs)直接借用最新文章快照中的 Arc。下标失效时按 ID 回找，移除后返回空。目录继续严格核对原下标，因为它还用于计算页码。

## 验证与验收

### 自动化验证

在 macOS arm64、Rust 1.100.1 上执行。普通测试日志位于 `target/shared-native-validation/`。

| 命令或入口 | 结果 |
| --- | --- |
| 基线与候选分别运行 `cargo test -p rssr-app --locked` | 基线 app 单测 415 项通过，候选 419 项通过，各忽略 1 项。各自的集成测试均通过。 |
| `cargo test --workspace --locked` | 最终源码 1236 项通过，5 项按原标记忽略。计数排除了本地时区测试派生的子进程重复输出。 |
| `python3 scripts/check_settings_rule_boundary.py --target-dir target/shared-rule-check`、同目录的 `check_reader_rule_boundary.py` | Settings 20 项、Reader 38 项通过。两份 JSON 记录了实际依赖图和 rustc 参数，均无 Dioxus、web-sys、Wry 和 Tao。 |
| 直接以 `rustc --edition=2024 --test --deny=warnings` 编译 `groups/card_ref.rs` | 仅显式链接 Settings 检查构建出的 `rssr_domain`，1 项通过，覆盖正常命中、重排、越界和已移除。完整命令在 `target/shared-native-validation/card-command.txt`。 |
| `cargo fmt --all --check`、`git diff --cached --check`、`cargo clippy --workspace --all-targets --locked -- -D warnings` | 通过。Cargo 另有工作区清单 `getrandom` 提示和依赖 `block` 的未来兼容提示。 |
| `cargo check -p rssr-app --target wasm32-unknown-unknown --locked`、`cargo check -p rssr-app --target aarch64-linux-android --locked` | 均通过。Android 使用本机 NDK 30.0.16248370、API 34，infra 有既存未用常量提示。 |
| `RSSR_BUILD_ID=tree-23c3824736b7 bash scripts/run_server_web_regression.sh --suite acceptance --port 18372 --chrome-bin '/Applications/Google Chrome.app/Contents/MacOS/Google Chrome' --log-dir target/shared-native-web-final` | 正式 Web 26 个短场景全部通过，含主题预览与显式保存、草稿恢复、写入结果未知后重读。3 个长场景按默认配置跳过。报告为 `target/shared-native-web-final/assertions.json`。 |
| `RSSR_BUILD_ID=tree-23c3824736b7 dx build --platform web --package rssr-app --locked --release --debug-symbols false` 后执行 `node scripts/browser/rssr_reader_host_acceptance.cjs` | Chrome 158.0.8127.91，1280 与 390 像素视口各 4 组通过，覆盖页面卸载、快捷键、已读与收藏的在途门禁、读取恢复。页面异常与意外控制台错误均为零。记录在 `target/shared-native-reader-release/acceptance.json`。 |

首次正式 Web 验收期间开发构建取到两个不同的工作区指纹。报告记录页面为 `dev-3cdf2cc8868f-dirty-9de580f15abc`，服务为 `dev-3cdf2cc8868f-dirty-cf79eb0bb541`。固定最终源码 tree，在两个构建中使用同一 `RSSR_BUILD_ID` 后重新验收。Reader 专项的首次 debug 包运行因 Dioxus 热重载 WebSocket 404 触发控制台断言。上表记录了使用 release 页面和同标识服务后的完整专项结果。两次诊断的原始报告分别保留在 `target/shared-native-web/assertions.json` 和 `target/shared-native-reader-final/acceptance.json`。

### 合并前复审与三个 Web 长场景

复审基线为 `main` 的 `3cdf2cc8`，候选为 `86651500`。逐处对照替换前后的生产调用、Signal 读写时机、异步写入归属与测试。主题预览保留空 CSS、同值去重和离页撤销。Reader 在写入完成后检查访问身份，页面状态的借用在发布回执前释放。列表卡片按 ID 回找，依赖下标计算页码的目录继续严格匹配。复审未发现需要修改的代码。

复跑 `cargo test -p rssr-app --locked`、`cargo fmt --all --check` 和 `git diff --check origin/main...HEAD` 均通过。app 单测 419 项通过，1 项标记忽略，四组集成测试分别为 38、20、7、5 项通过。

复用前述 26 项短场景的同一组页面和服务产物，核对两端嵌入的 `tree-23c3824736b7`。使用独立 Chrome 158.0.8127.91 会话、端口 18373 和隔离资料库，运行 `scripts/browser/rssr_server_acceptance.mjs --long --only malformed-poll-backoff,slow-departure-lands-late,background-tab-time-limit`。

| 场景 | 实测结果 |
| --- | --- |
| `malformed-poll-backoff` | 33 秒，通过。轮询收到无法解析的状态后按退避策略累计请求 6 次，最终显示结果未知。 |
| `slow-departure-lands-late` | 37 秒，通过。离开设置页的导航延迟期间继续编辑，重新登录后恢复最后一次编辑的主题和启动页。 |
| `background-tab-time-limit` | 38 秒，通过。文章在后台标签页超过 30 秒后提示已读写入结果未知，写请求仅发出一次。 |

本次结果位于 `target/shared-native-web-long-86651500/assertions.json`。逐项比对两份报告，3 项长场景恰好覆盖首轮跳过的 3 项，合计 29 个不同场景通过。

### PR #77 首轮 CI 的夹具日期修正

首次远端 CI 的 `reading-workspace` 在 `preferencesRecoveredAfterArticleWrites` 等待可见卡片时超时。测试主动拦截初次偏好读取，页面因此采用默认的 3 个月归档期限。夹具中最新文章发布于 2026-09-02，运行时 72 篇均已归档。CI 失败页和本地修正前的复现页都明确显示“已归档 72 篇文章”。[失败任务及产物](https://github.com/Develata/RSS-Reader/actions/runs/46933408782/job/143649453233)

复用小视口初始化测试已有的“昨天发表”夹具处理，仅在需要偏好读取失败的场景启用，普通目录测试继续使用固定日期。在同一产品构建上，本地修正前等待首张卡片超时，修正后单条与批量写入两条路径均通过。分页从默认值恢复到 8 条、未读筛选保留、文章消失和零偏好写入断言全部保留。`node scripts/browser/rssr_workspace_acceptance.cjs` 全量 18 组通过，页面异常为零。复现和复验位于 `target/pr77-ci/recovery-baseline/` 及 `target/pr77-ci/workspace-fixed/run.log`。

### 手工验收

本批没有运行原生 GUI 或人工视觉验收。浏览器回执按实际包和场景记在本节前的自动化验证中。

## 结果

这三个生产入口已使用共享 Rust 规则。交付范围止于规则和装配，渲染器选型和新原生视图仍是后续工作。

## 风险与后续事项

Windows、macOS、Linux 和 Android 的实际宿主交互，以及未来 iOS 宿主，均需独立验收。新宿主还要验证阅读位置、文本选择、输入法与无障碍。

## 给下一位 Agent 的备注

实现新视图前先知会维护者，然后依次更新 Penpot、文稿和代码。规则的直接测试与页面集成测试可作为新宿主的行为对照。
