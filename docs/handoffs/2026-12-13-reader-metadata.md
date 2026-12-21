# 第 4 项续接 · 文章信息与图片查看

- 日期　2026-12-13（新加坡）
- 作者　Codex
- 分支　`codex/reader-body-status`
- 代码 HEAD　`78ad027e45986ab9cf4e2f55e3be9c7f31cfec87`
- 相关提交　`4cbca40b` 文稿、`3eabb5d4` 正式 Web 用例、`43358d69` 共享库与独立测试、`78ad027e` 应用接入。后续提交仅补交接、索引及[结构化实测](../testing/evidence/2026-12-13-reader-metadata.json)。
- tag / release　无
- 状态　`validated`，限下列本地已执行项。原生实窗仍受锁屏阻塞。

## 工作摘要

延续[正文与消息](./2026-12-13-reader-body-status.md)和[动作与访问](./2026-12-13-reader-actions.md)，从上批文档 HEAD `0a2f1295` 接续，上一批代码基线为 `d488d725ca368bd7be4bb71202214c5be6fd7c56`。本批沿用从 `origin/main@9cb28cc3e192769e950a8b9516ff87fe902bd7ec` 开出的隔离工作树。原始主线工作树已有改动和未跟踪目录，均保留。

## 影响范围

共享 Rust 库和 Dioxus 阅读器，覆盖原生宿主与两种 Web 构建。保持 UI、文案、交互、Penpot、命令记录、存储、工作流和网络接口不变。第 4 项本批只移动同步判断。实际窗口、异步工作、通知和资源获取仍归原宿主及后端。

## 关键变更

- [ReaderMetadata](../../crates/rssr-presentation/src/reader/metadata.rs)提供加载占位和快照呈现。来源由业务层先用订阅 URL 补齐空标题，阅读器只对缺失来源回退。作者仅在全空白或缺失时隐藏。本地时间由宿主格式化。
- [加载命令](../../crates/rssr-presentation/src/commands/runtime/reader.rs)先把文章 URL 借给原 HTML 清洗器，再将其移给共享规则。HTTP(S) 原文链接复用已解析的字符串。保持原回执字段，页面将文章信息作为一组保存和重置。
- [图片查看状态](../../crates/rssr-presentation/src/reader/image.rs)只接收就绪正文、当前代次和非空白地址。WebView 将代次按文本传输并在[适配器](../../crates/rssr-app/src/pages/reader_page/webview/image_activation.rs)解析为 `u64`。图片实际地址和替代文字由宿主选择。关闭时只消费一次返回操作。
- 默认特性直接使用 domain 已依赖的 `url`，去除 Cargo 树中重复边标记后，两版普通依赖的包名和版本集合一致，含根包均为 59 个。没有改动锁文件。正文清洗仍需 `reader-html`，详见[渲染边界](../design/reader-rendering-boundary.md)。

## 验证与验收

### 基线与正式 Web 对照

先运行 `cargo test --locked -p rssr-app --bin rssr-app -- reader failure_classes characterization`、`cargo test --locked -p rssr-presentation --features reader-html -- reader`、`python3 scripts/check_rule_boundary.py reader --target-dir target` 和原有阅读器 Web 验收。Reader 独立规则从 41 项增至 45 项。应用筛选用例从 52 项变为 51 项，两项图片规则迁入共享库，应用增加一项切文重置测试。两版命令记录均通过，未重录期望值。

文稿提交后，[新增用例](../../scripts/browser/reader_metadata_scenarios.cjs)先在上批构建通过，再修改产品代码。使用 Chrome 158.0.8127.109、Playwright 1.64.1、Node 22.24.0，执行 `node scripts/browser/rssr_reader_host_acceptance.cjs`。两套正式同源 release 前后端分别使用各自的 SQLite 夹具。扩展用例下的 `checks`、`metadata`、`navigation`、`presentation` 均逐项相同。

