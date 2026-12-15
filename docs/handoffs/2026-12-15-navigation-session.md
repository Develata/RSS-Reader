# 共享逻辑第 10 项 · 导航、搜索、启动与返回

- 日期 2026-12-15
- 作者 Codex
- 分支 `codex/navigation-session`
- 代码 HEAD `1b4d90d3347c7ff615a0f133788b85f048502b7b`
- 相关提交 `6f8a076e` 交互契约、`eb6b4f3a` 共享规则与测试、`1b4d90d3` 应用接入。交接、实测边界与证据另提交。
- 相关 tag / release 无
- 状态 `validated`（限本地已执行范围）

## 工作摘要

[第 10 项](../design/native-shared-logic-inventory.md)已接入现有应用，并由独立 Cargo 工程直接调用。先跑旧版用例，再更新[导航契约](../design/native-ui-preparation.md#导航搜索与启动2026-12-15)，最后迁移同步规则。新旧版的首页、搜索恢复、返回操作对照一致。正式 Web 直接打开文章且没有可退页面时，两个版本都会停在原文，详见下文。

## 影响范围

- 沿用[第 9 项](./2026-12-14-webdav-session.md)的隔离工作树 `/Users/develata/.codex/worktrees/reader-body-status/RSS-Reader`，从 `codex/webdav-session@3c63086ff2c57541341fac8491f8eaaf6ed7f1a9` 分出。该起点和旧构建 `b0367b4a19725f17b29621514559787cd6678e6d` 的代码、资源、依赖、脚本与工作流相同。对照时重新运行旧二进制。主检出的在途交接和 `.codegraph/`、#85 与 B08 工作树均保留。
- 开工及交接前复核 `git ls-remote origin refs/heads/main refs/pull/85/head refs/pull/85/merge`。[PR #85](https://github.com/Develata/RSS-Reader/pull/85) 仍是开放草稿，主线 `9cb28cc3`、PR HEAD `e605263e`、合并候选 `7c2dc349`。起点已包含该 PR HEAD。两边涉及 `app_nav.rs`、移动返回 hook、桥接与原策略、列表与阅读页 `mod.rs`、`ui/shell.rs` 和两份设计文稿。已保留其页面交互与验收脚本。
- **旧证据** [该 PR 的 CI](https://github.com/Develata/RSS-Reader/actions/runs/48980543156) 19/19，[Pages](https://github.com/Develata/RSS-Reader/actions/runs/48980543158) 构建成功、部署跳过。未计入本地候选。未推送、合并、转 Ready 或发布。
- 改动限 `rssr-presentation`、`rssr-app` 与文稿。无界面设计和文案变化，未改 Penpot、主题资源、存储格式、后端、依赖或工作流。

## 关键变更

- [共享导航](../../crates/rssr-presentation/src/navigation.rs)保留六种目的地和原始 ID。[路由适配](../../crates/rssr-app/src/router.rs)在宿主映射路径。应用用例判断上次订阅是否存在，启动失败仍回全部文章并交出原错误。只有全部文章页点首页才进入手动刷新。提交搜索始终去全部文章。
- `EntrySearch` 同步恢复原文，导航模式独立。输入时保留控件，显式替换即使同值也更新编辑框代次。只有搜索模式下未修饰、未组词的 Esc 指示应用关闭搜索并回焦。宿主接收默认行为产生的输入。原生存储在锁内先比较文本，复用字符串容量，同值不落盘。旧兼容字段随文件保留。
- [返回策略](../../crates/rssr-presentation/src/navigation/back.rs)先处理页面消费。列表来源筛选先于窄屏目录，一次只关一层。阅读大图和订阅编辑沿用页面状态，保存中拦住返回。需要路由时先问宿主历史，只有明确不可后退才检查回退目标。单订阅回订阅页，订阅、设置和阅读回全部文章。用延迟调用的闭包避免在已消费或首页按键时读取历史。
- [移动宿主](../../crates/rssr-app/src/hooks/use_mobile_back_navigation.rs)继续负责 JNI、计时和结束任务。首页确认使用按键时刻，第二次须早于 5 秒期限。提示超时只隐藏对应轮次，恢复前台清除确认。工具栏同步执行，Android 系统返回保持最多 500 ms 的位置采集、输入合并和换页后丢弃。

## 验证与验收

[证据索引](../testing/evidence/2026-12-15-navigation-session.json)记录完整 SHA、二进制和报告摘要、首轮失败、补跑、实际观测与未执行项。下文 `$R` 指本工作树的 `target/navigation-session-20261215`，临时对照程序、日志、截图、轨迹和隔离库只保存在本地。

### 自动化验证

| 命令或入口 | 实际结果 |
| --- | --- |
| `cargo test --locked -p rssr-app --bin rssr-app -- shell mobile_back startup search back_navigation router:: device_preferences`、`cargo test --locked -p rssr-presentation`、`cargo test --locked -p rssr-application -- startup` | 基线 56、138、3 项通过。接入后 46、152、3 项通过。旧应用 9 项返回和 2 项导航测试迁到[共享公开接口的 14 项测试](../../crates/rssr-presentation/tests/navigation.rs)，应用新增六种目的地的路由往返测试。另跑 `ui::runtime::characterization dismiss_edit` 3 项通过。 |
| `bash "$R/ci/client.sh"` | 离线独立 Rust 程序只直接依赖默认特性的共享库。覆盖启动成功与错误、两种顶栏动作、搜索替换、浮层、历史、回退及超时事件先到的按键。普通依赖树无 Dioxus、Tokio、rusqlite、API、application、infra。 |
| `cargo fmt --all --check`、`cargo clippy --workspace --all-targets --locked -- -D warnings`、`cargo test --workspace --locked --no-fail-fast` | macOS ARM64，Rust 1.100.1。工作区 1,436 通过、6 忽略。`python3 scripts/check_rule_boundary.py entries entries_state feeds settings reader --target-dir target` 另通过 172、忽略 1。 |
| `bash scripts/run_ci_local_container.sh`、`$R/ci/wasm.sh`、`$R/ci/wasm-contract.sh` | Linux ARM64 八包 Clippy、测试、五组边界和 deb 通过，含边界 1,601 通过、7 忽略。两平台各扣除重复输出的时区子进程。四组 wasm Clippy、正式与演示依赖检查和 14 组浏览器契约 116 项通过。各组有重叠，不累加。 |
| `$R/ci/tools.sh`、`$R/ci/tools-volume.sh` | 矩阵 32、汇总 4、Node 24 工具 20、actionlint、打包和运行器检查通过。独立 APFS 临时卷上 `release-ui` 27/27。Cargo 仍提示工作区未使用的 `getrandom` 和 `block 0.1.6` 的后续兼容性。 |

### 正式 Web 与历史边界

- `dx bundle --platform web --package rssr-app --release --locked --debug-symbols false`，同源 `rssr-web`、隔离 SQLite、Chrome 158。`$R/ci/compare-web.sh` 对照 `before3` 和 `current`，1536 和 390 两宽度各 12 项。除构建号外结果一致。首个列表请求同时携带 `feed_id=1` 和 `search_title=Directory 72`。首次进入保持普通模式。收起、展开和重载后能找回文字，实时输入保留原控件，清空筛选替换控件。从设置提交搜索和单订阅点首页没有刷新任务，全部文章点首页仅一次 `POST /api/v1/jobs/refresh-all`。
- Chrome 普通 Esc 关闭并回焦，原词保留。Shift+Esc 保持搜索模式，但默认行为会清空输入和设备值。合成组词 Esc 未关搜索。最初旧版对照误期望 Shift+Esc 保留原词，又尝试点击隐藏选项。改为记录实际默认行为，用无匹配时可见的清除按钮。未将合成输入算入 H06。
- `$R/ci/traces.sh` 在每版、每种宽度比较四条轨迹。从 `/feeds/1/entries` 打开文章 72 再点返回，历史索引 1 → 0，回原订阅。前一页为 `about:blank` 时则退到空白页。**历史只有文章页时没有回退到列表**。普通点击及另加调用计数的两次观察均停在 `/entries/72`，计数记录一次 `history.back()`。两版一致，轨迹对照通过仅表示行为保持。
- 复现时在独立测试标签页先加载同源空文档，在加载应用前用 CDP `Page.resetNavigationHistory` 清掉该测试页旧记录，再 `location.replace` 到夹具文章。用 `Page.getNavigationHistory` 确认深度 1、索引 0，等正文就绪后点击工具栏返回。旧版首次等列表 10 秒超时，随后两版均观察 1.8 秒并复查 URL、正文和历史。先前直接用 Playwright 新标签页会多一个空白历史项，跨源替换会进入夹具登录页。`navigation.canGoBack` 在空白前页和无前页两种情况都为假，不能单用它区分这两种行为。
- 锁定的 Dioxus 0.7.9 中，`dioxus-history/src/lib.rs` 的 `History::can_go_back` 默认为真，`dioxus-web/src/history.rs` 的 `WebHistory` 沿用该值并调用浏览器后退。共享库收到明确无历史时的替换决策已由 Rust 覆盖。当前 Web 宿主没有给出这个输入，未调整可见交互。
- `$R/ci/web.sh` 首轮总命令失败。`reader_host` 要求产物位于 `target/` 之内，首次在检查前拒绝工作树外的临时卷路径。`$R/ci/reader.sh` 按原要求复跑 16 项通过。长验收首次 29/30，`background-tab-time-limit` 切回前台等待 `!document.hidden` 超时。`$R/ci/long.sh` 原时限重跑完整 `--suite acceptance --long`，30 场景 142 检查通过，包括后台写入结果未知且只发送一次。未确定首次超时根因。
- 其余正式 Web 组首次通过，默认 419、Amethyst Glass 198、主题 3、订阅 6。`native_preparation` 13 项、16 个补丁与旧构建的报告一致。`$R/assembled` 只将上述两组指向同构建的 `replay`，其余指向首轮 `matrix`。保留两套原始报告。

### 隔离宿主与演示

- `$R/ci/mac-lock.sh`、`mac-window.sh`、`mac-nav.sh` 在 macOS 27.2.1 ARM64 用独立 HOME 运行实际 WKWebView。P03、P04 通过。两版各 15 步，核对上次订阅、预存的 `Retained 42 中文`、折叠展开、清除、文章返回及重启。检查项与独立读回一致。清除后 `shell-prefs.json` 的 `entry_search` 为空，`entry_controls_hidden` 仍为 false。文字为预置，未验实体键盘。
- `$R/ci/gtk-build.sh`、`gtk-nav2.sh` 用 ARM64 Linux 容器独立 X11 和 D-Bus 运行实际 WebKitGTK。G01、G02 通过。另用 `xdotool` 顺次输入 `baseline`、`ReadingBaseline87342`、`baseline`，每次比对输入框和磁盘。旧版初次预期 Esc 保留内容，断言失败，随后辅助树抓取中断。实测两版均回焦到搜索按钮并清空磁盘值，重开为空，重新输入后折叠、展开、再开搜索和提交均保留词。SQLite 用户设置未变。
- `$R/ci/pages.sh` 第二个 RSS 请求超时。`pages-retry.sh` 获取两个源、六篇文章并完成构建，首次 Chrome 连接在 `Runtime.enable` 中断。`pages-check.sh` 直接启动本机同一浏览器，重用同一演示构建执行 `bash scripts/test_pages.sh`，通过。
- `$R/ci/android-check.sh`、`android.sh`、`android-stable.sh` 在独立 Pixel 5 AVD 跑 Android 15 API 35 ARM64，1080×2340、440 dpi、393 CSS px、LatinIME、WebView 124.0.6367.219，动画关闭。测试 APK 摘要以 `2c35e8d1` 开头，临时本地签名 APK 以 `9528c1b1` 开头，两包与打包输入的 `libmain.so` 一致。11/11 通过。核对关图、来源与目录、保存中拦截、位置采集成功/失败/超时/换页、首页约 5,004 ms 提示、恢复前台与双返退出重启。系统输入法收起后保留 `baseline`。
- **B08 有效自动尝试 1 次，未复现，人工 0 次。** `reader:100` 在 Esc 关闭搜索后 138.0 ms 触到正文 P，坐标 (196.55, 365.20) CSS px，焦点由输入框回搜索按钮，点击时进入阅读快捷键区。搜索已关、无选区、没有取消事件。事件时间从按下到 click 为 11.5 ms，可信 click 一次。Esc 后 443.2 ms 两栏收起一次，滚动差 0。`$R/android/stable/android/reader/acceptance.json` 可查完整事件，`$R/android/emulator3/ime.log` 有同 PID 2681 的显示与隐藏记录。未跨时钟推断键盘相对触点的准确时序，缺独立遮挡快照和同输入失败轨迹。
- `bash "$R/ci/verify-matrix.sh"` 用同一代码 SHA 调用 `scripts/check_ui_feedback_matrix.py`，五份判定无证据错误。自动化 **56/60**，正式 Web 40、Pages 1、macOS 2、Linux 2、Android 模拟器 11。Windows W01–W04 缺宿主，未执行。

### 手工验收

**0/6，逐项未执行、阻塞。** 缺对应真机、人工实听或实体输入。以下为[矩阵](../testing/release-ui-coverage-matrix.md#原生-ci-与实机留证)的短步骤。签收时固定代码 SHA 和安装包 SHA-256，记录型号、系统、WebView、辅助软件或输入法版本、操作、可见与可听反馈以及录音录像时间点。

| 优先顺序和状态 | 最短复核路径 |
| --- | --- |
| H03 TalkBack 未执行 | 实体 Android 单指浏览目录，系统返回听回焦。双击来源听选中与数量，修正刷新间隔错误。完成共用阅读。听首页返回提示，5 秒内再返，核对最近任务、重开和收藏。 |
| H05 物理边缘未执行 | 关读屏，用手势导航和最大字号。横竖屏各滚到文末，点链接和四个阅读操作，核对标签与触达。大图边缘返回只关图，再验首页双返与重开。 |
| H01 VoiceOver 未执行 | macOS 听两项来源名与选择数、目录首尾和 Esc 回焦、刷新间隔错误与修正。完成共用阅读。 |
| H06 实体键盘和中文输入法未执行 | 搜索与订阅编辑中拼音组词、左右选词、Esc 取消，重输后确认汉字并提交。期间不切篇、不提前提交。退出输入后 J 只切一篇。 |
| H02 NVDA 未执行 | Windows 以 Tab、Shift+Tab 和 Space 核对半选、来源、目录边界与回焦。切换浏览和焦点模式，修正字段错误，做共用阅读，留存语音查看器顺序。 |
| H04 Orca 未执行 | Linux 桌面在两种模式下听来源、目录、回焦、字段错误和修正。系统文件取消后确认草稿与反馈，再做共用阅读。 |

H01–H04 共用阅读为收起两栏后顺序找到已读和收藏，听名称及按下状态，各激活一次只切换一次，再回原段续读。完成后恢复系统设置。

## 结果

本地代码与上述范围的验收已完成。自动化由首轮和同候选补跑合并判断。尚无 Windows 和人工实机签收，未作发布就绪判断。

## 风险与后续事项

- 若要让 Web 无历史时回列表，先确认直达、存在跨源前页、前进记录与重载的返回预期。应在 Web 宿主验证历史能力，保持共享策略和原生返回独立。另保留 GTK 与 Chrome 默认 Esc 行为差异，待实际输入复核。
- 下次 B08 取证以[搜索触点脚本](../../scripts/browser/android_search_tap.cjs)为入口，固定同包同设备同段落，记录 IME、焦点、遮挡、选区、触点取消、click 与工具栏转移。比对等价输入的成功与失败，锁定最小失败用例后再改交互。待补 Windows、Android 真机、其他 ABI、实体键盘和人工无障碍。

## 给下一位 Agent 的备注

建议接续[第 11 项](../design/native-shared-logic-inventory.md)。先对照[全局壳](../../crates/rssr-app/src/ui/shell.rs)、[手动刷新](../../crates/rssr-presentation/src/shell/feedback.rs)与[设置读取](../../crates/rssr-presentation/src/shell/settings_read.rs)。固定 200 ms 内前台、聚焦、联网事件合并，手动刷新重复提交与完成后立即重读，旧计时器不得清掉新通知。保留宿主的时钟、异步执行和浏览器草稿存储，重读不重放写入。
