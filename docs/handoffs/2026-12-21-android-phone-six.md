# Android 真机冷启、搜索点按与六端重判

- 日期 2026-12-21，Codex，分支 `codex/android-reader-followup`。
- 构建候选 `1a0c7f5a0cfa511adc65d92b3ca2c1b0599c3891`，源码树 `4fb161f159827507fbd2e6dcb9bbb054b8fe295e`。主线基点 `89d43a1ef83af7ef16575ea9826f75bd763f40e6`。
- 交接前 HEAD `1e73bb6c2ab69166f3b4f320ed2b2d11655f8562`。断言 `e2a31a16` 和已装包驱动 `1e73bb6c` 均未改变产品或矩阵判分器。本文与摘要单独提交。无新 tag 或发布。
- 状态 `validated`，仅指该候选本地自动化。[机器摘要](../testing/evidence/2026-12-21-android-phone-six.json) 记录包及回执摘要、时间和命中明细。

## 工作摘要

在手机上验证[确认退出后的冷启修复](2026-12-21-android-startup-wake.md)，首启和两次重开都进入空库首页。六端自动化 60/60，271 个断言。手机另有 4 次同段命中且正确收栏，但没有捕获按下时视口仍收缩的严格窗口。另发现打开搜索时的真实跳位。

## 影响范围与关键变更

- Web A02 先记录手机顶栏贴边、收起按钮随文章标题对齐的契约。旧断言拿两个不同的参照物比较。两套主题 360 px 宽时展开占满并贴顶，收起按钮 x=21，与标题左边缘相同，尺寸 44 × 44。1280 px 下两套主题分别以 x=149、129 对齐。修正 `rssr_small_viewport_assertions.mjs` 后两套完整流程重跑，未改页面。
- 新增[已装隔离包重开](../testing/android-installed-relaunch.md)和 CI 守卫测试。脚本只接受指定测试包名和已知摘要，检查用户、锁屏、桌面、进程、任务、前台及正常退出，不安装、不清空、不强停。首次校验因路径内的 `~~` 在启动前停止，补足合法路径回归后复跑。
- Windows 通过私有增量包核对源码树。手机和 Windows 回执按清单校验。原始设备日志留在隔离目录，仓库仅存摘要。

## 验证与验收

### 自动化验证

| 平台 | 实测 | 入口和结果 |
| --- | --- | --- |
| 正式 Web | 40/40，207 | dx 0.7.9 发布构建、本地 rssr-web、隔离 SQLite，Chrome 159.0.8154.110、Node 22.24.0、Playwright 1.64.1。运行 `bash scripts/run_ui_workflows.sh web` 和按组复跑 `bash scripts/run_server_web_regression.sh --skip-build --suite regression` |
| Pages | 1/1，4 | 本地 pages_snapshot，`dx build --platform web --features pages-demo --base-path /RSS-Reader`，prepare_pages.py 和 test_pages.sh |
| macOS | 2/2，2 | 27.3 arm64 WKWebView，`python3 scripts/test_macos_ui_workflows.py` |
| Linux | 2/2，2 | Debian bookworm x86_64，WebKitGTK 2.50.6，非 root，`xvfb-run -a dbus-run-session -- bash scripts/native_ui/run_linux.sh`。离线缺包后使用锁文件构建，portal 警告保留 |
| Android 模拟器 | 11/11，35 | Android 15 API 35 arm64，WebView 124.0.6367.219，`scripts/native_ui/android_package.py`、`scripts/native_ui/host.py android`。B07 正常进入系统面板，首装为空库 |
| Windows | 4/4，21 | Windows 11 26H2 26300.10251，WebView2 159.0.4402.72，1280 和 390 CSS px，`scripts/native_ui/host.py windows`。W03 英文 0809 取消、中文 0804 选择，Edit 1148 内 Unicode 路径逐字相符，无斜杠替换。未观察到 Dioxus 作用域警告 |

