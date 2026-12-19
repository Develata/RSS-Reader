# 小米真机退出、启动与 B08 搜索后点按复判

- 日期 2026-12-19，作者 Codex，真机操作由 Windows Codex 执行，Mac 收件复判。
- 分支 `codex/android-exit-lifecycle`，交接前 HEAD 与验收脚本提交 `3241c48ae854226a20c4531a176ad7a083dbe97e`，起点 `385ce816`。
- 产品候选 `ce7818ea0c34403024b3cdca08409ba93616f9eb`。无 tag 或发布。
- 状态 `validated`，仅限所列自动化。见[逐项结果及摘要](../testing/evidence/2026-12-19-android-phone.json)、[此前安装受阻与模拟器对照](./2026-12-19-android-startup-touch.md)和[旧故障及六端验收](./2026-12-18-webview-exit-six-hosts.md)。

## 工作摘要

安装阻塞解除。小米真机退出 6/6，原版与修订版驱动各跑一次完整 B08，分别 5/5。未复现两种 SIGSEGV、持续未就绪或已关闭搜索且有效点击原段却不收栏的问题。实测能解释两次正文触摸落空，也能区分软键盘收起与搜索关闭。只修订自动化驱动、回归用例和文档。

## 影响范围

- 小米 2201123C，Android 15 / API 35，Google WebView 157.0.8103.50，阅读器宽 392 CSS px。退出用不可调试 R8 隔离包 `io.github.develata.rssreader.fieldce78r8`，阅读器用调试隔离包 `io.github.develata.rssreader.fieldce78`。两包复用固定构建的 arm64-v8a `libmain.so`，逐包核对 APK 摘要。包名、签名与原矩阵不同，不能替换原矩阵整包回执。
- 真机只操作本次隔离包，保留原有安装。调试包内使用 100 篇夹具。首次 Windows 二进制标准输入在首个 0x1a 处截断，1,273,856 字节只到达 8,137 字节。校验失败，未启动。改用 Base64 经 `run-as` 解码，核对 SHA-256 和完整读回后才启动。两份准备记录均保留。
- 从候选到本轮未变更应用、资源、依赖或构建逻辑，本批未改工作流、设备设置、原工作树或 PR #85。未发布或触发远端 CI。
- 远端 `main@9cb28cc3`，PR #85 仍为 Draft，HEAD `e605263e`，合并候选 `7c2dc349`。现存 PR 本地工作树停在 `f346f4f8`，已原样保留。本次真机包不代表该 PR 的合并候选。

## 关键变更

按[矩阵](../testing/release-ui-coverage-matrix.md)先约定取样与失败条件。[触摸驱动](../../scripts/browser/reader_controls_scenarios.cjs)在同一次取样中获取段落中心、命中和可视视口。以布局坐标做 DOM 命中检查，分别减去可视视口的左、上偏移后发送 CDP 触摸，保留 `searchTap.aim`。中心落在可视范围外即停止，不换点、不补点。桌面鼠标继续使用布局坐标。

[观察器](../../scripts/browser/android_search_tap.cjs)区分 Escape 按下和抬起，记录视口滚动、尺寸及两轴偏移。保留按键及触摸时序，不记录输入内容。新增[浏览器回归](../../scripts/browser/reader_tap_timing.test.cjs)和[离线判分反例](../../scripts/test_ui_feedback_matrix.py)。沿用[既有判据](../../scripts/android_ui_evidence.py)，未添加按键兜底或延迟。

## 验证与验收

### 真机启动与退出

Windows 端以指定设备在独立目录执行 `node field-exit.cjs exit-01 release 6`。每次冷启动仅发一次启动意图，等原进程在前台、首页出现“文章”且没有旧退出提示后再按返回。Mac 对逐次启动记录、任务、同 PID 的退出信息和日志重新调用 `active_task`、`removed`。三种路径各两次。

| 路径 | PID / 任务号 | 结果 |
| --- | --- | --- |
| 首次返回见提示，Home 后恢复同一任务，再依次返回 | 20011 / 6997、2263 / 7000 | 2/2 |
| 连续两次返回，中间不插查询 | 14220 / 6998、3455 / 7001 | 2/2 |
| 首次返回后确认原任务仍在前台，再返回 | 16905 / 6999、3952 / 7002 | 2/2 |

