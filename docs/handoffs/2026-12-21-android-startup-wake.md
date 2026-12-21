# Android 确认退出后冷启白屏与焦点唤醒

- 2026-12-21，Codex，分支 `codex/android-reader-followup`。
- 起点 `2992013f54a89a49fb29d9ec970f61fbd6ab6aee`。产品修复与实际构建 `7d087c74857ee838970357eadcb48a289ecdc04f`。专项回归提交 `3fd22f1f07d5035b5fd590fec061cc3404969e4b`。本记录与摘要单独提交。
- 状态为 `validated`，范围限本地 Android 自动化。原始检出未动，未推送、合并、打 tag 或发布。

## 工作摘要与边界

[上一轮](2026-12-21-android-reader-followup.md) 的 R8 进程 14927 在确认退出后冷启，前台 WebView 持续白屏。此次隔离出一个能稳定产生同样现象的时序问题。修复仅在 Android 窗口收到焦点时唤醒一次原生事件循环。首次构建与每次尝试打开资料库时各增加一条不含用户数据的诊断日志。退出、阅读器交互、SQLite、其他平台与工作流均未更改。

## 故障定位

旧版正常运行对照采用 `c5a6ee57615f45eb0ec2d7b4a9ba6c003a26582e` 的原 APK，重新校验 SHA-256。隔离包 24 次、R8 包 26 次、带 UIAutomator 采样的隔离包 20 次，70 个进程均开库并正常退出，没有自然复现。它们仅作基线。

