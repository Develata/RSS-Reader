# 共享逻辑第 13 项与全表复核

- 日期 2026-12-15
- 作者 Codex
- 分支 `codex/presentation-finish`
- 代码 HEAD `309e3cfc45824f6b386365e31bd8c5bc393ecf67`
- 相关提交见下表。证据索引、文稿链接和本交接另作本地提交。
- 相关 tag / release 无
- 状态 `validated`，仅限本地已测范围

## 工作摘要

按[现有清单](../design/native-shared-logic-inventory.md)核到第 13 项。Rust 入口和现有应用都能使用时间、动态动作名称与结果文案。复核补齐了列表分组、目录缓存与变高窗口、订阅请求归属、离页通知和全局失败提示。保留界面、交互、原有 HTML 清洗、数据和命令契约。没有增加跨语言桥、公开命令或新的渲染器。Windows 与 6 项人机实测仍未覆盖。

## 影响范围

- 现有工作树 `/Users/develata/.codex/worktrees/reader-body-status/RSS-Reader` 从前一批已验收的分支继续，起点 `6109a488207a4ffbdab185025ce3b2035b846dba`。与上批构建 `2fc076bc81398614c8fa3f8002adc1965c024000` 在 `docs/` 外无差异。原主检出的在途交接与 `.codegraph/`、#85 和 B08 两个本地工作树均保留。
- 开工与交接前核对 `git ls-remote origin refs/heads/main refs/pull/85/head refs/pull/85/merge`。`main` 为 `9cb28cc3e192769e950a8b9516ff87fe902bd7ec`。[#85](https://github.com/Develata/RSS-Reader/pull/85) 仍是开放草稿，HEAD `e605263ef1a8f17f1ee10b7fb02551263d3d4cc7`，合并候选 `7c2dc3498ca41c8043ca9bcf7e69b0529253cd9d`。本地起点已包含该 PR HEAD。本批与 PR 有 14 个重叠文件，明细见证据索引 `inputs.pr85Overlap`。仅该 PR 的 [CI](https://github.com/Develata/RSS-Reader/actions/runs/48980543156) 19/19 与 [Pages](https://github.com/Develata/RSS-Reader/actions/runs/48980543158) 工作流成功。没有将这些结果计入本地候选。
- 涉及 `rssr-presentation`、`rssr-application`、`rssr-infra`、`rssr-app`、`rssr-cli` 和工作区锁文件。平台覆盖见下文。未改远程仓库、工作流、数据库结构、主题资产或 Penpot。

## 关键变更

| 本地提交 | 职责 |
| --- | --- |
| `4fdaac2f`、`0c85b642` | 两次都先写[共享与宿主契约](../design/native-ui-preparation.md)，再接生产代码。 |
| `6f357a29`、`d82b9514` | [订阅快照](../../crates/rssr-application/src/feeds_snapshot_service.rs)为调用方给出的失败切片补名。空切片零读取，单条直接查找，多条用一次快照按 ID 匹配，保留顺序、重复项和缺失地址回退。CLI 只启用 [`results`](../../crates/rssr-presentation/src/results.rs)，保留输出流、换行与状态码。 |
| `8960ff9a` | [日期和完整时间](../../crates/rssr-presentation/src/datetime.rs)沿用各时刻的宿主偏移。保留命令模块原导出。同步报告、警告和启动提示按既有结果生成。 |
| `6cd5b7c6`、`346639a4` | [列表投影](../../crates/rssr-presentation/src/article_list/projection.rs)与窗口直接供 Cargo 使用。相同 `Arc` 快速复用，比较不同结果时额外比较 UTC 偏移。缓存仅暴露分组键，卡片标题与标记始终取本次输入。 |
| `3cccab85`、`ba90c346`、`01b89495` | 导航、阅读、密码与订阅按钮跟随状态变化。[请求归属](../../crates/rssr-presentation/src/commands/request_policy.rs)和[离页回执](../../crates/rssr-presentation/src/commands/off_page.rs)移入共享命令。页面显示“来源已更新。”，离页显示“来源已保存。” |
| `615ecfe9`、`309e3cfc` | 来源辅助状态与 DOM 半选来自同一选择状态。WebDAV 档案说明不取输入密码。启动读取、首次读设置、重读各自说明回退内容。只给未能保留草稿的当前恢复动作显示丢失警告，宿主执行导航。 |

## 验证与验收

[候选证据索引](../testing/evidence/2026-12-15-presentation-finish.json)保留提交、构建摘要、各套件命令记录、前后对照和未执行范围。工作树内 `R=target/presentation-verified-20261215`，`F=target/presentation-finish-20261215`。脚本与日志在各自的 `ci/`。原始图像、临时程序、二进制和隔离库只在本机 `target/`，清理缓存会丢失。以下计数有交叠，不相加。

### 13 项逐项复核

| 项 | 生产入口 | 本次实际观察或断言 |
| --- | --- | --- |
| 1 目录 | `directory`、`directory::window` | 变高行离屏焦点与揭示、错位 ID 拒绝、偏移改变跨月重建。正式 Web 跑目录窗口和跨页顺序。 |
| 2 列表 | `article_list` | 同名两来源从全选 2 到 0 禁用应用，再到 1 半选，空格全选。只留第一项并重载，仍为文章 1。选中数、`aria-checked` 和实际 `indeterminate` 同步。 |
| 3 写入 | `article_writes`、`browsing_preferences`、`write_receipts` | 独立进程首次收藏、重复收藏、文章不存在、独立重开读回。正式 Web 检查多页偏好、来源改址后旧页提交和页面离开。 |
| 4 阅读 | `reader` | 72 号文章六种输入、状态可见性、旧图片与标记回执见下。 |
| 5 位置与手势 | `reading_position`、`pull_refresh`、`reader::ReaderAction` | 访问身份、位置取消、修饰键与组合输入、嵌套滚动和重复触点由 Rust 回归核对。Web 长文滚动、收栏和返回定位通过。 |
| 6 订阅 | `subscriptions`、`commands::feed_request`、`commands::finish_detached_feed` | 同名来源仅目标 ID 进入确认。更换确认、改 OPML 草稿或变更快照会使对应确认失效。重复提交不再派发。迟到导出不覆盖新文本，离页按序应用设置，只发布最后的提示。 |
| 7 设置 | `settings::SettingsSession` | 保存期间再编辑保留新值，过期与重放的回执不能接管重开表单。正式 Web 覆盖保留草稿失败与慢导航。 |
| 8 主题 | `theme`、`settings::ThemeAction` | 导入后再编辑与离页使旧回执失效。Android B07 验证系统选择器与显式保存，macOS、Linux 另读 SQLite。 |
| 9 WebDAV | `settings::webdav` | 换目标使下载确认失效，损坏说明和已存地址分开。独立用例验证已存说明不含远端路径。浏览器验证密码按钮名称。 |
| 10 导航 | `navigation` | 上次订阅直接落到 `/feeds/1/entries`，启动目标读一次。Android 模拟器验证分层返回和退出重开。 |
| 11 全局壳 | `shell` | 前台事件合并重读。挂起实际刷新连点三次只发一个请求。旧定时器不能清掉新提示。保留草稿失败后只有对应动作出现明确丢失警告。 |
| 12 命令 | `commands::execute` | 两个独立进程使用真实后端，覆盖全局、列表、阅读、订阅、设置。开库失败保留请求 ID 和回退目的地。68 段命令轨迹文件与起点逐字节一致，应用轨迹测试通过。 |
| 13 时间与文案 | `datetime`、各功能的标签与 `results` | 跨时区日期、读态和下一步动作、确认及取消、刷新和导入的实际前后对照见下。 |

### 自动化验证

| 命令与环境 | 结果 |
| --- | --- |
| `bash "$F/ci/baseline.sh"`、`extra.sh` | 改动前 CLI 11、应用服务 71、共享库含 `commands` 189、应用定向 28、五组边界 168 通过。另验 infra 2、应用 37 并显式执行投影测量。 |
| `cargo fmt --all --check`、`cargo clippy --workspace --all-targets --locked -- -D warnings`、`cargo test --workspace --locked --no-fail-fast` | macOS 27.2.1 arm64，Rust 1.100.1。工作区 1,445 通过，7 忽略。按日志里的无模块前缀用例名与上一批比较，少 20 次重复执行，多 16 个名字，未丢旧名。此比较不判断测试语义。 |
| `python3 scripts/check_rule_boundary.py entries entries_state feeds settings reader --target-dir target`、`bash "$R/ci/final-rules.sh"` | 五组边界 149 通过、1 忽略。`command-types` 库内 126 通过、1 忽略。`commands` 全套 232 通过，含库内 132、接口 98、文档 2，另有 1 项计时默认忽略。额外特性 Clippy、全特性 rustdoc 拒绝警告检查通过。 |
| `bash scripts/run_ci_local_container.sh`，参数见 `$R/ci/linux.sh` | Ubuntu arm64 八包逐包 Clippy 与测试、命令特性、规则边界、目录示例、CLI 帮助、deb 元数据通过。累计 1,698 通过，9 忽略。Linux 和 macOS 工作区均扣除了时区子进程重复打印的 1 项。 |
| `wasm.sh`、`wasm-contract.sh`、`pages.sh`、`tools.sh`、`tools-volume.sh` | 四组 Wasm Clippy、正式 Web 不带 SQLite 与 Pages 带 SQLite 检查通过。浏览器 Wasm 契约 116 通过。Pages 本地快照 2 源 6 篇。矩阵校验、Node 测试、actionlint、打包和发布工具本地检查通过。未部署。 |

**独立程序。** `$R/thin` 和 `$R/client` 有独立 Cargo 工作区与锁文件，使用生产路径依赖和同一套公开接口测试源。`cargo test --offline --locked --tests` 分别通过 85、98 项。前者默认特性依赖树没有 Dioxus、WebView、Tokio、用例层或后端。后者启用 `commands`，无应用与渲染器依赖。`client-pin.sh` 运行两次真实进程，第二次重开隔离 SQLite，收藏从 false 变 true、页大小从 50 变 37，读取正文与 UTC+05:45 的时刻一致。`example.sh` 另编译运行文稿中的启动例子。

**CLI 与 GUI 命令。** `cli-pin.sh` 使用本机 HTTP 服务，含 1 个有效 RSS 和 203 个返回 400 的地址。两次配置导入、单源新增、重复刷新、单源失败和全部刷新共发出 207 次请求。标准输出、去掉可变日志的错误内容、状态码和各路径计数与起点完全相同。CLI 列出全部 203 个失败。独立程序对该隔离库调用 `ShellCommand::ManualRefresh`，另发 204 次真实请求，错误回执前 200 条与 CLI 逐字相同，末尾“（另有 3 个未列出）”。这是实际 GUI 命令回执，未把 200 条逐一做屏幕核对。

**列表测量。** 首轮与编译并发的单次数据有波动。`timing.sh` 交替执行保留的起点和候选 debug 测试程序，各三轮，800、2,000、5,000 篇，每页 50，每轮各 300 次。取各轮均值的中位数。5,000 篇按时间首次投影 5.00 → 4.86 ms，复用目录翻页 46.63 → 46.69 µs。按来源分别为 2.36 → 2.21 ms、58.32 → 55.99 µs。进程峰值 RSS 中位数 12,681,216 → 12,550,144 字节。旧程序还单独测来源树，候选已把这项测量随实现移到库内。测量期间有并行验收，仅检查明显退化，不推断提速或内存节省。

### 正式 Web 与原生宿主

- `bash "$R/ci/web.sh"` 运行正式同源 release `rssr-web`、SQLite 夹具和 `dx 0.7.9` 的 `dev-309e3cfc4582` 静态资源。Chrome 159.0.8154.59、Node 22.24.0、Playwright 1.64.1。`scripts/run_ui_workflows.sh workspace` 通过。`scripts/run_server_web_regression.sh` 默认 419、Amethyst Glass 198、主题矩阵 3、订阅冒烟 6 通过，`--suite acceptance --long` 通过 30 个场景、142 项检查。
- `controls.sh`、`sources.sh`、`compare.sh`、`journey-toolbar.sh` 用两版各自的服务、静态资源和隔离库对照，除构建号外观测结果一致。圣约翰斯时区冬夏两次本地时间分别为 `2026-01-31 21:45 UTC-03:30` 与 `2026-06-30 22:45 UTC-02:30`。卡片与目录均显示当地日期。切为未读时辅助名称仍是“已读”，按下状态为 false，下一步提示“标为已读（M）”。删除和导入确认互斥，取消与编辑没有发送破坏性请求。1536 和 390 像素下，收藏只发一次 PUT，重载保持。成功写入走真实 HTTP，结果未知用拦截的畸形 202 回执，前台事件为脚本注入。
- [阅读器用例](../../scripts/browser/reader_presentation_scenarios.cjs)在正式 Web 核对文章 72。HTML 清除脚本和事件属性后为“正文 **甲**”，纯文本保留字面 `<b>字面</b>` 和换行，摘要分别为“摘要回退”和“摘要 *乙*”，显式空串保持空白，全部缺失显示“暂无正文”。收藏成功进入仅供辅助技术读取的 `status/polite/atomic`。结果未知和“文章不存在”提示可见。三次访问中旧图未打开，当前图能打开，旧收藏提示到全局，新取消收藏留在阅读器，最终存储为未收藏。整组结果与上批 `2fc076bc` 的相同用例记录一致。未实听。
- `mac-window.sh`、`gtk-build.sh` 运行真实 macOS WKWebView 与 Linux WebKitGTK 宿主，后者使用独立 X11 / D-Bus。验证目录、主题预览与保存、Linux 文件面板及返回。`mac-feed.sh` 和 `gtk-feed.sh` 对两版分别使用隔离库，核验进程和可执行文件摘要。两端各 8 个检查一致。RSS 依次返回启动 304、挂起后 200、重试 400。按标题独立查库为 0 → 1 → 1。错误未被旧计时器提前清除，随后正常消失。
- `android.sh` 和 `android-stable.sh` 使用 Android 15 API 35 arm64 Pixel 5 AVD，1080×2340、440 dpi、LatinIME、系统 WebView 124.0.6367.219。核对包内 `libmain.so`，系统选择器、返回、阅读、输入和首页退出重开均通过。仅在本地临时签名。`adb devices -l` 启动前无实体设备。
- `bash "$R/ci/verify-matrix.sh"` 按代码 SHA 对五份结果重新判分，证据错误 0。**自动化 56/60**，正式 Web 40、Pages 1、macOS 2、Linux 2、Android 模拟器 11。缺少 Windows 实际宿主与 WebView2，W01–W04 未执行。

### Android 正文轻触 B08

最终候选在模拟器上 1 次，异常 0 次，真机 0 次。`$R/android/inputs/host.apk` 的 SHA-256 为 `c23b40db1a2b9d878beb7f5bace571dc189a737ac168c3ef34262addee2b7c66`。`reader:100`，宽 393 CSS 像素，动画倍率 0。Esc 时焦点在输入框。131.3 ms 后段落按下，触点 (196.55, 365.20)，搜索已关闭，焦点在搜索按钮。139.8 ms 抬起，141.3 ms 触发一次可信 click，焦点在阅读作用域，选区为空。429.3 ms 观察到工具栏变为隐藏，滚动差 0。未观察到取消事件。

事件见 `$R/android/stable/android/reader/acceptance.json` 的 `searchTap`。`$R/android/emulator3/ime.log` 中该 PID 有 2 次显示、3 次隐藏，时钟不同，不能推算点击瞬间输入法或独立覆盖层状态。中间构建另有 1 次成功，未合计。没有配对异常，根因未知，未改触摸交互。

### 手工验收

**人工 0/6，逐项未执行、阻塞。** 缺少对应真机操作、实体键盘与人工实听。按[手工矩阵](../testing/release-ui-coverage-matrix.md#原生-ci-与实机留证)把同一候选 SHA、实际安装包及摘要、机型、系统、WebView、读屏和输入法版本写入每份记录。每步填写可见变化、实际播报、录音录像时间点、持久结果与结论。自动化快照与注入事件不抵人工项。

| 优先顺序及状态 | 最短步骤与预期 |
| --- | --- |
| H03 TalkBack 未执行 | 实体 Android 单指探索、双击开目录，系统返回听回焦。双击来源，听选择和数量。制造并修正刷新间隔错误。做下方共用阅读与首页双返。 |
| H05 真机边缘未执行 | 同机关读屏，手势导航和最大字号，横竖屏分别读到首尾。聚焦文末链接，触摸四个阅读操作，核对文字、安全区、落点与焦点。大图边缘返回只关图、回原段。做首页双返。 |
| H01 VoiceOver 未执行 | macOS 用 VO 键选两个来源，听名称、状态与总数。走目录首尾，Esc 回到入口。清空刷新间隔再修正，听错误及新值。做共用阅读。 |
| H06 实体键盘与中文输入法未执行 | 在搜索与订阅编辑中分别组词，左右选词并按 Esc，核对查询与文章未变。重输、选词、提交，核对汉字与结果。退出编辑后按 J 只切一篇。 |
| H02 NVDA 未执行 | Windows 用 Tab、Shift+Tab、空格选一行，回到全选听半选。切换浏览与焦点模式，查来源、窄屏目录边界、Esc 回焦和字段错误修正。做共用阅读，留存语音查看器记录。 |
| H04 Orca 未执行 | Linux 切换阅读与焦点模式，查来源、目录、回焦和数值错误修正。取消主题文件面板，听到反馈且保留草稿。做共用阅读。 |

共用阅读适用于 H01–H04。轻点收栏，按顺序找到已读和收藏，听名称与按下状态，各操作一次，核对只切换一次并回原段续读。H03、H05 在无浮层首页返回，核对“再按一次返回键退出”，5 秒内再返回。最近任务中应无卡片，启动器重开回首页，旧提示消失、收藏保持。完成后恢复系统设置。

## 结果

清单 13 项均有生产调用与独立 Rust 验证，完成本轮本地交接。只提交本地分支。未推送、合并、转 Ready、发布、创建 tag 或更改仓库设置。

## 风险与后续事项

- 中间代码 `01b89495` 的正式 Web 1280 像素用例在 PageUp 后按 Home，5 秒后距顶部 1,728 像素，阈值为 2。原失败保留在 `$F/matrix/workspace/reader_host/`。同一构建单独重放通过 16 项，最终候选也一次通过 16 项。没有修改滚动逻辑或放宽阈值，起因未明。若再现，先记录键序、焦点和滚动帧。
- 中间 CLI 首次从复用路径导出没有输出，同路径版本探测与 `cmp` 返回 137。新路径的相同 SHA-256 副本通过，原因未明。临时测试脚本还修正了对照文件路径、种子字段名和发布时间选择器。失败记录归入索引 `earlierLocalAttempts`。最终候选单独运行，未沿用上述中间轮次的通过数。
- 依赖和工具仍有既有提示，包括未使用的工作区 `getrandom` 声明、`block 0.1.6` 的未来兼容性和 Android AVD 设备描述文件警告。构建和运行结果以实际回执为准。没有验证 Swift、Kotlin 新宿主的跨语言边界。

## 给下一位 Agent 的备注

优先在同一真机同一安装包完成 H03、H05。B08 从[输入记录脚本](../../scripts/browser/android_search_tap.cjs)和[验收判据](../../scripts/android_ui_evidence.py)接续。固定文章、滚动位置、搜索词、输入法和触点，补录覆盖层命中、焦点、选区、pointer、click 与工具栏变化，配对成功与异常。复现后先保留最小失败用例，再处理局部原因。