6 次冷启动首次采样均为 2 个本包节点，仅见 WebView 外壳。下一次均为 33 个节点、首页就绪。就绪采样耗时 6,726–11,703 ms，含层级读取开销，不能作为首帧耗时。两次热恢复首份层级均就绪，PID 与任务号未变。6 次退出均移除 Activity 与最近任务，系统记录 `EXIT_SELF`、状态 0。对应日志未见崩溃、FORTIFY 或 ANR。Windows 核对了 14 份 XML 和两张“再按一次返回键退出”提示截图。Mac 收到逐次读数、文件摘要和 OCR 结果，未重看原图、原 XML。本次没有覆盖 B09–B11 全套持久化断言。

### 真机 B08

固定调试进程 4375、`reader:100` 第 9 个非空段落。Windows 现场封装 `b08-repo.cjs` 调用仓库 `readerControls`，检查单击、滚动、焦点、关搜索后轻点与内容操作。原驱动 5/5。修订版只在独立目录替换两份已核验摘要的测试模块，一轮 5/5，页面及控制台错误均为零。两份回执在 Mac 分别通过 `search_tap` 和逐场景复核。修订版从 Esc 到按下 732 ms，按下至 click 0.3 ms，滚动差 0 px。开始时偏移为 298.18，实际采点和按下时已回零。

另有 16 条诊断轨迹，12 条有触摸、4 条无触摸，逐条复判与 Windows 一致。下表不含上述两轮 B08。

| 条数 | 对照和判定 |
| ---: | --- |
| 8 | 符合关闭搜索后同一段落有效点按，均收栏。其中独立现场驱动 6 条，含预收键盘再系统 Esc 及系统点按 1 条、CDP 稳定后 1 条、立即采样 4 条。这 4 次按下时偏移都已归零。 |
| 2 | 把布局 y=546.09 直接交给 CDP，偏移为 298.18、可视高度为 520。页面收到 y=844.27，超过布局高度 818，落在 HTML，无 click。 |
| 1 | 搜索保持开启时，改送 y=247.90 命中原段，工具栏保持可见。用于对照坐标。 |
| 1 | 沿用 Esc 前偏移的压力实验。按下、抬起命中，click 前偏移由 298.18 变为 0，点击落到另一段。虽已收栏，仍判失败。 |
| 2 | 键盘展开时首个系统 Esc 仅收到可信 keyup，键盘收起，搜索与输入焦点保留。没有点按。 |
| 1 | 早期只监听 keydown，未见按下且没有触摸，无法追认是否有 keyup。 |
| 1 | 先收键盘再发系统 Esc，页面收到按下与抬起，搜索关闭。仅核对按键。 |

**新增的非零偏移实机对照**单列 1 次。Windows 直接调用修订版 `observeSearchTap` 和 `tapVisible`，两份模块摘要与本地提交相同。先保持搜索与输入法展开，不发 Esc。实测偏移 298.182，段落中心 y=546.085，CDP 送出 y=247.903。按下、抬起与点击均落在原段。输入法随后收起，搜索仍在，两栏可见，滚动差 0 px。回到原文章列表位置。Mac 再次确认该条不能通过正式 B08。两次正式 B08、16 条诊断和本条对照合计有 15 条搜索相关触摸，另 4 条只有按键。10 条满足关搜索后有效点按的判据，均收栏。各组输入条件不同，不据此估算用户故障率。

### 自动化回归与重放

