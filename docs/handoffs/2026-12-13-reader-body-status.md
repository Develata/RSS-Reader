# 第 4 项 · 阅读器正文和状态消息共享

- 日期　2026-12-13（新加坡）
- 作者　Codex
- 分支　`codex/reader-body-status`
- 代码 HEAD　`bc4f9e305ff5abe6a7561ccaaf0e7e5e261992c7`
- 相关提交　`4673db66` 设计文稿 → `928ef727` 对照用例 → `b5d0a17c` 共享库和调用方 → `bc4f9e30` 宿主底栏与加载错误断言。本文与[实测摘要](../testing/evidence/2026-12-13-reader-body-status.json)由后续文档提交承载。
- tag / release　无
- 状态　`validated`，限本地已测范围

## 工作摘要

从已合入 #83、#84 的 `origin/main@9cb28cc3e192769e950a8b9516ff87fe902bd7ec` 新建隔离 worktree。先以原有用例和主线构建记录基线，再按文稿、验收、实现的顺序推进。现有应用和独立 Cargo 程序均已调用同一组阅读器规则。正文内容、提示文字、工具栏交互和视觉设计沿用主线，未改 Penpot。

## 影响范围与关键变更

- [第 4 项](../design/native-shared-logic-inventory.md)和[渲染边界](../design/reader-rendering-boundary.md)记录输入、优先级、依赖和宿主职责。
- [正文选择](../../crates/rssr-presentation/src/reader/body.rs)沿用 `rssr_infra::html` 的识别与清洗。显式 HTML 优先，其次依次尝试像 HTML 的文本与摘要，最后移动原文本或摘要。只在装配加载回执时选择一次。未另建 HTML 处理器。
- [消息规则](../../crates/rssr-presentation/src/reader.rs)借用当前状态和可选加载错误。加载错误优先，返回文字、语气、播报内容、是否可见和是否显示正文。消息借用现有字符串，宿主继续持有页面状态。
- [runtime](../../crates/rssr-presentation/src/commands/runtime/reader.rs) 和 [facade](../../crates/rssr-app/src/pages/reader_page/facade.rs) 接入公开函数。[页面](../../crates/rssr-app/src/pages/reader_page/mod.rs)保留绘制、底栏、焦点和常驻播报区。异步请求、访问身份、回执分派和全局通知仍由宿主管理。未改数据库、HTTP API 或工作流。

## 验证与验收

### 基线和独立调用

1. 主线先跑 `cargo test --locked -p rssr-app --bin rssr-app -- reader failure_classes`（61 项）、同命令过滤 `characterization`（2 项）、`python3 scripts/check_rule_boundary.py reader --target-dir target`（38 项）和原有正式 Web 阅读器验收（8 组），均通过。保留原构建，在改产品前先用[新增对照](../../scripts/browser/reader_presentation_scenarios.cjs)回放主线。
2. 工作区外的 `../reader-client-bc4f9e30` 以 `rssr-presentation` 为唯一直接依赖。分别运行 `cargo run --offline --locked` 和追加 `--features reader-html`，验证目录定位、普通与空白消息、错误、未知结果、加载优先级，以及启用特性后的六种正文和相对图片地址。两次 `cargo tree --edges normal` 均无 Dioxus、WebView 和 App，默认配置也无 infra、SQLite、reqwest 或 Tokio。
3. 使用正文的外部 Cargo 根需要沿用仓库的两项补丁，保留 HTML 解析预算支持。原生 `reader-html` 会编译 infra 的存储及网络依赖，选择函数本身不执行 I/O。[公开接口用例](../../crates/rssr-presentation/tests/reader.rs)可用 `cargo test --locked -p rssr-presentation --features reader-html --test reader` 复验。

以下为上述独立工程的依赖配置，工程与仓库目录同级。

```toml
[features]
reader-html = ["rssr-presentation/reader-html"]

[dependencies]
rssr-presentation = { path = "../RSS-Reader/crates/rssr-presentation" }

[patch.crates-io]
url = { path = "../RSS-Reader/vendor/url" }
html5ever = { path = "../RSS-Reader/vendor/html5ever" }
```

### 三项对照实测

