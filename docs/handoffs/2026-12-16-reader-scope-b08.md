# 阅读器标记回执作用域与 Android 搜索后点按

- 日期 2026-12-16
- 作者 Codex
- 分支 `codex/reader-scope-b08`，沿用工作树 `~/.codex/worktrees/reader-body-status/RSS-Reader`
- 起点 `1446f66849ce88e747eefbf531989c004fbd02aa`
- 代码 HEAD `fcfe1e1bee9fd80960611458dc79649b40fe92f8`。交接、索引和[逐次实测数据](../testing/evidence/2026-12-16-reader-scope-b08.json)另作本地文档提交。
- 相关 tag / release 无
- 状态 `validated`，限本机下述范围。新 Windows 宿主、实体手机和人工验收仍待执行。

同日续验见 [Windows 阅读器回执与文件路径输入](./2026-12-16-windows-reader-input.md)。下文保留本次交接时的状态。

## 工作摘要

Windows 旧日志中的阅读页作用域警告可在 macOS 和 Rust 测试中重现。修复后，macOS 同操作从 5 条降为 0，旧访问回执仍由应用通知并重读。Android 模拟器复现一次搜索关闭后点正文未收栏。另用受控实验确认，自动化逐条等待 CDP 回执会把轻点拉长到产品允许的时间之外。修正测试驱动，保留产品轻点、滚动、选字和焦点规则。

## 影响范围