- Node 22.24.0、Playwright 1.64.1、Chrome 159.0.8154.110。显式指定本机 Chrome。原 `node --test scripts/browser/reader_tap_timing.test.cjs` 22/22。新增用例初稿有语法错误，修正后在旧驱动上分别因错坐标与缺少 Esc 抬起事件失败。改驱动后 24/24。另跑 `node --test scripts/browser/android_task_state.test.cjs scripts/browser/android_launcher.test.cjs scripts/browser/reader_tap_timing.test.cjs` 共 35/35。
- `python3 scripts/test_ui_feedback_matrix.py` 35/35，`python3 scripts/test_ui_matrix_summary.py` 4/4。`python3 scripts/check_ui_feedback_matrix.py` 核对 66 项定义、74 个字面入口。新用例随现有 CI 入口运行。
- `node scripts/browser/rssr_reader_host_acceptance.cjs` 使用已核对哈希的正式 Web 构建、服务器与隔离夹具。1280 和 390 CSS px 共 16/16，包括正文点按、滚动、焦点、内容、导航、快捷键、写入与恢复。
- 使用固定产品检出的 `installed_emulator` 装入隔离测试包，由修订脚本 `node scripts/browser/rssr_back_navigation_acceptance.cjs` 带 `--reader-only true --reader-host true` 执行。API 35、WebView 133.0.6943.137、393 CSS px，9/9，含 B08 5 项。离线判定通过。已核对模拟器测试包及端口转发无残留，并停止本次模拟器。
- **旧证据**仅在干净的 `ce7818ea` 检出用原判据重放六端，逐一运行 `scripts/check_ui_feedback_matrix.py --profile` 并核对原始回执。Web 40、Pages 1、macOS 2、Linux 2、Android 模拟器 11、Windows 4，共 60/60，267 个必需断言，`six-proof.json` 与原摘要逐字节一致。未重跑六端，未将本批专项计入旧分数。
- Mac 校验 `rssr-ce7818ea-phys-v2.tar.gz` 的 29,908 字节及 SHA-256，逐一核对 48 份文本与清单。另收修订版回执与坐标对照原件。私有本地归档 `RSS-Reader-ce7818ea-android-phone-20261219.zip`，SHA-256 `f3456e5059ee3117760728c1525aaf7c557cca415c999bf36fae3844123377f1`。解包后 76 项摘要全部通过。从本批脚本检出运行 `python3 -B "$EVIDENCE/verify_field.py" | cmp - "$EVIDENCE/verdict.json"`，重判逐字节一致。原始图像与层级保留 Windows，摘要见上方 JSON。六端全量证据仍在前次归档。

### 手工验收

本轮按约定只做真机自动化。H03 TalkBack、H05 实体边缘手势、H01 VoiceOver、H06 实体键盘与中文输入法、H02 NVDA、H04 Orca 均未执行，0/6。自动化输入不代替读屏实听或手指操作。

## 结果

已修正自动化轻点的坐标换算，保留系统 Esc 仅抬起和视口变化导致点击换段的失败对照。没有证据支持更改正文轻点、组词或搜索交互。仅作本地交接，不表示批准合并或发布。

## 风险与后续事项

- 旧包 `3cf8c379` 的两次 SIGSEGV 分别在 RenderThread 的 HWUI destroyFunctor 与 Thread-6 的 libwebviewchromium.so。前者访问 0x40，后者访问 0x0 且有 FORTIFY 和 EGL 记录。没有证据证明同根或已消除。若再出现，保留首份同 PID 的启动、Activity 销毁、退出信息、crash 缓冲与符号栈，按线程分开比较。
- 同一产品候选早先在模拟器的 PID 12805 连续 9 次未见首页，后 8 份层级停在 4 节点。真机 2→33 只证明本次等待后恢复。再遇未就绪时，在原 PID 仍占前台期间同步保存截图、首末层级与渲染进程，未发返回时不算退出样本。
- 仍缺搜索层已移除、按钮已回焦、触摸时偏移尚非零的完整命中对照。下一次优先在同一隔离包、文章与输入法下，分开记录关闭图标、系统 Esc 与 CDP Esc。对齐 `aim`、按下至 click 的命中、视口、焦点、覆盖层、工具栏变化与同 PID 的 ImeTracker。若全部满足而仍未收栏，先固化最小失败轨迹再修改产品。不把仅收到 keyup 归咎于具体输入法。

## 给下一位 Agent 的备注

先看包中 `verdict.json`、`received/updated.json` 与 `received/geometry.json`。对照 `received/physical/` 下的 `b08-probe-01/trace-03.json`、`trace-05.json` 及 `b08-offset-01/trace-01.json`。早期 `touch-cdp-01/trace-02.json` 错误文本截断，事件完整。现场脚本绑定原设备、包与 PID，仅供审计。仓库现有模拟器入口会重置隔离包，不能指向真机。
