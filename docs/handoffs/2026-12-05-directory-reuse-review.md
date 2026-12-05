# PR #81 目录跨页复用复审与下一批共享规则

| 项目 | 记录 |
| --- | --- |
| 日期与作者 | 2026-12-05，Codex |
| 分支与提交 | `codex/directory-page-timing` 的代码为 `259bbd53`，PR 提交为 `e8e5b987`，已合入 `main` 的 `fcbc09d1` |
| 交接 | `codex/directory-review-next-shared-rules` 基于 `fcbc09d1`，本记录单独提交 |
| 状态与范围 | `validated`。文章列表共享 Rust、Dioxus 装配与正式 Web。此次复审没有追加产品改动或发布版本 |

## 复审结论

目录跨页复用通过复审。合并前本地核对了代码提交与 PR 提交的全部非文稿文件。远端 CI 的 15 个任务和 Pages 构建通过后合并，合并提交与 PR 提交的 Git 文件树完全相同。[PR #81](https://github.com/Develata/RSS-Reader/pull/81) · [PR CI](https://github.com/Develata/RSS-Reader/actions/runs/47507009852) · [Pages 构建](https://github.com/Develata/RSS-Reader/actions/runs/47507009845)

远端 `main` 针对合并提交重新运行的 CI、Docker 和 Pages 部署也全部通过。[主线 CI](https://github.com/Develata/RSS-Reader/actions/runs/47507652382) · [Docker](https://github.com/Develata/RSS-Reader/actions/runs/47507652396) · [Pages 部署](https://github.com/Develata/RSS-Reader/actions/runs/47507652285)

### 目录重建

- 复用条件涵盖分组方式、有效页大小，以及按序排列的文章 ID、来源 ID、来源名、发布时间及其本地偏移。标题、已读、收藏从最新文章快照取得。两种分组分别连续施加 18 次变化，每一步都与从头构建的完整结果比较，并逐个核对目录叶子的全局下标和文章 ID。覆盖同长度替换、同名来源换 ID、日期缺失与恢复、同一时刻跨本地午夜、调序、清空和重新装载。[生产投影与回归](../../crates/rssr-app/src/pages/entries_page/presenter.rs)
- 用旧主线 `757f2456` 和候选分别编译生产投影，比对 284 个分页输入。包括空列表、同名订阅、缺失日期、交错来源、四种页大小及越界页。两边输出的当前页卡片、整棵目录的标题与计数、阅读顺序、目标页、活动锚点和默认展开节逐字节一致。原交付中 800 和 2,000 篇、两种分组的八组浏览器画面与文字对照也已核对。[原始画面对照](../testing/evidence/2026-12-05-directory-pagination/page-equivalence.json)

### 长目录跨页定位

正式 Web 使用隔离 SQLite，在 5,000 篇资料库中加载 2,000 篇。从第一页按 End、Enter，落在第 40 页的 `entry-card-3006`，原页勾选清空。页序、虚拟窗口、迟到回执、交错操作四组分别通过 26、26、11、8 项断言。换筛选、换分组、离页返回后的旧定位均未抢占当前焦点。[页序检查](../../scripts/browser/rssr_directory_page_order_acceptance.cjs) · [窗口边界检查](../../scripts/browser/rssr_directory_window_boundaries.cjs)

### 手动展开状态

正式 Web 目录专项 173 项断言通过，控制台错误为零。按时间、按来源分别验证了手动收起当前分支、展开其他分支、关闭重开、已读或收藏写回，以及用户实际滚动主列表后恢复跟随。在合并主线的额外用例中，同一天内修改发布时间使目录重新分配。新目录的内容与查询上下文都相同，手动状态得到保留。相同结果下切换搜索上下文则触发重置，旧跳转失效。[目录交互契约](../design/entries-directory-follow.md) · [浏览器专项](../../scripts/browser/directory_contract.mjs)

## 验证入口与范围

| 运行 | 结果 |
| --- | --- |
| `python3 scripts/check_rule_boundary.py entries_state --target-dir target` | 候选独立规则 74 项通过，1 项手工计时忽略 |
| `cargo test --locked -p rssr-app --bin rssr-app pages::entries_page::` | 候选页面测试 146 项通过，1 项手工计时忽略 |
| `bash scripts/run_server_web_regression.sh --release --suite regression --directory-only` 及以上四组窗口脚本 | 本轮使用同一代码提交的正式 Wasm、服务器和隔离资料库。宿主为 macOS Chrome |
| `cargo test --locked -p rssr-app --bin rssr-app pages::entries_page::directory` | 合并提交的目录应用测试 25 项通过 |

复核了上一批的完整本地 CI 回执，含工作区 1,378 项通过、Wasm 浏览器 116 项通过、30 个长验收场景共 142 项断言。本轮新跑的目录专项另见上表。独立对照脚本、原始输出与浏览器断言保存在本工作树的 `target/dir-pr-review-e8e5b987/`，包括 `check-baseline.py`、`cross-version.log`、`invalidation.rs`、`merged-reset.log` 及 `manual-expansion/assertions.json`。桌面原生窗口、手机实机的交互手感仍待实机验收。[完整本地 CI 与性能交接](./2026-12-05-directory-pagination-timing.md)

## 下一批建议

**优先接回文章目录的目标解析和交互重置规则。** 主线的完整目录已可跨页共享，跟随与手动展开由 Rust 控制器管理，窗口行高和滚动范围也有自己的 Rust 模型。尚需随 Dioxus 页面一起编译的是三处相连的决定。普通分支和虚拟窗口共用文章身份与目标页，虚拟窗口还需要在分支内寻找目标行。原生宿主也需要这些答案。[目录装配](../../crates/rssr-app/src/pages/entries_page/directory.rs) · [虚拟窗口装配](../../crates/rssr-app/src/pages/entries_page/directory/virtual_articles.rs) · [现有独立列表规则入口](../../crates/rssr-app/tests/entries_state_rules.rs)

| 决定 | 应由同一个目录规则模块给出的结果 |
| --- | --- |
| 目录项指向哪篇文章、哪一页 | 用全局下标与 ID 同时匹配最新快照，再按有效页大小算页码。过期引用跳过。列表卡片已有的按 ID 回找适用于展示，目录跳转须保住原页码语义。 |
| 长分支要显示哪一行 | 显式行号优先，现有窗口模型负责边界检查。仅给文章 ID 时在指定分支内寻找，另一分支或已移除的文章返回无目标。 |
| 何时清除手动状态 | 比较查询上下文、页号与范围、页大小、当前活动路径及完整目录值。结构相同的新快照、标题和标记回填可保留手动展开。真实换页、上下文或目录结构改变时沿用控制器的重置与旧回执失效规则。 |

本地分支 `codex/directory-navigation-rules` 已有 `eecd9331` 的实现及五个模型用例，共同基线是 PR #78 的 `4fdebfca`。三方合并预检在 `directory.rs` 和交接索引报告冲突。旧代码直接编译还会引用 PR #81 已替换的三个目录字段和活动标记。在临时编译入口中改用当前的 `Arc<EntriesDirectory>`，连同主线的控制器、窗口模型和列表规则独立运行，98 项通过、1 项计时忽略，其中含五个模型用例。依赖记录中没有 Dioxus、WebView 或 DOM。该实验验证了移植范围。产品接线和原生宿主仍待下一批实施。复跑入口保存在上述本地证据目录的 `probe-model.py`。

实施时先在目录契约写清查询上下文与目录内容分别何时触发重置，再将这三处规则接到现有调用点。可复用现有测试，重点复验不同分支同一行号、旧下标碰到另一篇文章、相同目录切换筛选、长目录末项跨页和手动展开保留。各端继续负责手势、焦点、尺寸测量和实际滚动。设置数值输入与订阅页请求归属已有各自的独立规则入口，当前目录的编译和调用边界更适合作为下一批。[设置规则](../../crates/rssr-app/tests/settings_rules.rs) · [订阅规则](../../crates/rssr-app/tests/feeds_rules.rs)
