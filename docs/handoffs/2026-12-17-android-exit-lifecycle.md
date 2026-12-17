# Android 退出时 HWUI 崩溃与搜索后触摸复验

- 2026-12-17 实测，2026-12-18 完成证据重放。Codex 在 `codex/android-exit-lifecycle` 本地验证。交接前 HEAD 为 `f9e0af88`，状态为 `validated`，范围限下列实际执行项。
- 从 [六端交接](./2026-12-17-six-hosts-b08.md) `38aa5a0e` 续接。原 APK 对应 `3cf8c379b9bb0ba1d34de4eda179f1999f668b6a`。
- 先改矩阵，增加反例与进程证据，提交 `1243db9b691605507ce9898734080dc6ed0083a4`。本轮构建、运行和复核的修复候选为 **`ce7818ea0c34403024b3cdca08409ba93616f9eb`**。本交接与[机器摘要](../testing/evidence/2026-12-17-android-exit-lifecycle.json)在候选之后单独提交，无 tag 或发布。

## 工作摘要

确认任务消失后仍会发生原生崩溃。实际应用两次出现由销毁后的互斥锁触发的 SIGABRT。在不含 RSS、SQLite、Dioxus 和 Tao 的单 WebView 程序复现同类互斥锁错误。修改 Android 事件循环最后一步，并把原来只在附加实验里看的进程记录纳入 B10、B11。上轮另一次 RenderThread 的 SIGSEGV 保留为独立风险。

## 影响范围

- Android 单窗口宿主、Android 验收驱动与离线复核。共享 Rust 业务规则、双返回的 5 秒窗口、系统 Home、页面导航、控件布局、手势阈值均未改变。未修改工作流。
- 两台 Android 15 API 35 ARM64 隔离模拟器，镜像 `AE3A.240806.019/12368160`，WebView 124.0.6367.219，LatinIME，1080×2340、440 dpi。主环境为 `emulator-5588` 与 SwiftShader，附加环境为 `emulator-5584` 与宿主 Apple GPU。后者启动时提示宿主 OpenGL ES 3.0 低于该 API 建议的 3.1，仅作图形后端对照。两台都从系统读回了实际 GLES。
- 隔离测试 APK 的 SHA-256 为 `2ae8a8f4a1d8d88ab318fc45780b211b7ee488369fd1748a4fd12f83c803bdad`。同一提交、正式包名、不可调试且启用 R8 的临时签名 APK 为 `2b095ca0ee4a3c89671802edec82eb225790e32db1be1f509cd988c9e3402252`。两份 arm64 的 libmain.so 均为 `d0d92141fed557cfe3775990ec5d61f34d11e3ccedd260cf83958fef9b96904a`。测试元数据 v9.87.65 只用于本地打包。

## 关键变更

### 退出顺序与边界