正式 Web 运行 `node scripts/browser/rssr_reader_host_acceptance.cjs`，用各版的 `RSSR_WEB_BIN`、`RSSR_FIXTURE_BIN`、`PUBLIC_DIR` 和独立 `ARTIFACT_DIR`。Node 22.24.0、Playwright 1.64.1、Chrome 158.0.8127.109。主线和候选均使用正式 release Web 资源配同版 debug 服务器，1280 和 390 两个宽度的 8 组原有检查及新增 `presentation` 完整相同。候选又以 release 服务器通过，新增记录也相同。新增正文与消息用例宽 1280。

macOS 27.2.1 arm64 运行两版真实 `rssr-app` debug 可执行文件，使用相同的 72 号文章夹具，每例单独 HOME 和 SQLite 资料库。脚本核对 PID、窗口、二进制摘要及进程打开的库路径，操作 WKWebView 窗口并读回数据库。未操作日用实例。

| 同篇输入 | Web 与 macOS 两版实测内容 |
| --- | --- |
| 有事件属性和脚本的 HTML，同时有文本和摘要 | 正文 **甲**，Web 仅余 `<p>正文 <strong>甲</strong></p>` |
| HTML 仅有脚本，正文文本内有行内标签 | 第一行 `纯文本 <b>字面</b>`，第二行“第二行”，Web 的 `pre` 内无子元素 |
| 只有普通摘要 | 摘要回退 |
| 有普通文本和 HTML 摘要 | 摘要 *乙*，保留 `em` |
| 文本显式为空串且有普通摘要 | 空白 |
| 三个字段均缺失 | 暂无正文 |

原生窗口去掉标题栏与边缘后，每张比较 4,514,080 个像素。五种正文及收藏后的画面 RGB 相同。空串组有 14,856 个像素不同，最大通道差 2/255，两版正文均空白。收藏写入失败时两张完整窗口 PNG 的 SHA-256 相同。

**消息归属。** Web 验证同一 `role=status` 持续挂载，`aria-live=polite`、`aria-atomic=true`。普通“已收藏当前文章。”进入辅助技术可读内容，样式为 `sr-only`。macOS 窗口可访问文本也能读到该消息，重开后仍已收藏且无旧提示。以下故障均经过真实页面。

- Web 收藏取消已落库后，拦截一次成功回包并破坏 JSON。页面可见“更改收藏状态：与服务器的连接中断，这次操作的结果未知，请刷新查看”，正文保留。服务端独立读回未收藏，仅发一次写入。
- Web 读取不存在的文章显示“文章不存在”并隐藏正文、翻页与底栏。另在重读时注入一次 503，错误可见，原文保留，后续恢复成功。
- macOS 仅在隔离库用触发器中止收藏写入。可见“更改收藏状态失败：数据已被其他操作修改，请重新读取后再试”，仍能阅读“正文 甲”，开关与数据库均为未收藏。

此外，对两版各启动一个新的隔离进程，仅监听该 PID 的 macOS 辅助功能通知。先正常收藏，再由隔离库触发器拒绝取消。两版各收到两次 `AXAnnouncementRequested`，一次成功、一次失败，均来自 `AXApplicationStatus`，`AXARIALive=polite`、`AXARIAAtomic=true`，优先级 10。文字取自当次通知来源节点。初探只统计 `AXLiveRegionChanged` 漏报，检查原始事件后改按实际的播报请求核对两版。全程未启用或更改系统读屏配置。

**离开再开。** 两端均走 72 → 71 → 72，使用不同的延迟点来区分旧访问和新访问。

- Web 暂扣已落库的收藏回包。用原代次重放图片激活到真实 DOM 桥接，旧激活未开图，新激活能开图。新访问取消收藏后才释放旧回包。旧成功提示归全局，新页面仍播报取消收藏，重读、开关与独立读回均为未收藏。
- macOS 本地 HTTP 服务延迟 WebKit 和原生本地化的旧图请求。另一个测试连接写入新正文与指纹，并持写锁延迟收藏。两版重开时都先读到“重开后的正文”和未收藏。解锁并放行图片后，旧收藏通知归全局，当前开关经重读与库中已收藏一致。两份旧图响应均由服务端发出，未弹图，最终独立读回仍为 `fixture-new` 和新正文。未对每个客户端内部下载阶段作推断。

### 本地 CI

以下均针对代码候选。各组口径有重叠，分别计数。