| 文章与操作 | 1280 × 844 和 390 × 844 实测 |
| --- | --- |
| 72 号文章 | 标题含字面标签和首尾空格，作者保留两侧空格。来源 Alpha，发布时间 2026-09-02 20:00 UTC+08:00。HTTPS 原文保留查询和片段 |
| 72 号文章打开并关闭图片 | 查看器使用页面已选的图片地址，替代文字为“示意图 & 说明”。关闭后焦点回到正文图片 |
| 71 号文章 | 空白订阅标题显示订阅 URL。空白作者隐藏，缺少时间显示“未知发布时间”，`mailto` 不出现原文入口 |
| 70 号文章 | 订阅已删除但文章保留，API 中来源为 `null`，页面显示“未知来源”。作者、原文入口均不出现 |
| 69 号文章打开 HTTP 原文 | 点击本机夹具链接，新页面地址正确、`opener` 为空、`referrer` 为空。关闭后原页仍为 69 号 |
| 72 → 71 → 72 | 旧代次通过生产事件桥重放后不弹图，新激活可以打开。延迟交付的旧收藏响应归全局，新访问取消收藏并独立读回未收藏 |

正文与消息的专用用例固定 1280 宽，另在临时副本中将该组视口设为 390 宽。两版均补跑，六种正文、四种消息与重开记录在四份报告中一致。普通状态进入 `role=status` 和 `aria-live=polite`，错误与结果未知保持可见。实际语音未验。

原始脚本和扩展脚本在同一基线上各跑一次，1280 宽下 70 条不触发导航的按键记录的初始 `positionY` 分别为 100 和 0。其余字段相同，未更改按键用例。导航键的采集与返回位置断言均通过。

### 独立调用和复制对照

- 外部工程 `../reader-client-78ad027e` 只直接依赖 `rssr-presentation`。`cargo run --offline --locked` 及追加 `--features reader-html` 均通过，`cargo clippy --offline --locked --all-features -- -D warnings` 通过。默认配置未链接 GUI、infra、SQLite、reqwest 或 Tokio。启用正文时还核对相对图片地址与原文共用同一来源 URL。
- 使用上批原始 `image_viewer_state.rs` 和本批生产库，在同一个 Rust 程序中分别复制打开的查看状态 100 次。源字符串长 1,048,598 字节，每次都核对地址内容和替代文本。旧版 100 次均分配独立的源字符串，新版 100 次均复用原指针。该测量只覆盖状态复制，不涵盖 WebView 传输、绘制、解码、整体耗时和总内存。

### 本地 CI

| 检查 | 结果 |
| --- | --- |
| macOS arm64、Rust 1.100.1，`cargo fmt --all --check`、`cargo clippy --workspace --all-targets --locked -- -D warnings` | 通过 |
| 工作区与独立规则 | 将 `TMPDIR` 指向临时 APFS 卷后，`RUST_TEST_THREADS=2 cargo test --workspace --locked --no-fail-fast` 通过 1,408 项、忽略 6 项，未重复计算时区子进程。`python3 scripts/check_rule_boundary.py entries entries_state feeds settings reader --target-dir target` 通过 182 项、忽略 1 项，含 Reader 45 项 |
| Ubuntu 24.04 arm64，`bash scripts/run_ci_local_container.sh --no-host-network --cmd …` | 八个包逐包 Clippy 和测试、五组规则、目录示例、CLI 与 deb 检查通过 |
| Node 24 工具测试、actionlint 1.7.12、独立 Wasm runner 和打包脚本、release-ui | Node 17 项、runner 10 项、Python 8 + 4 + 1 项、release-ui 验收 27 项通过 |
| 四组 Wasm Clippy、`dx bundle --platform web`、`bash scripts/run_wasm_contract_harness.sh`、`bash scripts/test_pages.sh` | 14 组 116 项通过。正式前端不含 SQLite。Pages 本地 2 个真实来源、6 篇文章，重载重置通过 |
| 正式 Web 阅读工作区与 `bash scripts/run_server_web_regression.sh --release` | 阅读工作区 10 组通过。默认主题 412、紫晶 197、主题矩阵 3、订阅 3 项通过。`--suite acceptance --long` 30 场景 142 项全部通过 |
| Android API 34、NDK 27.3.13750724、JDK 21、Dioxus CLI 0.7.9 | App 和 CLI 的 arm64 检查、`dx bundle`、`assembleDebug`、APK 结构与元数据通过。9.87.65 为测试版本 |

