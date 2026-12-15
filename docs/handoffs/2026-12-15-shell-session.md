# 共享逻辑第 11 项 · 全局刷新、重读、通知与恢复

- 日期 2026-12-15
- 作者 Codex
- 分支 `codex/shell-session`
- 代码 HEAD `78e1a80762fb2d01c4b8b84dd2090b11182ec6cf`
- 相关提交 `9a3df778` 先写契约、`811e8feb` 共享规则与测试、`67147468` 修复重复读取并保留失败用例、`78e1a807` 宿主接入。交接、索引与实测证据另提交。
- 相关 tag / release 无
- 状态 `validated`（仅本地已测范围）

## 工作摘要

[第 11 项](../design/native-shared-logic-inventory.md)已接入应用并通过独立 Rust 调用。启动同步下载后，原来回调和资料库代次订阅者各读一次设置。现在由订阅者统一重读。含首次加载，回归用例中的读取次数由 3 降至 2。同步基线保存失败仍会显示原警告。

## 影响范围

- **当前基线** 沿用[上批](./2026-12-15-navigation-session.md)的隔离工作树 `/Users/develata/.codex/worktrees/reader-body-status/RSS-Reader`，从 `codex/navigation-session@151ba3e777fa39ba4ca71c8a6a0c847e9ada4304` 分支。用 `git diff --exit-code` 核对该起点与旧构建 `1b4d90d3347c7ff615a0f133788b85f048502b7b` 的 crates、资源、依赖、脚本和工作流相同。本次重新运行旧构建作对照。
- **远端及工作区** 开工和交接前核对 `git ls-remote origin refs/heads/main refs/pull/85/head refs/pull/85/merge` 和 [PR #85](https://github.com/Develata/RSS-Reader/pull/85)。主线 `9cb28cc3`、草稿 HEAD `e605263e`、合并候选 `7c2dc349`，仍开放且未合并。起点已包含该 PR HEAD。交集为 `ui/shell.rs`、`ui/runtime/failure_classes.rs` 和两份设计文稿 `frontend-command-reference.md`、`native-ui-preparation.md`。主检出的在途交接、`.codegraph/`、#85 和 B08 工作树均保留。
- **旧证据** #85 的 [CI 19/19](https://github.com/Develata/RSS-Reader/actions/runs/48980543156) 与 [Pages 构建](https://github.com/Develata/RSS-Reader/actions/runs/48980543158)仅供追溯。下面的分数全部绑定本轮代码。
- 变更限于 `rssr-presentation`、`rssr-app` 和文稿。没有可见设计、文案、Penpot、主题资源、数据库、API、后端、依赖或工作流变更。两份旧交接的后续入口链接随源码迁移更新。

## 关键变更

- [资料库重读](../../crates/rssr-presentation/src/shell.rs)从首个请求计 200 ms。聚焦、恢复可见、联网和未知结果共享窗口，后续事件不续期。立即重读只覆盖已经排队的请求。应用用 `Memo<u64>` 只发布代次变化，排队不会触发页面加载。
- [手动刷新与作业通知](../../crates/rssr-presentation/src/shell/feedback.rs)在派发前同步占位，结果消费不可复制的凭据。回执取末条状态，缺失时沿用原错误。所有结局都重读一次。计时器只持有可比较身份的 `Arc<()>` 和时长，跨通道、跨实例或同文案重发都不能误清。普通提示 3 秒，错误和未知 6 秒。
- [设置读取](../../crates/rssr-presentation/src/shell/settings_read.rs)共享启动确认、单次排队、设置页归属与旧回执处理。启动下载与错误警告可同时成立。[恢复规则](../../crates/rssr-presentation/src/shell/recovery.rs)汇总整批失败，包括未展示错误。重登优先于重载，结果未知仍需重读。草稿保留失败时留在原页，开始离开后仍跟踪后续编辑。
- [应用](../../crates/rssr-app/src/ui/shell.rs)继续持有任务、监听、时钟和主题设置。[恢复适配](../../crates/rssr-app/src/ui/recovery.rs)与[草稿](../../crates/rssr-app/src/ui/drafts.rs)执行跳转、标签页存储与中止。同步更新[命令文档](../design/frontend-command-reference.md)中已过时的阅读页说明，已加载的阅读页复核标记和相邻文章，正文加载失败时才走恢复路径。详见[全局规则](../design/native-ui-preparation.md#全局刷新通知与恢复2026-12-15)。

## 验证与验收

[证据索引](../testing/evidence/2026-12-15-shell-session.json)含完整提交、安装包及报告 SHA-256、首次失败、补跑范围、请求数和未测项。`$R` 为本树的 `target/shell-session-20261215`。临时对照程序、隔离资料库、日志、截图和轨迹留在本机。复用这些本地脚本时需按各阶段的 SHA、环境和新输出目录运行。

### 自动化验证

| 命令或入口 | 本轮结果 |
| --- | --- |
| `bash "$R/ci/baseline.sh"`、`baseline-effects.sh`、`shared.sh`、`adapter-fixed.sh` | 基线应用定向 43、共享库 152、失败与同步相关 47 项通过。接入后分别通过 36、169、47 项。设置读取 7 项移到共享库，原手动刷新 2 项由[共享接口 10 项](../../crates/rssr-presentation/tests/shell.rs)覆盖，宿主新增 2 项。各组有重叠。 |
| `cargo test --locked -p rssr-app --bin rssr-app -- a_startup_download_requests a_held_unknown_refresh` | 在接入前先加测试。脚本后端返回“已下载、未能记录”时测得设置读取 3 次，期望 2。移除启动回调的额外读取后 2/2 通过。另一路挂起刷新、点击三次、排队重读再释放未知回执，刷新一次，代次推进一次。未连接实际 WebDAV。 |
| `bash "$R/ci/client.sh"` | 独立 Cargo 工作区，`cargo run --offline --locked` 直接调用共享库。验证合并、立即读、重复提交、旧计时器、设置读取、启动同步、恢复优先级与草稿。默认依赖树无 Dioxus、Tokio、rusqlite、rssr-api、application、infra。 |
| `cargo fmt --all --check`、`cargo clippy --workspace --all-targets --locked -- -D warnings`、`cargo test --workspace --locked --no-fail-fast` | macOS ARM64、Rust 1.100.1，工作区 1,446 通过、6 忽略。另用 `python3 scripts/check_rule_boundary.py entries entries_state feeds settings reader --target-dir target`，172 通过、1 忽略。 |
| `bash scripts/run_ci_local_container.sh`（参数见 `$R/ci/linux.sh`）、`wasm.sh`、`wasm-contract.sh` | Linux ARM64 八个包 Clippy、测试、五组边界与 deb 通过，含边界 1,611 通过、7 忽略。两平台总数分别扣除重复打印的时区子进程。四组 wasm Clippy、正式和演示依赖检查、14 组浏览器契约 116 项通过。 |
| `$R/ci/tools.sh`、`tools-volume.sh` | 矩阵 32、汇总 4、Node 24 工具 20、actionlint、打包与运行器测试通过。独立 APFS 卷内 `release-ui` 27/27。Cargo 仍提示工作区未使用的 `getrandom` 及 `block 0.1.6` 后续兼容性。 |

接入中有两项宿主测试报 `AlreadyBorrowed`。`if let` 中的 Dioxus 信号读守卫活到了写入处。改用 `with_peek` 取出决策，释放借用后再写。原失败、修复后定向和完整结果均保留。

### 正式 Web 与隔离宿主

- `bash "$R/ci/compare.sh"` 在相同 Chrome 159.0.8154.59、Playwright 1.64.1 下运行前后两套正式 release 页面及各自的 `rssr-web`。1536 和 390 px 观测一致。脚本连续派发 focus、visibilitychange 和 online，设置、列表引导和列表查询各一次，零写入。挂起本机 HTTP RSS 响应，点首页三次，仅发出一次刷新 POST。释放后出现“新增 1 篇文章。”、新标题和一轮重读。状态区为 `role=status`、`aria-live=polite`，未实听。
- 单独拦截刷新请求，用畸形 202 空对象注入未知结果。上次成功的计时器没有清掉仍在刷新的状态。未知与事件合并后各读一次。再次主动提交，内容相同的新提示跨过上次的 6 秒期限后仍在，随后恢复空闲。两次主动提交共两次请求，无自动重发。这段仅验证客户端对故障响应的处理。
- `bash "$R/ci/web.sh"` 运行 `scripts/run_ui_workflows.sh workspace` 和 `scripts/run_server_web_regression.sh`。默认、Amethyst Glass、主题矩阵、订阅冒烟分别通过 419、198、3、6 项。`--suite acceptance --long` 通过 30 场景、142 检查，覆盖登录恢复、重载、草稿不可写、延迟或中断离开、后续编辑与未知写入重读。`bash "$R/ci/pages.sh"` 新抓取 2 源 6 篇并通过演示检查。
- `bash "$R/ci/mac-retry.sh"` 在 macOS 27.2.1 ARM64 实窗跑 P03、P04。首次 `mac-window` 遇到锁屏，解锁后同一二进制通过。`bash "$R/ci/gtk-build.sh"` 在 Linux ARM64 容器的私有 X11、D-Bus 和 WebKitGTK 实窗跑 G01、G02 通过。均使用隔离资料库。
- `bash "$R/ci/mac-feed.sh"` 和 `gtk-feed.sh` 额外比较两个版本的实际原生窗口、HTTP 请求和 SQLite 只读结果。首次 Mac 试验错误假设启动不会请求订阅，候选在首次点击前已发出请求，该组前后数据均弃用。核对 `LocalBackend::auto_refresh_loop` 后，四次正式对照均先等启动 304 和抓取时间落库。挂起手动请求，再点一次仍在刷新且只发一次。放行 200 后窗口出现新增提示与 `Shell Receipt 873`。下一次手动刷新返回 400，错误跨过旧提示期限后仍在，到期消失。按该标题读库，四组都是 0 → 1 → 1。
- `bash "$R/ci/android.sh"` 构建 ARM64。打包样例、测试 APK、临时签名 release APK 内 `libmain.so` 摘要相同。`android-stable.sh` 在 Pixel 5 AVD、Android 15 / API 35、WebView 124.0.6367.219、LatinIME 上运行。首轮 `back` 冷启动等列表就绪 30 秒超时，尚未进入返回断言。保留 `android/stable/android/back/` 失败报告和截图。`android-back.sh` 在新 AVD 仅复跑 `--suite back`，同包、同脚本和原时限通过。单套判分因其余报告缺失返回 1。用补跑的 `back` 和首轮其他五套报告重新判定，B01–B11 通过。首轮超时原因未定。
- `bash "$R/ci/verify-matrix.sh"` 以代码 SHA 分平台执行 `scripts/check_ui_feedback_matrix.py`，五份报告没有证据错误。**自动化 56/60**，Web 40、Pages 1、macOS 2、Linux 2、Android 模拟器 11。Windows W01–W04 缺宿主，未执行。上述成绩包含同候选补跑。

### Android 正文轻触 B08

本候选自动化 **1 次，未复现**，物理触摸 0 次。`android/stable/android/reader/acceptance.json` 的 `reader:100`、393 CSS px、动画倍率 0。Esc 后焦点从输入框回搜索按钮。约 99.9 ms 后按下段落 (196.55, 365.20)，搜索已关闭，同一指针抬起后有一次可信 click。点击时无选区，焦点进入正文，滚动差为 0。约 398.7 ms 时仅一次转为隐藏。该进程 IME 日志记录两次显示和两次隐藏，未对齐两个时钟，也没有独立的覆盖层历史。返回测试冷启动超时未走到正文，未计入尝试。

### 手工验收

**0/6，以下各项均未执行、阻塞。** 本轮缺真机实操、实体输入或人工实听。按[矩阵](../testing/release-ui-coverage-matrix.md#原生-ci-与实机留证)固定同一代码 SHA、安装包 SHA-256、设备、系统、WebView、读屏或输入法版本。逐项记操作、可听可见反馈、录音录像时间点与结论。

| 顺序与状态 | 最短操作和预期 |
| --- | --- |
| H03 TalkBack 未执行 | 实体 Android 单指浏览并双击开目录，系统返回听回焦。选来源听名称、选中与摘要。清空刷新间隔并修正，听错误和新值。做共用阅读，再验首页双返。 |
| H05 物理边缘未执行 | 同机关读屏，手势导航和最大字号，横竖屏各从长文中部滑到两端。聚焦文末链接，逐点上一未读、已读、收藏、下一未读，核对落点、文字、焦点和安全区。大图边缘返回只关图并留在原段，再验首页双返。 |
| H01 VoiceOver 未执行 | macOS 选两个来源，听名称、状态和数量。走目录首尾，Esc 回焦。清空刷新间隔，修正后旧错误消失。做共用阅读。 |
| H06 实体键盘与中文输入法未执行 | 搜索和订阅编辑中拼音组词、左右选词、Esc 取消，查询与文章不变。重输选词提交，核对汉字与结果。关闭编辑后阅读页按 J 只切一篇。 |
| H02 NVDA 未执行 | Windows 用 Tab、Shift+Tab、空格选一行，回全选听半选。两种模式核对来源、窄屏目录边界和 Esc 回焦，修正刷新间隔错误。做共用阅读，留语音查看器记录。 |
| H04 Orca 未执行 | Linux 桌面切换阅读和焦点模式，听来源、目录、Esc 回焦、字段错误与修正。取消主题文件选择，听反馈并确认草稿保留。做共用阅读。 |

H01–H04 共用阅读为轻点收起两栏，按顺序找到已读与收藏，听名称和按下状态，各激活一次只切一次，再回原段续读。H03、H05 在干净首页返回，听到或看到“再按一次返回键退出”，5 秒内再次返回，最近任务无卡片，启动器重开回首页、无旧提示、收藏仍在。完成后恢复系统设置。

## 结果

本地完成第 11 项。共享层可单独调用，应用沿用既有交互。未推送、合并、转 Ready、发布或修改仓库设置。

## 风险与后续事项

- 未覆盖 Windows、其他 Android ABI、真机和人工辅助技术。若 Android 冷启动再次超时，先保留第一个窗口、页面就绪状态和同 PID 启动日志，再区分渲染、加载和驱动等待。
- B08 根因未知，未改触摸交互。下次从[触点脚本](../../scripts/browser/android_search_tap.cjs)和 `$R/android/emulator3/ime.log` 的记录格式出发，同包同设备同段落同时记录搜索、输入法、焦点、遮挡、选区、按下、抬起、取消、click 和工具栏状态。先配对成功与失败轨迹，锁定最小失败用例后再修。

## 给下一位 Agent 的备注

建议接续[第 12 项](../design/native-shared-logic-inventory.md)。先用[命令轨迹](../../crates/rssr-app/src/ui/runtime/characterization.rs)固定[外壳命令](../../crates/rssr-presentation/src/commands/runtime/shell.rs)的后端调用顺序、开库失败、启动目标与错误分派。复用已建立的 `Backend` 或打开失败结果，把 [AppRoute 映射](../../crates/rssr-app/src/ui/shell.rs)留在宿主。先验证重读零写入，不扩展对外命令契约。