1. [MainActivity](../../android/MainActivity.kt) 仍只按既有规则调用 `finishAndRemoveTask()`。Wry 0.53.5 将销毁交给 Tao 0.34.8。单窗口收到 `WindowEvent::Destroyed` 后，Dioxus Desktop 0.7.9 移除 WebView，并设置事件循环退出。Tao 发出 `LoopDestroyed`，随后原本会执行 `std::process::exit`。
2. [Bionic 的 exit](https://android.googlesource.com/platform/bionic/+/96fdef9e75cabe2ef2528912dd3a850eb52c8048/libc/bionic/exit.cpp) 会先执行全局终结逻辑。Android 的 [RuntimeInit](https://android.googlesource.com/platform/frameworks/base/+/master/core/java/com/android/internal/os/RuntimeInit.java#382) 解释了应用退出期仍在运行的线程为何可能崩溃。[AndroidRuntime](https://android.googlesource.com/platform/frameworks/base/+/master/core/jni/AndroidRuntime.cpp#1341) 在普通非覆盖率构建中使用 `_exit`。本机独立实验也观察到应用的 `System.exit` 日志明确跳过清理。
3. [Android 入口](../../crates/rssr-app/src/main.rs) 仅在先收到窗口销毁、随后收到循环终止时调用 `libc::_exit(0)`，避开进程级 C/C++ 析构与 HWUI 工作线程并行。使用已锁定的 libc，仅新增 Android 直接依赖。退出仍由宿主原有决定触发，按返回本身、失焦、Home 和 `onStop` 不调用该函数。没有延时退出或发送杀进程信号。
4. 这条路径会跳过 C 层 atexit 和标准流的退出刷新。Android 也可能被系统随时回收，已确认的写入必须在确认时就能跨进程读回。B10 以收藏重开验证这一项。没有承诺未收到回执的所有写入都已经保存。升级 Tao、Wry、Dioxus 或引入多窗口时，重新核对事件顺序、退出码与此处调用的必要性。

### 最小复现和对照

**产品路径**。只在独立、未安装用户版本的模拟器上安装上述旧提交的 R8 包 `9524441b…`。等首页“文章”可见，按返回一次，按系统 Home，再从启动器恢复同一任务。回到首页后分两次发送返回，间隔约 320 ms。任务消失后继续观察同一个 PID，保留 events、crash 和系统 exit-info，再重开或卸载。也可运行 [R8 驱动](../../scripts/browser/android_release_exit_workflow.cjs) 重放这个次序和快速双返回。证据包内 `red-host/03-resume` 与 `red-host/02-rapid` 为两种结果的对照，`green-host` 使用同一组操作。不要只看驱动的页面断言，须执行最终的矩阵重判。

- 任务 44、PID 7223、线程 7284 和任务 49、PID 8203、线程 8266 均在 `wm_on_destroy_called` 后出现 FORTIFY，分别在销毁后 1056 和 965 ms 收到 SIGABRT。系统 `am_crash` 与 `ApplicationExitInfo` 均指向主进程，状态 6。两次墓碑均为 hwuiTask0，含 `pthread_mutex_lock`、`pthread_cond_wait` 和 `libhwui.so`。证据见 `baseline-ready/09-resume`、`red-host/03-resume`、`red-crash.log`。
- 在旧包上运行新采集器，分次确认与快速返回各一次，界面正常、系统报 EXIT_SELF 0，同 PID 的 crash 缓冲仍有 FORTIFY。第三次恢复后确认触发上述第二次真实崩溃。新判定器逐一拒绝三份原始回执。
- 启动边界另计。一次按键发出前只看到白屏，Activity 退到后台，未正常移除任务。随后改为先检查系统页面，另一次四轮检查只读到 WebView 根节点，未发退出键。均保留在原始记录里，未计入退出样本。最初的独立探针还因组件名缩写与完整名不匹配停在输入前，核对完整包名后重试。

**独立程序**。证据包 `probe/` 包含最小 Java Activity、JNI、manifest 和本地构建脚本。只显示一段静态 HTML，系统返回移除任务，从销毁回调启动退出线程，切换单一控制条件。14 次观察中，原生 `exit(0)` 三次、先移除并销毁 WebView 再 `exit(0)` 三次，全部执行了 atexit 标记且出现 FORTIFY。原生 `_exit(0)` 和 Java `System.exit(0)` 各三次，全部正常退出。只返回系统的两次，Activity 已销毁，2.6 秒时进程仍在，随后由实验脚本结束隔离探针。这 14 次没有致命信号，不计作应用的退出验收。

### 自动化回归

- [任务及进程采集](../../scripts/browser/android_task_state.cjs)供[隔离包](../../scripts/browser/android_home_exit_workflows.cjs)和[正式包名 APK](../../scripts/browser/android_release_exit_workflow.cjs)共用。B11 两个返回键之间无查询。任务移除后限时等退出记录，只读同一主进程的 crash 缓冲。事件缓冲按包名和进程启动边界截取，避免用应用 PID 过滤掉 system_server 记录的崩溃。
- [离线重判](../../scripts/android_ui_evidence.py)逐次绑定包、PID、UID、任务号与结束顺序，要求 EXIT_SELF 0 和空 crash 缓冲。重开后核对新的 PID 与任务号。单条回执矛盾只影响对应的矩阵项。旧证据只用旧提交判分，旧包上的新实验单独计数。
- [反例](../../scripts/test_ui_feedback_matrix.py)首轮 44 个变体在旧判分器下全部被错放。另补 4 个 UID 归属反例。最终 12 种异常分别覆盖两种包和两种退出，均校验异常所在项以及其余项是否被误伤。

## 验证与验收

### 自动化验证

- `cargo fmt --all --check`、`cargo test --locked --offline -p rssr-app --bin rssr-app`、`cargo clippy --locked --offline -p rssr-app --all-targets --no-deps -- -D warnings` 通过。macOS 上应用测试 297 通过，1 项既有手工测量忽略。
- 对照 CI 的 `cargo check --locked -p rssr-app -p rssr-cli --target aarch64-linux-android` 通过。dx 0.7.9、JDK 21、NDK 27.3.13750724，执行 `dx bundle --platform android --package rssr-app --target aarch64-linux-android --release --locked --debug-symbols false`、`prepare_android_bundle.py`、Gradle 和 `scripts/native_ui/android_package.py`。安装与设备端路径摘要均核对。既有 getrandom、block 未来兼容性、infra 未使用项与 Gradle 弃用提示保留。
- 额外的 `cargo clippy --target aarch64-linux-android --locked --offline -p rssr-app --bin rssr-app --no-deps -- -D warnings` **未通过**。Rust 1.100.1 在本候选及旧版 `3cf8c379` 归档中均报告 `use_mobile_back_navigation.rs:105` 的单位值绑定和 `ui/drafts.rs:69` 的线程局部常量提示，后者源代码已有 const 块。本轮未加 lint 豁免或重写草稿逻辑。
- `python3 scripts/test_ui_feedback_matrix.py` 35 项、`python3 scripts/test_ui_matrix_summary.py` 4 项、`python3 scripts/check_ui_feedback_matrix.py` 66 个定义、74 个字面入口。三个变动的驱动均用 `node --check` 检查。
- `python3 scripts/native_ui/host.py android --serial emulator-5588 --binary "$R/inputs" --fixture-bin "$RSSR_FIXTURE_BIN" --output "$R/evidence/ci-native-android"` 一轮通过 B01–B11，34 个必需断言。隔离库中 UID 对应各自安装，文章 100 收藏由 false 变为 true，重开读到 true。首页首按提示持续约 5011 ms，Home 与恢复未被误判为退出。隔离包任务 52、53，正式包名任务 56、57，四个不同进程的状态均为 0，无对应 crash 日志。

### 退出对照结果

按发生退出动作的应用进程计数，表内“含 FORTIFY”已包含最后一列的崩溃。探针、两次未完成的启动、上一轮记录均不计入。

| APK 与环境 | 退出 | 正常且无原生诊断 | 含 FORTIFY | SIGABRT |
| --- | ---: | ---: | ---: | ---: |
| 旧 R8，SwiftShader | 26 | 1 | 25 | 2 |
| 旧 R8，宿主 GPU | 3 | 0 | 3 | 0 |
| 修复后，SwiftShader，矩阵内两包 | 4 | 4 | 0 | 0 |
| 修复后，SwiftShader，R8 加测 | 12 | 12 | 0 | 0 |
| 修复后，宿主 GPU，R8 加测 | 9 | 9 | 0 | 0 |

在两种图形后端分别重复分次确认、快速双返回、Home 后恢复再确认。修复后共 **25/25** 正常退出，其中 23 次启用 R8，2 次为隔离包。表中数字描述指定动作的压力复验，不能估计用户端发生率。旧包上的两次致命信号都出现在恢复路径，其余许多记录仅靠系统退出码会漏掉 FORTIFY。

### B08 点按与焦点归属

使用同一隔离包和文章 `reader:100`。共收到 84 次正文输入，含矩阵内 1 次。先用搜索与焦点状态、命中点、按键、位移和事件时间判断是否属于关闭后点按，再独立检查两栏、滚动和错误。测试同时保留点按与搜索关闭重叠的样本。没有为使结果通过而补点或重定位。

| 输入 | 实际送达 | 关闭后按下且收栏 | 与关闭重叠 | 重叠中收栏 | 重叠中未收栏 |
| --- | ---: | ---: | ---: | ---: | ---: |
| 矩阵及相同轨迹采集，CDP 或 ADB 触摸 | 55 | 54 | 1 | 1 | 0 |
| ADB 关闭与触摸 | 29 | 16 | 13 | 10 | 3 |
| 合计 | 84 | 70 | 14 | 11 | 3 |

- 在**已关闭且先回焦**的 70 次中，70 次按下、抬起、click 均命中原段落，按下至 click 的事件时间差为 0–118 ms，click 回调至工具栏变化为 282.9–522.3 ms。只有一次显隐切换，未测到滚动偏移。另有 11 次搜索节点尚在但已先回焦，工具栏也收起。这 11 次不计入前述 70 次。
- 覆盖 Esc、关闭按钮、空文本与“阅读”、软键盘显示及先按系统返回收起、动画开关、按键和触摸紧邻或等待、轻微水平移动、延迟 CDP 回执。实际键盘状态以轨迹与 ImeTracker 为准。两次延迟回执分别等到 539 和 550 ms，但按下与 click 的事件时间相同，不能用宿主等待时长代替触摸时长。测试文字由程序填写，不覆盖中文输入法组合。
- 以下三次都在 `app-nav-search` 仍在、焦点仍属 INPUT 时按下，设备坐标 (541, 1140)，收到了可信的同段落 click。没有选字、滚动或取消事件。原始日志均保留预期收栏的超时，约 5 秒后仍可见。前两组在首个未收栏处停下，末组完成同进程交错对照。

| 证据包内 `system/` 子目录 | PID | Esc 至按下的事件时间 | 工具栏回焦与 click 的回调次序 |
| --- | ---: | ---: | --- |
| `software/shown-ime/visit-02` | 14579 | 33 ms | 软键盘已显示，抬起后、click 前 9.6 ms 回焦 |
| `dismissed/keyboard-back/visit-05` | 15623 | 14 ms | 输入非空，系统返回已收起键盘，click 后 4.1 ms 回焦 |
| `pair/same-visit-sequence/visit-03` | 21290 | 20 ms | 按下后 252.1 ms 才观测到搜索节点消失，抬起后、click 前 112.3 ms 回焦 |

同一进程 21290、同一按键、同一点及键盘状态下，紧邻的 visit-04 用时 31 ms 就按下，但此时搜索已关闭且焦点已交还，双栏正常收起。visit-09 按下时搜索节点尚在，已先回焦，也收栏。单靠固定等待时长或搜索 DOM 是否存在都不足以解释这些差异。

[正文监听器](../../crates/rssr-app/src/pages/reader_page/webview/reading_controls.js)在工具栏取得焦点时取消待判的触摸或计时器，保持工具栏可见。上述三次符合这条保护规则。没有捕获搜索完全关闭之后仍未收栏的合格输入，不能据此解释所有历史偶发现象。保留原有交互和阈值。

补测提交 `f9e0af88bdf125afe0590242975764dba7d89d55` 只改矩阵说明及[监听器测试](../../scripts/browser/reader_tap_timing.test.cjs)，不改变应用、设备驱动或判分器。`node --test scripts/browser/reader_tap_timing.test.cjs` 共 21/21 通过，含新增 5 种时序。对照副本只去掉工具栏 focusin 里的 cancelTap，两个抬起后、click 前回焦的子用例失败。click 后回焦另受焦点可见性保护，不据此单独归因。受控测试不计作 Android 点按。

### 手工验收

人工 **0/6**。H03 TalkBack 和 H05 物理边缘操作缺实体 Android 设备。H01 VoiceOver、H02 NVDA、H04 Orca、H06 实体键盘与中英文输入法均未执行。操作与记录要求见[验收矩阵](../testing/release-ui-coverage-matrix.md)。

## 结果

修复候选的 Android 本地自动化为 **11/11**。B10、B11 会拒绝任务已消失但进程异常的回执。原先六端 60/60 及其他五端的通过属于旧候选，本轮未重跑其余五端。额外 Android 严格 Clippy 仍有上述两项基线问题。此处不作发布判断。

## 风险与后续事项

1. 上轮 `3cf8c379` 的 PID 20213 在销毁后 149 ms 发生 RenderThread SIGSEGV，地址 0x40，栈顶为 WebViewFunctorManager::destroyFunctor。见[当次系统记录](./2026-12-17-six-hosts-b08.md)和 [Android 15 对应代码](https://android.googlesource.com/platform/frameworks/base/+/android-15.0.0_r3/libs/hwui/WebViewFunctorManager.cpp#276)。该次没有互斥锁诊断，本轮未重现，尚不能判定同根。优先在实体 Android 或另一 WebView 版本重复 Home 恢复与两种双返回。在重开前保留同 PID 的 crash、events、exit-info、Build ID 与墓碑，单独检查信号 11。
2. B08 下一次先看 `android/reader/acceptance.json` 的 `searchTap.events` 和 `processes/reader/ime.log`，对照 `attempts.json`、`system/pair/same-visit-sequence/visit-03` 与 `visit-04`。如出现回焦与搜索移除均早于按下、同段落 click 后仍未收栏，保留原始轨迹、设备、版本、APK 哈希和两栏截图，先在生产监听器加最小失败用例。不要预先加等待或替用户补点。

## 给下一位 Agent 的备注

- 本地检出 `/Users/develata/.codex/worktrees/reader-escape-scroll/RSS-Reader`，原始材料在 `target/exit-study`。任务结束前两台模拟器均核对测试包已移除、无调试端口映射并停止。主环境动画和软键盘设置已还原，旧崩溃日志未清空。
- 2026-12-18 复核下载目录的 `RSS-Reader-ce7818ea-Android-exit-B08.zip`，SHA-256 为 `f8fd9e13753813f5fe90b4a407fcccbd0ef2bf944cdfed175a7d13ce9909ddd5`。包内有独立探针源码、原始记录、截图、失败历史和重判脚本。无 APK、签名密钥、SQLite 或构建缓存。解压到空目录执行以下命令，工作目录与下载副本均经独立解压，927 个文件哈希、矩阵、进程记录、两组触摸结果及汇总均一致。

```sh
shasum -a 256 -c SHA256SUMS
python3 replay.py /Users/develata/.codex/worktrees/reader-escape-scroll/RSS-Reader
```

- 复核时远端 main 为 `9cb28cc3`，#85 的 head 为 `e605263e`，merge ref 为 `7c2dc349`。本轮只在隔离分支本地提交，原主检出的两处在途修改保留，未推送、合并、发布、改动 PR 或触发远端工作流。
