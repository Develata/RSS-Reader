# Android 阅读器搜索框聚焦跳位与候选复验

- 2026-12-21，Codex，分支 `codex/android-reader-search-position`。分支起点 `1e73bb6c2ab69166f3b4f320ed2b2d11655f8562`。主线 `89d43a1ef83af7ef16575ea9826f75bd763f40e6`。
- 文稿与回归 `b3ff253a8fdf2f9e27fb139f4bae32492f8973bf`，产品修复、构建和验收候选 `d1f21be08760313aafeae2683096e71f7843a965`，源码树 `154db113f040147d5c30071449f4ad4dc1c0c843`。旧候选真机证据来自 1790451d，在此分支单独摘取为 6de38e3339。本文与新摘要另行提交，验收后的文档提交不计入构建。无新 tag 或发布。
- 状态 `validated`，范围限本地自动化。[结构化回执摘要](../testing/evidence/2026-12-21-android-search-position.json) 含 APK、矩阵原始回执和时间证据摘要。

## 工作摘要与影响范围

[旧候选真机回执](2026-12-21-android-phone-six.md) 的 Y3 记录了展开搜索时的正文跳位。小米 2201123C 上没有输入文字，段落中心先从 259.96 移到 1001.78 CSS px，约 125 ms 后键盘才改变视口。它会使预先选好的目标移出屏幕。关闭搜索后有效点按却没有收起两栏的故障仍未复现。

## 关键变更

- `docs/design/frontend-command-reference.md` 先规定打开和关闭搜索时应保留阅读位置。
- `scripts/browser/reader_controls_scenarios.cjs` 在 B08 重开搜索前读同段坐标。用触摸打开、确认聚焦，赶在下一步将段落重新居中之前断言偏移不超过 1 CSS px。旧流程的重新居中会掩盖故障。
- `crates/rssr-app/src/components/app_nav.rs` 限 Android 单篇阅读，输入框挂载时按现有唯一 ID 调用 `focus({preventScroll:true})`。Dioxus Desktop 0.7.9 的默认路径调用无参数的 `focus()`。其他页面和平台继续使用原有聚焦路径。未改手势、工具栏状态、搜索内容、数据结构或依赖。

## 验证与验收

### 聚焦对照

Android 15 API 35 arm64 专用模拟器，WebView 124.0.6367.219，隔离夹具，同一段落。首次诊断在阅读位置恢复完成前取样，准备条件不满足，未作为对照。

| 构建与动作 | 观察结果 |
| --- | --- |
| 旧 APK `1a0c7f5a`，同一 PID 2126 正常打开两次、记录默认调用两次 | 4/4 段落中心由 260.16 跳至 938.71。记录调用的两次变化均发生在 focus 调用内，关闭后仍跳位 |
| 同进程仅在诊断中改变 focus 参数两次 | 2/2 位置不变，键盘弹出。仅作定位 |
| 新断言配旧 APK，运行 `scripts/native_ui/host.py android --suite reader` | 按预期失败，重开前后段落顶边 309.26 → 986.35 |
| 候选原始 APK，运行 Android 全套 | 重开前后顶边均为 309.26，B08 通过 |
| 候选原始 APK，PID 7114，六次打开并关闭，无焦点替换 | 6/6 输入框聚焦且系统键盘显示，关闭后回焦按钮，三个采样点的段落中心均为 260.16 |

### 六端自动化

本轮 60/60，271 个必需断言。六端均从本次候选构建，沿用工具链和编译缓存。未借用旧矩阵回执。Android 和 Windows 分别核对了宿主产物、进程归属和源码，Windows 的构建标识环境变量未写入原生 EXE。

| 范围 | 结果 | 平台与实际操作 |
| --- | --- | --- |
| 正式 Web | 40/40，207 | dx 0.7.9，`dx bundle --platform web --package rssr-app --release --locked --debug-symbols false`，发布构建的 rssr-web、独立 SQLite 和本地夹具。Chrome 159.0.8154.110、Node 22.24.0、Playwright 1.64.1。运行 `bash scripts/run_ui_workflows.sh web`，含工作区、默认主题、Amethyst、主题矩阵、首次订阅及长任务。服务器 30 个场景全部通过，包括后台标签页超时。本轮正式 Web 一次完整运行通过 |
| Pages | 1/1，4 | 候选归档另建快照，`cargo test --locked -p rssr-infra --example pages_snapshot`、`dx build --platform web --features pages-demo --base-path /RSS-Reader`、prepare_pages.py 和 test_pages.sh。本地预览 |
| macOS | 2/2，2 | macOS 27.3 arm64，隔离 HOME，WKWebView，`python3 scripts/test_macos_ui_workflows.py` |
| Linux | 2/2，2 | Debian bookworm x86_64、WebKitGTK 2.50.6，Xvfb、D-Bus 中以普通用户执行 `bash scripts/native_ui/run_linux.sh`。保留 PipeWire、portal 关联父窗口及 X11 警告 |
| Android | 11/11，35 | dx 0.7.9 与 Gradle 构建，`scripts/native_ui/android_package.py` 和 `scripts/native_ui/host.py android`。B05、B07、B08、B09–B11 都通过 |
| Windows | 4/4，21 | Windows 11 26H2、WebView2 159.0.4402.72、1280/390 CSS px。文件焦点测试 26 项通过，`scripts/native_ui/host.py windows` 中 W03 真实面板用英文 0809 取消、中文 0804 选择，完整 Unicode 路径逐字相符，SQLite 独立读回正确。三个进程各 6 条夹具刷新警告，作用域警告 0 条 |