- 生产改动仅在 `crates/rssr-app/src/pages/reader_page/session.rs`。各宿主共用该回执路径。共享 Rust 规则、布局、产品手势、数据库、公开命令和设置面板均未改。
- 验收涉及 Windows W02、Android B08、共用点按函数的返回和阅读流程，以及 CI 的 Chromium 回归与输入法日志留存。
- 复核远端 `main@9cb28cc3`、[草稿 PR #85](https://github.com/Develata/RSS-Reader/pull/85) 的 `e605263e` 和合并候选 `7c2dc349`。[CI](https://github.com/Develata/RSS-Reader/actions/runs/48980543156) 和 [Pages](https://github.com/Develata/RSS-Reader/actions/runs/48980543158) 成功属于该 PR。原分支、工作树和主检出在途内容保留。无推送、合并、发布或远端工作流操作。

## 关键变更

| 提交 | 变更 |
| --- | --- |
| `c8c72c61` | 先补[阅读回执边界](../design/reader-rendering-boundary.md)。应用等待写入，回执到达后进入原信号的 `origin_scope()`，同步检查存活与访问代次并分发。无效访问回到应用作用域通知和重读，保留原信号失效和编号复用保护。 |
| `dfb8f154`、`00fa91b4` | Windows 调试进程开启对应警告。W02 检查同一日志行上的阅读页和 `__copy_value_hoisted`，绑定日志摘要。缺失、空白日志也无法通过，不连带否定 W04。 |
| `3a05cb93` | B08 记录焦点、搜索、输入法、视口、覆盖层、命中、指针和事件时间，并复核移动、选区、取消及工具栏变化。新增 Chromium 受控回放。 |
| `fcfe1e1b` | 先补[矩阵的轻点约定](../testing/release-ui-coverage-matrix.md)。在同一 CDP 会话顺序发出 touchStart 和 touchEnd，再等待两份回执，另记发送和回执时间。拖动仍逐步发送。单击不补发，不放宽 450 ms 上限。 |

## 验证与验收

下文 `A` 为 `target/reader-diagnostics-20261216`，`R` 为 `target/reader-tap-20261216`。两轮源码分别为 `3a05cb9362460d9221ff1854a27d253659f9b5ea` 和 `fcfe1e1bee9fd80960611458dc79649b40fe92f8`，分别记录。首次本机默认 dx 0.7.10 的产物保留在 `A/dx-0710`，实际验收使用 dx 0.7.9 重建的产物。

### 标记回执

1. 旧证据为 [309e3cfc 的六端验收](./2026-12-16-presentation-matrix-replay.md)。当时按原规则 60/60。Windows 日志 24 条均由阅读页 `mod.rs:31` 创建的信号在根任务 `session.rs:161` 执行 `try_peek` 触发。此次用新判分器单独读旧 Windows 包，只有 W02 无效。保留旧记录，不把旧成绩转给新候选。
2. 修复前原有阅读页测试 39 项通过。增加跟踪断言后 4 项失败，涉及在页写入、切篇、重入和卸载。修复后 40 项通过。见 `A/{baseline-rust,red-hoists,green-hoists}.log`。修复尊重应用任务的寿命，未屏蔽 Dioxus 警告。
3. macOS 27.2.1 arm64，分别启动已核 SHA 的旧二进制和新构建，以独立 HOME、测试库、窗口和进程日志操作。锁住文章 72 的收藏写入及旧图请求，切到 71，再返回已更换正文的 72。释放后外壳显示“已收藏当前文章。”，新阅读页保留新正文，无旧图弹窗。再操作已读 0→1→0、收藏 1→0→1，每步显示与只读 SQLite 连接一致。旧版 5 条警告，新版 0 条。两版另有隔离夹具地址不可达的刷新警告。见 `A/mac-old/round1` 与 `R/mac-new/round1` 内 `results.json`、`race/app.log`、快照和截图。
4. 新 Windows 未执行。复验包 `R/RSS-Reader-Windows-reader-fcfe1e1b.zip` 内含完整 Git bundle、提示和独立检查脚本。已验证 bundle、裸仓 HEAD、Git 对象、ZIP 逐文件内容及检查脚本正反夹具。Windows 需用该 SHA 的 dev 构建、隔离资料库、真实 WebView2 跑 W02 和 W04，回传两宽度断言和同进程非空日志。

### Android B08 取证

- 两轮均使用全新 Pixel 5 模拟器，Android 15 API 35，arm64-v8a，1080×2340，440 dpi，WebView 124.0.6367.219，LatinIME，393 CSS px。测试包 `io.github.develata.rssreader.backpolicytest`，每组独立进程和 100 篇夹具。分别构建并核对宿主 APK，两轮 SHA-256 均为 `233cdb6d7a9504244d4ca4d8f53f8981cd7f67d4c922c23ee29403ecbf1423e0`。各轮发布包和测试包中的 arm64 库摘要均为 `fcdc0e0881d5ec1e50f855dfe2614167afb9cfc19aa88347f110b9f604f08499`。未执行发布包退出流程。
- 路径为打开 `reader:100`，搜索输入“j 阅读”，清空后按 Esc，单点第 9 个非空段。提前点按组只等搜索消失、回焦、滚动定位及命中确认。正式脚本检查上下栏的状态、透明度和实际命中。每次只统计真正送达的点按。操作次数不等同于独立设备样本。
- 原始轨迹在 `{A,R}/android/diagnosis/<组>/process-01/visit-*/trace.json`，相邻进程目录含 `identity.json` 和 `ime.log`。正式轮在 `android/formal/android/reader/acceptance.json` 和 `android/formal/processes/reader/ime.log`。失败现场、对照和输入文件已先固定，`A/repro/b08.sha256` 的 40 个文件均复核通过。

| 情况 | 原驱动 A 收栏 / 实点 | 新驱动 R 收栏 / 实点 |
| --- | --- | --- |
| 正式 B08 | 1/1 | 1/1 |
| 补充关闭动画 | 3/3 | 1/1 |
| 1 倍动画，常规点按 | 3/3 | — |
| 先用系统返回收输入法 | 3/3 | 1/1 |
| ADB 系统点按 | 3/3 | 1/1 |
| 1 倍动画，搜索消失立即点 | 4/5 | 6/6 |
| 带发送计时的零附加延迟对照 | 1/1 | 1/1 |
| 仅延迟交给驱动的按下回执 520 ms | 0/1 | 2/2 |

1. **未加延迟的失败**。A 的 `early1/visit-01`（PID 3850）与 `early2/visit-01`（PID 4103）均从搜索框回到搜索按钮，按下和抬起命中同段约 (196.55, 365.20)，同一主触点 6，click 次数 1，焦点转入正文，滚动位置 1316，无遮挡、选区、移动或取消。前者事件时间 13535.9→13997.8 ms，跨度 461.9 ms，等待 5 秒仍可见。后者 13242.7→13273.5 ms，跨度 30.8 ms，约 319 ms 后收栏。首次失败即中止该组，未点的第二次不计入。
2. **解释边界**。按进程用设备时间对齐 ImeTracker，失败时 onHidden 比按下回调早 241 ms，成功对照晚 265 ms。成功记录两种顺序都有。按下监听本身在失败时比事件时间晚了 241.4 ms，不能把回调时间当作原始触摸时刻。产品按事件时间判定，超过 450 ms 后不启动 280 ms 延迟切栏。旧候选 `8df9e667` 的 738.1 ms 记录仅用于规则回放，未计入本轮次数。
3. **可重复的原因**。用 `delay.cjs` 包装 CDP 会话，只延后按下指令已返回的 Promise，不改页面或时间戳。A 的零延迟对照事件跨度 112.5 ms，能收栏。增加 520 ms 后两次发送间隔 537.435 ms，页面跨度 566.5 ms，复现未收栏。R 在相同条件下两次发送相隔约 0.08 和 0.09 ms，页面跨度 0 和 0.1 ms，均正常收栏。A 的自然失败未记录 CDP 回执时刻，不能断言那一次全部延迟来自哪里，更不能推断真实手指时长。
4. **最小回归**。以可控 Promise 挂起按下回执，旧助手无法及时发出抬起。新助手先后发出两条指令再等回执，任一失败都会报告且不会重发。另用 Chromium 加载生产监听器，按实测时间回放成功与超时，覆盖 450 ms 边界、拖动往返、取消、选字、焦点和切篇。这些受控测试不计入上表。

### 自动化验证

- Rust 1.100.1，`cargo fmt --all --check`、`cargo clippy --locked -p rssr-app --all-targets -- -D warnings`、`cargo test --locked -p rssr-app` 通过。458 项通过，2 项手动性能测量按原配置忽略，不重复计入子进程。独立 `python3 scripts/check_rule_boundary.py reader --target-dir target` 44 项通过。
- `actionlint .github/workflows/ci.yml` 通过。Python 3.13.18 的 `scripts/check_ui_feedback_matrix.py` 核对 66 行定义，`test_ui_feedback_matrix.py`、`test_ui_matrix_summary.py` 分别 33、4 项通过。Node 24 的 CI 工具组 20 项通过。Node 22.24.0、Playwright 1.64.1 的 `node --test scripts/browser/reader_tap_timing.test.cjs` 通过 2 个驱动测试和 13 个 Chromium 子场景。
- `bash "$R/ci/wasm.sh"` 与 `bash "$R/ci/android.sh"` 所记命令覆盖正式和演示 wasm Clippy、依赖边界、正式 Web 打包、Android 交叉检查及打包。独立的本地脚本需使用对应环境路径。构建中有既有工作区依赖、平台死代码及 Gradle 警告。
- `node scripts/browser/rssr_reader_host_acceptance.cjs` 接正式同源服务 `dev-fcfe1e1bee9f`，Chrome 159.0.8154.59 在 1280 和 390 CSS px 共 16 项通过。切篇、已读和收藏、正文回退、可见错误和未知结果、旧图、重开后通知和独立读回均通过。两次预设 503 独立记录，未见其他控制台或页面错误。
- `python3 scripts/native_ui/host.py android … --suite reader --suite back` 在 R 通过 B01、B02、B03、B08，13 个矩阵必需断言。另 7 项未选，总判分按设计退出 1。用 `scripts/check_ui_feedback_matrix.py --profile android` 指定完整 SHA 重判并以 `cmp` 核对一致。AVD 管理器曾报告镜像的 devices.xml 缺失，设备实际启动后核对了系统、屏幕、WebView 和包。A 的系统点按组留有一次 UiAutomation 进程（PID 3658）Bad file descriptor，已核对该 PID 属于 uiautomator，应用 PID 3547 的 3 次轨迹完整。R 的 crash 日志为空。

### 人工验收

H01 VoiceOver、H02 NVDA、H03 TalkBack、H04 Orca、H05 物理边缘操作、H06 实体键盘与中文输入法均未执行，0/6。未连接实体 Android，实体触摸尝试 0 次。macOS 自动操作不计作读屏，模拟器中的 LatinIME 和 ADB 不计作人工输入。[最短人工步骤](./2026-12-15-windows-shared-closeout.md#人工验收)沿用，需绑定实际安装包与新 SHA。

## 结果

- A 的 19 次未附加回执延迟的点按中有 1 次失败，另做 1 次延迟实验也失败。R 的常规和提前点按 11/11，延迟实验 2/2，共 13/13。新驱动下页面事件跨度为 0–146.1 ms，不能据此保证任何负载下都不会超时。
- 本轮交付为本地修复、自动化回归和定向实测。没有对新 SHA 宣称 60/60，也没有批准发布。

## 风险与后续事项

- 先将 Windows 复验包传到 Windows 主机，按包内 `PROMPT.md` 执行。旧 Windows 证据、Mac 原生复测或浏览器结果均不能替代新 W02/W04。
- 在可调试的隔离 Android 安装包上，按[矩阵 B08](../testing/release-ui-coverage-matrix.md)从同一段落复测。若手指单击失败，先留原始失败，固定应用 SHA、APK、设备型号、系统、WebView、键盘版本和进程。同步录屏并保留同进程 ImeTracker、搜索与焦点、覆盖层、落点和事件时间，随后补一次同条件成功对照。实体操作没有 CDP 发送间隔，不能套用驱动结论。
- 最有价值的新反例是按下到 click 不超过 450 ms、位移不超过 8 CSS px、无选区和取消、搜索及对话框已关闭、访问未切换、焦点未回到受保护控件，等待 280 ms 后工具栏仍可见。出现时先核对计时器执行和双栏实际命中，保留可重放轨迹，再决定是否动产品逻辑。

## 给下一位 Agent 的备注

- 代码入口为 [阅读器会话](../../crates/rssr-app/src/pages/reader_page/session.rs)、[生产手势监听](../../crates/rssr-app/src/pages/reader_page/webview/reading_controls.js)、[驱动](../../scripts/browser/reader_controls_scenarios.cjs)、[逐事件记录](../../scripts/browser/android_search_tap.cjs)、[最小回归](../../scripts/browser/reader_tap_timing.test.cjs)。日志比对要区分 Node 发送时钟、页面事件时间、页面回调和设备墙钟。
- 本机 `R/reader-evidence-fcfe1e1b.zip` 含两轮轨迹、IME 日志、失败截图、对照、定向回执和本地审计脚本。重新打开并核对清单中 169 个文件，ZIP SHA-256 为 `8555977bd3d08d481de45ed10922e8c7ef47626355a886ac5ad2ab548538b019`。Windows 复验包 SHA-256 为 `cb35984b0e0f28f3ca8613f9eacfff948a1656e309d9ee86ca100713fede483d`。两包保存在本机，未随源码提交。