### macOS 备份用例的环境差异

- 默认临时目录首次运行时，`test_backup_process` 三项在准备约 64 MiB 数据时遇到 `padding: Interrupted`。单线程重跑该组 4/4 通过。第二轮工作区中 CLI 也为 4/4，随后 `test_library_backup` 的三项在 `seed entries` 阶段触发数据库时限，单跑仍为 16 通过、3 失败。两处中断都在实际备份前。
- 另在普通 `/private/tmp` 子目录内单线程复查，CLI 仍出现三次中断。隔离卷上的全量测试结束后，手动停止这轮重复的 Cargo 进程，退出码 143。该轮没有完整结果。
- 为区分测试环境，先后用两个新建的临时 APFS 映像提供 `TMPDIR`。第一轮用相同测试二进制单跑，库备份 19/19，CLI 4/4。第二轮用新映像跑完整工作区，结果见上表。未改备份代码、数据量或超时，两个测试映像均已卸载并移除。现有证据无法确定默认目录中断的根因。
- 复核入口在 `target/reader-metadata/ci/` 下的 `mac.log`、`backup.log`、`mac-repeat.log`、`library-backup.log`、`mac-serial.log`、`apfs-probe.log` 和 `apfs-workspace.log`。

### 与草稿 #85 的组合预检

开工和收尾时均确认草稿 [#85](https://github.com/Develata/RSS-Reader/pull/85) 仍开放，HEAD 为 `e605263ef1a8f17f1ee10b7fb02551263d3d4cc7`。远端合并候选为 `7c2dc3498ca41c8043ca9bcf7e69b0529253cd9d`。本地分支与草稿相对主线重叠 7 个文件，包括阅读页、WebView、命令失败测试、宿主验收及设计文稿。`git merge-tree --write-tree 78ad027e e605263e` 无文本冲突。临时导出树 `93d148a41f15e510b60bb3a7b18325e3f34c414a` 以 `preview-93d148a41f15` 构建前端、服务端和夹具。16 组检查通过，文章信息、正文消息及导航记录与单独候选相同。该预检只覆盖正式 Web，不更新 Android 实机证据。未实际合并，未推送、发布或修改 PR。

### 原生与人工

macOS 27.2.1 arm64 两版真实调试程序分别使用独立 HOME 和 72 篇文章的测试库。按 PID 检查可执行文件和唯一打开的 `library.sqlite3`，独立读回 70–72 号文章的作者、时间和原文地址，以及订阅标题与删除状态。两版数据一致。桌面状态为 `screen_locked`，未操作窗口、未验真实外部打开和听读。未覆盖 Windows / Linux 原生窗口、移动端交互、物理键盘、输入法或 Swift / Kotlin 宿主。

## 结果

本批同步规则已由应用和独立程序调用，正式 Web 对照通过。本次交付限本地验收，仍缺原生交互及实际播报证据。

## 风险与后续事项

桌面解锁后先补上批 64 和 7 号文章的导航、标记与读回，再用本批资料库核对 72、71、70 号文章的标题、作者、来源及原文可用性。重建本地图片夹具后再复验开图、关闭回焦、离开重开、迟到回执和读屏播报。夹具的临时 HTTP 端口随服务器退出而失效。保留宿主交互的验收边界。

## 给下一位 Agent 的备注

实测摘要见[结构化证据](../testing/evidence/2026-12-13-reader-metadata.json)。本地原始材料在本工作树 `target/reader-metadata/`。原始与扩展基线在 `baseline/{original,extended}/`，正式候选在 `ci/workspace/reader_host/`，窄屏补验在 `narrow/`，组合版在 `preview/target/test/`。复制对照保留 `image_probe.rs`、`image-copies.json` 和 `ci/probe.sh`，原生隔离启动核对见 `isolated-launch.py`。各构建哈希与当前候选一一对应。