使用 `scripts/check_ui_feedback_matrix.py` 逐平台复核。Windows 回执只统一了换行符，其余五端均与原文件逐字节相同。运行 `python3 scripts/summarize_ui_matrix.py --commit d1f21be08760313aafeae2683096e71f7843a965 --evidence evidence --pages evidence/pages --output evidence/full.json`。提取候选的脚本、矩阵、界面源码和主题 CSS，在新目录解压精简回执重跑。汇总与原始 full.json 逐字节一致。

独立工作树下 `target/six/six-replay.zip` 共 140 个条目，SHA-256 `c4a4c533d124d143b6d8ec60735d5df44d922daabcdb857c98c4eed4b10c6f8f`。清单以外的条目都逐一验过摘要。`supplement/verified.json` 只补充搜索坐标、计时和进程证据，未计入矩阵。

### 专项与检查

- B08 模拟器从原始事件与 IME 日志调用 `scripts/android_search_timing.py` 重判。矩阵 2 次，系统输入和 CDP 各 6 次，14/14 首次命中原段并收栏，另测 12/12 再点唤回。空、非空各 7 次，非空 7 次均先回焦再移除搜索层。12 次 IME 收起中、2 次已隐藏，按下回调时均未见视口收缩。严格窗口仍无有效样本。
- 候选 Android 模拟器 24 次确认退出。矩阵 R8 和宿主各 2 次。R8 补测连续与间隔返回 12 次、采集系统界面树 8 次（其中 4 次首次返回后回桌面并恢复）。24 个独立 PID 都记录到 EXIT_SELF 0，任务移除，崩溃缓冲区为空。未复现白屏、RenderThread/libhwui 的 destroyFunctor 崩溃或 Thread-6/libwebviewchromium.so 的 SIGSEGV。没有足够证据断言两类崩溃已经消除。
- `cargo fmt --all --check`、`cargo check --locked -p rssr-app --target aarch64-linux-android` 和 `cargo test --locked -p rssr-app` 均通过，顶层结果合计 464 通过、两项手工测量忽略。主机 `cargo clippy --locked -p rssr-app --all-targets -- -D warnings` 通过。同一工具链下，`cargo clippy --locked -p rssr-app --target wasm32-unknown-unknown -- -D warnings` 与加 `--features pages-demo` 的检查均通过。
- 额外的 `cargo clippy --locked -p rssr-app --target aarch64-linux-android --no-deps -- -D warnings` 未通过。同工具链复核未改动的旧源码也报 `hooks/use_mobile_back_navigation.rs:105` 的 let_unit_value 和 `ui/drafts.rs:69` 的 missing_const_for_thread_local。未改无关代码或降低告警级别。
- actionlint 检查 ci.yml 通过。Node 任务状态、复用包、捕获和点按时序组合 65/65 通过。Python `scripts/test_ui_feedback_matrix.py` 52/52、`scripts/test_ui_matrix_summary.py` 7/7 通过。

### 手工验收

H01 VoiceOver、H02 NVDA、H03 TalkBack、H04 Orca、H05 实体边缘手势、H06 实体键盘及中文输入法全部未执行，0/6。Windows 文件面板的自动化布局与路径校验单列。

## 结果、风险与后续事项

新候选仅在 Android 模拟器完成聚焦和退出专项。手机没有安装此候选，旧结果不移用。保留原始检出、已装测试包和两个工作树，未推送、合并或发布。

旧手机 T4 的三个时间以移除搜索层为零点。按下事件时间戳为 +6.5 ms，观察到视口恢复为 +21.4 ms，收到 pointerdown 为 +24.8 ms。回调时已恢复到 818.18 CSS px。IME 仍收起中或时间戳早于 resize 回调，都不足以证明触摸发生时视口仍收缩。T2、T3、T5 的视口恢复回调也早于按下回调。

## 给下一位 Agent 的备注

下一次获准更新隔离包后，先比对安装包摘要和设备 WebView。用同一条长文、同段坐标，等待首次阅读位置恢复完毕，打开搜索，不输入也不滚动，确认聚焦、键盘显示和段落位置。再分别输入中文、英文，按 Escape，按钮先回焦、搜索层移除后只点一次正文。保留原段命中、遮挡、事件时间戳及回调、视觉视口、click、两栏和同令牌 IME 日志。要求 `focusFirstTap && strictNonempty` 同时为真。先保存异常再调整交互。

沿用[已装空库包重开](../testing/android-installed-relaunch.md)可避免重复安装。执行前确认指定包、SHA、已授权设备和桌面。若锁屏或系统要求机主确认，停止该步骤。不要在日用包上试验。