| 环境与命令 | 结果 |
| --- | --- |
| macOS，Rust 1.100.1，`cargo fmt --all --check`、`cargo clippy --workspace --all-targets --locked -- -D warnings`、`cargo test --workspace --locked` | 通过。工作区 1,394 项通过，6 项忽略，未重复计算时区测试的子进程 |
| `python3 scripts/check_rule_boundary.py entries entries_state feeds settings reader --target-dir target` | 175 项通过、1 项忽略。Reader 38 项，包含迁入共享库的 8 项正文测试 |
| Ubuntu 24.04 arm64，`bash scripts/run_ci_local_container.sh --no-host-network --cmd …` | 8 个包逐包 Clippy 与测试、5 组独立规则、CLI 帮助、目录示例和 deb 元数据通过 |
| `cargo clippy` 的四种 Wasm 配置、`dx bundle --platform web`、`bash scripts/run_wasm_contract_harness.sh` | 正式和演示应用、infra 两组配置通过。浏览器 14 组共 116 项通过，含 Reader HTML 9 项 |
| 正式 Web 的 10 组阅读验收及 `bash scripts/run_server_web_regression.sh --release` 各套件 | 全部通过。默认主题 412、紫晶 197、主题矩阵 3、订阅 3。`--suite acceptance --long` 30 个场景、142 项检查通过 |
| `bash scripts/test_pages.sh`、`actionlint`、Node 测试、构建标识、打包工具与 `scripts/release-ui/tests/acceptance.py` | 通过。Pages 本地 2 个真实来源、6 篇文章，含深链和重载重置。发布工具 27 项脚本验收通过，另通过 Windows MSVC 目标交叉 Clippy |
| Android API 34、NDK 27.3.13750724、JDK 21、Dioxus CLI 0.7.9 | `cargo check --locked -p rssr-app -p rssr-cli --target aarch64-linux-android`、`dx bundle --platform android`、`assembleDebug`、APK 结构和元数据通过。版本 9.87.65 是 CI 测试值 |

保留两类重试记录。默认主题前两次分别在已完成 146、149 项后等候图片查看器的 `Input.dispatchTouchEvent` 超时。主线与候选在同一 Chrome 上串行跑完 412 项，未修改产品、用例或超时阈值，原因未定。Pages 首轮经符号链接启动 Chrome 时等待 `Runtime.enable` 失败，改为直接执行同一浏览器后以原产物通过。

### 手工验收与未覆盖范围

macOS 为真实宿主的脚本操作、截图与系统播报请求核对。未真人听读 VoiceOver 等读屏输出。结果未知实测覆盖独立 Rust 与正式 Web，未在 macOS 本地存储路径制造该结果。未跑 Windows、Linux 原生窗口、Android 或 iOS 交互，未接入 Swift 或 Kotlin 调用者。

## 结果、风险与后续事项

本批完成第 4 项的正文和状态消息部分。快捷键派发、导航目标、资源调度仍留在现有宿主。仅本地提交，未推送、合并、发布或调整仓库设置。

[草稿 #85](https://github.com/Develata/RSS-Reader/pull/85) 复核时仍开放，远端 `e605263ef1a8f17f1ee10b7fb02551263d3d4cc7`。共同修改 `reader_page/facade.rs`、`reader_page/mod.rs`、`ui/runtime/failure_classes.rs` 和 `scripts/browser/rssr_reader_host_acceptance.cjs`。保留宿主底栏判断后，`git merge-tree --write-tree bc4f9e30 e605263e` 无文本冲突。未实际合并或验收组合版本。主检出的在途改动和 #85 的分支、工作树均保留。

## 给下一位 Agent 的备注

- 先查[实测摘要](../testing/evidence/2026-12-13-reader-body-status.json)中的构建 SHA-256、实际文案、通知和读回结果。本地明细以此 worktree 的 `target/reader-baseline/` 为根。Web 见 `{base,candidate}/comparison/acceptance.json`、`ci/workspace/reader_host/` 和 `ci/serial/`。
- macOS 两版截图见 `{base,candidate}/verified/` 和 `failure/fault/failure.png`，播报见各自的 `announcement/live.jsonl`。旧图与写锁见 `base/race-2/results.json`、`candidate/race/results.json`。原始测试库、浏览器目录与本机脚本只留本地。
- 若 #85 先合入，重核上述四处及新基线，优先复跑阅读器宿主、底栏和离页重开场景。普通提示仍须有辅助技术播报请求。
