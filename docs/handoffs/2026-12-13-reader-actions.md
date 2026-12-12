# 第 4 项续接 · 阅读动作与访问归属

- 日期　2026-12-13（新加坡）
- 作者　Codex
- 分支　`codex/reader-body-status`
- 代码 HEAD　`d488d725ca368bd7be4bb71202214c5be6fd7c56`
- 相关提交　`6b1b2275` 文稿、`9fc8422f` 真实导航对照、`68cacd55` 默认特性下的共享规则、`d488d725` 应用接入和快照优化。后续提交仅记录交接、[实测摘要](../testing/evidence/2026-12-13-reader-actions.json)及文档索引。
- tag / release　无
- 状态　`validated`，限本地已执行项。macOS 窗口操作受锁屏阻塞。

## 工作摘要

延续[正文和消息](./2026-12-13-reader-body-status.md)的隔离工作树，基线为上批代码 `bc4f9e305ff5abe6a7561ccaaf0e7e5e261992c7`，接手时文档 HEAD 为 `be874b25`。开工和收尾均核对 `origin/main@9cb28cc3e192769e950a8b9516ff87fe902bd7ec` 与 [#85](https://github.com/Develata/RSS-Reader/pull/85)。草稿仍开放，远端为 `e605263ef1a8f17f1ee10b7fb02551263d3d4cc7`。主检出已有的改动及 #85 相关分支和工作树均保留。

## 影响范围与关键变更

- [动作](../../crates/rssr-presentation/src/reader/actions.rs)提供按钮和快捷键共用的动作、按键表、标记类型和四个导航目标。沿用 domain 的 `EntryNavigation`。同订阅和未读目标分别查找，缺失时不会互相替代。
- [访问](../../crates/rssr-presentation/src/reader/visit.rs)选择加载阶段、重读计划、标记反值和图片本地化时机。访问由文章 ID 和加载代次共同标识。重读另核对读请求代次。旧写入归全局，不能解锁新访问的标记。
- [页面](../../crates/rssr-app/src/pages/reader_page/mod.rs)借用渲染当下的状态。[底栏与快捷键](../../crates/rssr-app/src/pages/reader_page/shortcuts.rs)携带会话与导航句柄，实际事件到达时重新读取状态。按键来源仍传给命令，保留原有反馈。宿主继续管理路由、输入过滤、焦点、通知及异步任务。界面、文案、Penpot、协议、数据库和工作流未改。
- 默认特性即可调用以上规则。正文清洗仍需 `reader-html` 和仓库的两项 Cargo 补丁，见[渲染边界](../design/reader-rendering-boundary.md)。

## 验证与验收

### 对照与独立 Rust 调用

先跑上批的 `cargo test --locked -p rssr-app --bin rssr-app -- reader failure_classes characterization`（55 项）、共享库 Reader 用例、`python3 scripts/check_rule_boundary.py reader --target-dir target`（38 项）及正式 Web 原有 8 组检查。文稿提交后，[新增导航用例](../../scripts/browser/reader_navigation_scenarios.cjs)先在上批构建上跑通，随后改产品代码。

- `cargo test --locked -p rssr-presentation --test reader_actions` 的 [6 项用例](../../crates/rssr-presentation/tests/reader_actions.rs)覆盖 16 种邻居组合、按键与输入法排除、标记等待、重读和离页回执。原有 3 项快捷键测试随生产定义迁入共享库。
- 独立 Cargo 工程 `../reader-client-d488d725` 只直接依赖 `rssr-presentation`。`cargo run --offline --locked` 及追加 `--features reader-html` 均通过，另通过全特性 Clippy。普通依赖树均无 GUI，默认配置也没有 infra、SQLite、reqwest 和 Tokio。
- `node scripts/browser/rssr_reader_host_acceptance.cjs` 使用正式同源服务器、各自的前端与 SQLite 夹具。Node 22.24.0、Playwright 1.64.1、Chrome 158.0.8127.109。基线用 debug 服务器，候选用 release 服务器，前端都是 release。两版 `checks`、`navigation`、`presentation` 三组记录逐项相同，含六组正文、四种消息、旧图片激活与迟到标记回执。
- 原脚本在 1280 × 844 检查正文、消息和重开同篇。另在临时副本中只将这组用例的视口改为 390 × 844，用相同的两套正式构建单独补跑。四份呈现记录逐项一致。图片操作通过生产事件桥重放旧代次，收藏用例延迟真实写入的响应。

| 正式 Web 操作 | 1280 和 390 宽度的实测结果 |
| --- | --- |
| 72 号文章的正文 | HTML 保留加粗，纯文本保留字面标签和换行。纯文本摘要显示“摘要回退”，HTML 摘要保留强调。显式空串保持空白，正文和摘要都缺失才显示“暂无正文” |
| 72 号文章的收藏提示和访问不存在的文章 | “已收藏当前文章。”只进入辅助技术公告。服务器已写入但响应无法解析时，页面提示连接中断、结果未知并请刷新。访问 999999 号时可见“文章不存在”。本次核对公告区域，未听读 |
| 64 号文章同订阅前后篇 | 70、58 |
| 64 号文章上一未读、下一未读 | 65、63。K / J 及左右方向键与按钮一致 |
| 7 号文章有同订阅下一篇，无下一未读 | 未读按钮禁用。J 和右方向键均保持在 7，访问代次不变。M 标为已读、按钮恢复未读，分别核对文案和服务端读回。同订阅按钮仍到 1 |
| 72 → 71 → 72 后才释放旧回包 | 旧图片激活未弹图，新激活可开图。已完成的旧收藏通知归全局，新访问的取消收藏保持有效，独立读回未收藏 |

### 页面状态复制

仅在两份临时导出源码中给页面状态增加计数字段，记录进入组件到构造 `rsx!` 之前的 `ReaderPageState::clone` 调用数。正式 Web 分别采样加载 64、收藏、F 取消、J 到 63、返回 64 这五次完成后的渲染。五个样本均由 5 次降为 0 次。旧版一次读取快照，另有四次为按钮复制。原有正文已经由 `Arc<str>` 共享。没有据此推算总内存、帧率或时间收益。

首次构建第二份计数副本时复用了旧依赖，编译提示缺少新的共享导出。核对临时源文件后强制重新编译相关库，两版计数产物均检测到探针。正式候选及最后一次原样重建均无探针，实际加载的 Wasm 字节相同。

### 本地 CI

| 命令与平台 | 结果 |
| --- | --- |
| macOS arm64、Rust 1.100.1，`cargo fmt --all --check`、`cargo clippy --workspace --all-targets --locked -- -D warnings` | 通过 |
| `RUST_TEST_THREADS=2 cargo test --workspace --locked` | 1,400 项通过，6 项忽略，不重复计算时区子进程 |
| `python3 scripts/check_rule_boundary.py entries entries_state feeds settings reader --target-dir target` | 178 项通过、1 项忽略，Reader 41 项通过 |
| Ubuntu 24.04 arm64，`bash scripts/run_ci_local_container.sh --no-host-network --cmd …` | 8 个包逐包 Clippy 和测试、5 组规则、目录示例、CLI 帮助与 deb 检查通过 |
| Wasm 四种 Clippy 配置、`dx bundle --platform web`、`bash scripts/run_wasm_contract_harness.sh`、`bash scripts/test_pages.sh` | 14 组 116 项通过。正式前端依赖树排除 SQLite。Pages 本地 2 个真实来源、6 篇文章，重载重置通过 |
| 正式 Web 阅读工作区和 `bash scripts/run_server_web_regression.sh --release` | 阅读 10 组通过。默认主题 412、紫晶 197、主题矩阵 3、订阅 3 项通过。服务器 `--suite acceptance --long` 30 场景、142 项检查通过 |
| Android API 34、NDK 27.3.13750724、JDK 21、Dioxus CLI 0.7.9 | App 与 CLI 的 arm64 检查、`dx bundle`、`assembleDebug`、APK 结构和元数据通过。9.87.65 为测试版本 |

保留初次失败。macOS 的 `test_backup_process` 首轮有三项在生成约 64 MiB 夹具时返回 `padding: Interrupted`，单线程单独复跑仍有一项中断。减少并发后整个工作区通过，包含备份测试 4 项。未改备份代码、断言或超时。中断根因未确定。

### #85 组合预检

双方共改六处，含阅读页 `facade.rs`、`mod.rs`、`failure_classes.rs`、阅读器宿主验收脚本及两份设计文稿。`git merge-tree --write-tree d488d725 e605263e` 无文本冲突。临时导出树 `5d696ee89ce24e0a7efebcef8f2c9bc8363da903`，以 `preview-5d696ee89ce2` 构建正式前端、服务器与夹具。组合版本的 16 组阅读器检查通过，包含两种宽度下的工具栏轻点、滚动、焦点与正文操作。导航和正文消息记录与本批候选一致。未实际合并，未向远端提交变更。

### 原生与手工验收

macOS 27.2.1 arm64 上分别启动两版真实 debug 可执行文件。以独立 HOME 创建各有 72 篇文章的隔离库，按 PID 核对可执行文件及唯一打开的 `library.sqlite3`，独立读回 1、7、64 号文章初始状态。桌面锁屏，窗口工具返回 `screen_locked`，未执行页面操作和真人听读。上批的播报与截图只属于上批候选。未执行 Windows / Linux 原生窗口、Android / iOS 交互、物理键盘和系统输入法验收。

## 结果、风险与后续事项

本地代码与可执行的回归已完成。实窗复验仍需解锁桌面。后续先以 64 和 7 号文章核对上表，再验证播报、写入失败和旧图延迟。第 4 项剩余工作包括标题、来源、原文链接和图片状态的共享边界，维持宿主对实际绘制及系统能力的控制。

## 给下一位 Agent 的备注

[实测摘要](../testing/evidence/2026-12-13-reader-actions.json)含构建哈希及导航、复制计数等结果。原始记录在本工作树的 `target/reader-actions/`。基线和候选见 `baseline/nav/`、`ci/workspace/reader_host/`，窄屏补验见 `narrow/{baseline,candidate}/`，组合版见 `preview/target/test/`，计数见 `measurement/results.json`。初次中断、单项重试和完整复跑依次见 `ci/mac.log`、`ci/backup-repeat.log`、`ci/mac-repeat.log`。本地窗口脚本为 `native-actions.py`，仍须取得实际操作结果。未推送、发布或改动 PR 状态。