- Web 为同一构建分组结果。Chrome Headless Shell 156 的后台标签页和旧布局断言失败，完整 Chrome 出现三次 Input.dispatchTouchEvent 超时及一次后台状态时序不符。保留旧记录，超时值不变。最终只取 Chrome 159 的整组原始文件，工作区、主题矩阵、首次订阅、长任务来自 final，默认主题来自 nav-mac-2，Amethyst 来自 chrome。超时原因仍待确认。
- Mac 使用 `python3 scripts/check_ui_feedback_matrix.py` 对 Windows 原始回执重判，仅转换 CRLF 后与 Windows 一致。六端精简包 `target/review/six-1a0c7f5a/six-replay.zip` 共 147 项。解压后从该候选 git archive 取出脚本、矩阵、界面源码和主题 CSS，运行 `python3 scripts/summarize_ui_matrix.py --commit 1a0c7f5a0cfa511adc65d92b3ca2c1b0599c3891 --evidence raw --pages raw/pages --output again.json`，与原汇总逐字节一致。首次重放漏带主题 CSS，P03/P04 未通过，补回固定源码文件后通过。
- Node 已装包、任务及点按计时回归 54/54，CI 捕获与守卫组合 35/35，存在重叠。Python test_ui_feedback_matrix 52/52、test_ui_matrix_summary 7/7，actionlint 检查 ci.yml 通过。

### 真机和模拟器专项

- 小米 2201123C，Android 15 API 35，WebView 157.0.8103.50。Cold 1A 空库 R8、Tap 1A 隔离调试包、模拟器宿主的 libmain 摘要相同。Cold 全新安装后冷启，看到完整空库和工具栏，返回一次出现提示，再返回结束，随后从桌面重开两次并重复。PID 12698、16224、22833，任务 7018–7020，均先有未就绪采样再完整呈现。进程 EXIT_SELF 0、任务移除，至少 1.5 秒后复查不变。手机系统帧留 Windows，Mac 复核结构化观测、帧摘要及日志判定。未用旧 APK 的结果补数。
- Tap 首开前修复夹具传输在 0x1a 的截断并核验。PID 24200，非空中文及英文，单次 Escape，保留焦点、移层、IME、命中、click、滚动与两栏。P1–P8 瞄准时视口偏移 298.18，按下归零，均收栏但未命中原段。Y1–Y3、Z1、T1 共 5 次在准备阶段中止，未发测量触摸。Y3 不输入也发生段落中心从 259.96 到 1001.78 的跳位，约 125 ms 后视口才收缩。Z1 初始未在顶部。T1 将可聚焦的阅读区祖先误认成交互元素，离线保护测试 8/8 后限定检查范围。
- T2–T5 仅在搜索前回顶，随后不滚动。由候选 `android_search_timing.search_timing` 独立重判，4/4 先回焦再移层，按下、抬起、点击均命中同段，工具栏只隐藏一次，草稿读回一致。回焦至移层 46.5–56 ms，移层至按下 6.5–9.2 ms。输入法处于收起中，瞄准高度 520，按下时均为 818.18。12 次触摸中严格窗口为 0 次。5 次准备失败不计触摸。
- 模拟器 B08 矩阵两次和系统输入、CDP 各六次，共 14/14 命中并收栏，补测 12/12 再点唤回。7 次先回焦，IME 收起中 8、已隐藏 5、时间不明 1，按下时均未见视口收缩。矩阵退出 4 次、R8 连按与分开返回 12 次、系统界面树观测 8 次（含 4 次回桌面再恢复）、同一 Cold APK 复用脚本两组各两次，共 28 次正常退出。已装包复用脚本仅在专用模拟器运行。

### 手工验收

H01 VoiceOver、H02 NVDA、H03 TalkBack、H04 Orca、H05 实体边缘手势、H06 实体键盘与中文输入法全未执行，0/6。文件面板自动化不折算人工结果。

## 结果、风险与后续事项

两种历史 SIGSEGV（RenderThread 的 WebViewFunctorManager::destroyFunctor 和 Thread-6 的 libwebviewchromium.so）均未再现。没有证据表明已根治。继续保留每个退出 PID 对应的任务、退出原因、崩溃缓冲区及延迟复查。若出现异常，先固定故障线程和堆栈。B08 尚未证明有效点按会漏收栏。

## 给下一位 Agent 的备注

优先看 `codex/android-reader-search-position` 的回归 `b3ff253a` 和修复 `d1f21be0`。它们改变了实际候选，需要独立验收。保留原工作树和手机已装包。若 MIUI 要求安装确认或解锁，由机主处理，勿更改系统保护。