Tao 0.34.8 的 Android 实现在 `EventLoopProxy::send_event` 中先入队，再唤醒。窗口焦点通过独立的文件描述符送达。按 [Android NDK 的 Looper 说明](https://developer.android.com/ndk/reference/group/looper)，同一次轮询可能返回就绪的文件描述符并消费唤醒。Tao 只在 `Poll::Wake` 时派发用户队列。Dioxus 0.7.9 把 WebView 的 initialize 作为用户事件排队，需收到它才能首次构建页面。

在调试对照中仅暂缓 Tao 首次 Resumed 回调，Activity 和 WebView 继续运行。PID 13253 首启及确认退出后重开的 PID 13514 都记录到焦点，文档完成加载，解释器和编辑通道已连接，超过 52 秒仍没有用户事件，根元素子节点数为 0。两次最后的层级与历史 PID 14927 保存的 XML 逐字节相同。系统帧 [0,1080) × [136,2208) 各有 2,237,760 个像素，全部纯白。

分别只向同一进程送入一次无业务处理的诊断 IPC。它触发队列唤醒，不发送第二次 initialize。两个进程都立刻开始首次构建，然后才开始开库。两次都显示空库首页并正常退出。历史进程缺当时的入队时标，不能由相同画面断定每次白屏都同源。

## 关键变更与回归

- `crates/rssr-app/src/main.rs` 在 `WindowEvent::Focused(true)` 回调中通过已锁定的 ndk 0.9.0 安全接口唤醒当前线程的 Looper。只在拿到焦点这一边沿操作，空队列不会触发额外业务命令。不轮询、不重开 WebView、不延迟正常启动。Cargo.lock 仅补应用到已有 ndk 包的依赖关系。保留原先的销毁后退出策略。
- `bootstrap.rs` 和 `bootstrap/native.rs` 的标记与原有开库成功日志一起区分首个渲染回调和开库阶段。升级 Tao 时复核队列派发条件。
- 回归从固定提交导出独立副本，修改副本与生成的 Kotlin 测试宿主，使用专属包名。焦点和初始化均在实际调用返回后通知等待方。只有 Tao 测试线程等待，每个信号最多 10 秒。正式包及隔离验收包没有这些代码。
- 开发中固定暂停 1750 ms 时，单独补唤醒的诊断包 6/6 开库和退出。第一版回归旧版两次超时，新版第一组通过。第二组新版重开时，焦点与初始化在固定等待结束后才发生，首页虽出现仍被拒绝。此失败保留。最终版本改为两个独立的到达信号，避免靠固定时间猜测。

## 验证与验收

- 主机为 macOS arm64，dx 0.7.9、Node 22.24.0、Playwright 1.64.1。专属模拟器 Android 15 API 35、arm64-v8a、WebView 124.0.6367.219、宿主 GPU。使用空测试资料库或仓库的隔离夹具。未访问日用资料库。
- 执行 `cargo fmt --all --check`、`cargo check --locked -p rssr-app -p rssr-cli --target aarch64-linux-android`、`cargo test --locked -p rssr-app`、`cargo clippy -p rssr-app --all-targets --locked -- -D warnings`。全部通过。记录有两项 ignored。仍有 getrandom 未使用、Android 常量未使用和 block 未来兼容性提示。
- `node --test` 的 Android task、reader capture、host capture 共 33/33，launcher 3/3，触摸与监听器 39/39。分别执行 `python3 scripts/test_ui_feedback_matrix.py`、`test_ui_matrix_summary.py`、`test_prepare_android_bundle.py`，52/52、7/7、3/3。反例包括迟到、缺失、超时和重复初始化。
- 运行[重叠回归](../testing/release-ui-coverage-matrix.md#android-冷启动的焦点与初始化重叠)。本地将 `android_startup_overlap.py` 的导出、构建和 Node 验收分阶段执行，分别固定两个提交，只复用编译缓存。旧版 PID 25041 按焦点、初始化的顺序投递，放行后仍未出现首页。17 次采样，最后一次结束于约 51.8 秒，匿名节点高度为零。 新版首启 PID 25770、任务 117 先初始化后焦点，重开 PID 26021、任务 118 先焦点后初始化。两次均在同一轮等待期内完成投递，放行后读到完整空库首页，确认退出后各自的任务和进程均正常结束。 不与正常包矩阵相加。
- 正常包由 `dx build --platform android --package rssr-app --target aarch64-linux-android --release --locked --debug-symbols false`、`scripts/prepare_android_bundle.py`、Gradle、`scripts/native_ui/android_package.py` 生成，沿用 CI 测试版本号与临时签名。未构建发布用的 AAB。两个 APK 摘要见[证据](../testing/evidence/2026-12-21-android-startup-wake.json)。
- `python3 scripts/native_ui/host.py android` 以同一源码构建的 `prod-inputs` 运行全部 Android 流程。B01–B11 11/11，35 个必需断言通过。以 `scripts/check_ui_feedback_matrix.py --profile android --commit 7d087c74857ee838970357eadcb48a289ecdc04f` 重判，与原 JSON 逐字节一致。B05 选中与粘贴匹配，无离线。B07 两次离页各见一条可信点击和 200 回执，分别在 802、1554 ms 观察到列表。

### 退出与 B08

- 正常矩阵两个包各确认 2 次进程退出。R8 同包另做 10 次交替快速双返回与分次确认，4 次加入系统层级采样，其中两次还先按返回、切到桌面、恢复原任务再确认。合计 18 次正常退出。逐个 PID 用 `scripts/android_ui_evidence.py` 核对启动、任务完成、死亡、空崩溃记录及 EXIT_SELF 0。补测检查开库和退出，只有矩阵与独立回归核对完整首页。未再次见到 [RenderThread 访问 0x40 或 Thread-6 访问 0x0](2026-12-18-webview-exit-six-hosts.md)。两种故障继续分开跟踪。
- 矩阵 2 次，开启动画后系统输入 6 次、CDP 6 次。均为编号为 100 的文章的普通正文。系统点按由当次 UI 树中的 WebView 原点与正文框换算，落在 (541, 1140) 物理像素。首次临时脚本用 /dev/tty 没读到 WebView 边界，在按下前停止。改用仓库的独立 XML 读取函数，前一轮不计入 14 次。
- 14/14 首次点按命中原段并收起两栏，12/12 补测再点一次唤回。空与非空查询各 7 次，非空均先回焦再移除搜索层。4 次交付在输入法隐藏过程中，9 次在隐藏完成后，1 次时间边界不明。没有观察到按下时视口仍收缩。未复现有效点按后不收栏，保留 B08 的严格窗口待验。

## 状态、风险与接续

专项回归使用专属调试包，不能替代 R8 原生验收。原始材料在本分支隔离工作树的 `target/review/boot/`。原始包和安装摘要在 `prod-inputs`，启动阶段记录在 `hold0`、`hold0b`、`wake1`，双信号回归在 `latched-old`、`latched`，正常矩阵在 `matrix`，额外退出在 `r8normal`、`r8resumed`，触摸在 `os2` 和 `cdp`。模拟器已关闭。未改动远端、原工作树或发布版本。

若再有白屏，先保留原 PID、日志、界面层级与同窗系统帧。辨别页面初始化是否已投递、首次构建是否到达、开库是否已开始，再决定观察哪个阶段。不要重放初始化。B08 下一轮优先用能报告真实视口收缩的物理设备，保留搜索、焦点、同段命中和 ImeTracker 序列。崩溃时按进程与故障线程配对记录，不从页面白屏推断 SIGSEGV。人工实机 H01–H06 仍为 0/6。本轮未复验其他平台、完整六端矩阵或远端 CI。
