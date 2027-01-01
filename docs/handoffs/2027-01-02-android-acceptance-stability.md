# PR #96 合并审阅、Android 输入验收与 v0.5.3 准备

- 日期：2027-01-02
- 作者 / Agent：Codex
- 分支：`codex/android-acceptance-stability`
- 当前 HEAD：`13763d660326a25cb2dfc7db5a14d7847bba7c5d`（本记录之前的本地候选）
- 相关 commit：`217ba38f` 补记上轮验收，`c5b92e71` 验收保护及回归，`13763d66` 版本、锁文件与发布说明
- 相关 tag / release：基线 v0.5.2，v0.5.3 尚未打标签
- 状态：`draft`（本地发版准备）

## 工作摘要

[PR #96](https://github.com/Develata/RSS-Reader/pull/96) 未发现阻塞合并的问题。检查了最小宽度变化时 Android 的配置掩码、已生成工程升级、已有标志保留及非法位拒绝路径。当前分支从该 PR 的本地交接提交继续，未改变 PR。两次 CI 异常的原因均有未证实的部分，见[原始轮次](./2027-01-01-android-window-resize.md#远端验收和异常记录)。

## 影响范围

- 验收驱动、Android 测试任务与[验收矩阵](../testing/release-ui-coverage-matrix.md)。Windows 共用返回脚本，Android 分支才会运行 ADB 命令。
- 工作区八个包统一到 0.5.3，锁文件只更改这八个版本。[发布说明](../releases/v0.5.3.md)涵盖 #95 和 #96。未变更产品交互、权限、数据库或判分条件。

## 关键变更

- B02 通过 `android_input_owner.cjs` 校验原 PID、用户和完整包名。仅在有效 Activity 清单缺少已恢复的 Activity 时，间隔 100、200 ms 重新采样，恢复后要求焦点窗口与 Activity 一致。其他应用、冲突记录、PID 改变或读取失败直接中止。正常单按和三连按都只派发一条命令。截屏和普通输入仍要求当次验证通过。
- B05 在 `android_ime_state.cjs` 丢弃命令失败时的部分输出。无信号且错误输出为空的退出码 1、255 触发同一设备的 `get-state` 探测。只有明确离线才进入既有的有限退避，重读前重新核对原进程、前台与 WebView 焦点。长按、复制、粘贴、写设置均不重试。
- 失败及恢复信息进入 `acceptance.json` 的 `foregroundReads` 和 `imeReadFailures`。前者保留前台字段，后者记录步骤、退出码、信号、返回字节数和连接判定，不写入输入法原文。

## 验证与验收

### PR #96 旧证据的本次复核

基线 `afa17d817cbfcfa3f325652ffc6d2b0f097bd90c`，PR 头 `7625d60f4e2ded3ec2719ae822d0ffdcab97ee27`，合并候选 `fb98065ab0e2a70d3e1323d465858b7bf5a26fa4`。后两者的文件树相同。[CI](https://github.com/Develata/RSS-Reader/actions/runs/53142741023) 最终 19/19，[Pages](https://github.com/Develata/RSS-Reader/actions/runs/53142741147) 冒烟通过，PR 部署跳过。未发现未解决的审查线程。

- 修改驱动前核对 11 个下载归档的 SHA-256 和来源提交。按当轮可用归档用 `python3 scripts/summarize_ui_matrix.py` 重判，三轮 `--ci` 分别 56、57、59/59，与远端汇总逐字节一致。加上 Pages 后分别 57、58、60/60，与原本地汇总逐字节一致。
- 首轮 B05 已读回粘贴值。随后输入法查询部分返回并以 255 退出，恢复设置时设备离线。旧驱动对该 255 未采集当时的连接状态。第二轮 B02 在发键前未证实前台，旧记录缺当时前台清单。不能由这些记录认定具体设备故障，也不能用第三轮成功证明偶发问题已消失。
- 用旧 API 35 模拟器的 129 份正常系统清单和固定测试 PID 重放前台解析，均通过。这项仅验证解析兼容性。

### 本地候选

- 本地 Rust 1.101.0，Dioxus CLI 0.7.9，浏览器与模拟器使用 Node 22.24.0、Playwright 1.64.1。运行 `cargo fmt --all --check`、`cargo metadata --locked --no-deps --format-version 1`、工作区与各 crate 的 Clippy 和测试。工作区 `cargo test --workspace --locked --no-fail-fast` 汇总 1,519 通过、14 忽略、0 失败。原生与边界 23 组、Android 和 Wasm 21 组、工具与脚本 22 组通过。
- `node --test scripts/browser/android_{input_guard,task_state,installed_relaunch,host_capture}.test.cjs scripts/browser/reader_capture_probe.test.cjs` 共 49 项通过，其中新增 8 项。覆盖前台空档、相似包名、其他用户、冲突记录、进程或窗口改变、发键失败、失焦、离线与在线对照以及重试上限。另运行 `scripts/test_ui_feedback_matrix.py` 62 项、`scripts/test_ui_matrix_summary.py` 7 项、`scripts/native_ui/test_android_field.py` 17 项、`scripts/test_prepare_android_bundle.py` 7 项，通过。
- `scripts/run_ui_workflows.sh workspace` 和 `scripts/run_server_web_regression.sh` 覆盖正式 Web。首轮默认主题 147 条断言通过后，等待 `Input.dispatchTouchEvent#588` 回执超时，同一执行序列的主题矩阵未启动。新资料库独立重跑默认主题，420 条断言通过，并完成主题矩阵。其余组保留同 SHA 结果。首轮日志在 `node22/default.log`，回执在 `web-first/`。
- macOS 27.3 ARM64 用 `python3 scripts/test_macos_ui_workflows.py` 跑实际 WKWebView 和隔离 SQLite。首次目录入口超时。专项诊断确认窗口 720×800，三次快照均不完整。编译负载下降后，同一应用二进制、原脚本、全新资料库通过目录回焦和主题保存重进检查。未确定超时原因。失败和诊断分别在 `mac-attempt-1/`、`mac-diagnostic/`。
- Linux ARM64 在 Debian 12 容器用 `xvfb-run -a dbus-run-session -- bash scripts/native_ui/run_linux.sh` 验证原生 WebKitGTK。Pages 用新生成的快照和 `scripts/test_pages.sh` 本地冒烟，未部署。
- `dx bundle --platform android --package rssr-app --target aarch64-linux-android --release --locked --debug-symbols false` 后用 `scripts/prepare_android_bundle.py --release-tag v0.5.3` 和 `scripts/native_ui/android_package.py` 制备两包。`aapt` 核对版本 0.5.3、versionCode 503、Manifest 引用的资源值 `0xc0000da0`。`apksigner verify` 通过。测试宿主 APK SHA-256 为 `d77d42ef3ffb892ddad53fa3aa5179b8f29c513769bc51b132d899bb67b7abaf`，临时签名 R8 包为 `838a94949291289875c729593554a985bbfef4beea9d4e83c941fc2905ab959e`。

### Android 15 ARM64 隔离模拟器

- WebView 124.0.6367.219，`python3 scripts/native_ui/host.py android` 正常轮一次通过 11/11。B02 三连按仅发起一次采集，超时返回 652.9 ms。B05 系统选区和粘贴读回均为 `Reading`，未发生离线重读，设置恢复无错误。
- `scripts/android_search_timing.py` 核对空、非空查询各一次，工具栏均收起。非空查询先回焦，296.5 ms 后移除搜索层，移除后 219.5 ms 按下，此时视口已恢复，严格窗口未覆盖。退出 PID 3296、3590、6354、6696 均为 `EXIT_SELF 0`，延迟复核无 crash 日志，未观察到两种历史 SIGSEGV。
- 另一台模拟器的独立 R8 缩窗测试首次在起始取样时只有系统锁屏，未计通过。复测在本轮创建的空模拟器上额外执行系统 `wm dismiss-keyguard`，设置宽度和密度后再按原脚本核对桌面就绪。160 dpi 下从 1200×1600 缩至 390×1600，前后均读到应用界面，PID 3005 不变，未见 Activity 重建、退出或崩溃。测试后恢复尺寸和密度。未改真实设备设置。

### B02 和 B05 对照专项

在第三台本轮专用模拟器上，预备阶段观察到锁屏，额外调用一次系统 `wm dismiss-keyguard`，等原脚本确认桌面就绪。以同一 APK 和不同隔离资料库运行两轮 `python3 scripts/native_ui/host.py android --suite back --suite input`。首轮仅观测。次轮通过临时 Node 预加载脚本 `observe.cjs` 注入只读故障，所有实际输入均原样发送。没有物理断开 ADB。

| 项目 | 对照 | 故障注入 |
| --- | --- | --- |
| B02 | 三连按只采集一次，803 ms 返回 | 进入首个位置采集场景时模拟前台记录为 null，重取清单后 PID 4089 与原进程相同，Activity 和焦点窗口都归测试包。后续三连按只采集一次，673.1 ms 返回 |
| B05 | 长按、复制、粘贴各一次，读回 Reading | 粘贴读回后模拟 255、空 stderr、53 字节部分输出，探测确认 offline。重验进程、前台和 WebView 焦点后成功重读，选中和粘贴均为 Reading，恢复设置无错误 |
| 全部系统输入 | 23 条 ADB 输入命令 | 23 条，顺序、参数、触点坐标与对照逐条一致 |

`compare-guard.py` 独立对比两轮输入和原始反馈。两轮 B01、B02、B04、B05、B06 各 5/5。只选两个套件时其余六项缺证，整表命令两次均返回 1，未将专项拼入常规验收。此结果验证明确故障下的驱动行为，未复现 GitHub runner 的原始故障。

### 手工验收

H01 VoiceOver、H02 NVDA、H03 TalkBack、H04 Orca、H05 真机边缘手势、H06 实体键盘及中文输入法均暂缓，0/6。模拟器、自动化辅助功能树与合成输入均未计入人工结果。

## 结果

`python3 scripts/summarize_ui_matrix.py --commit 13763d660326a25cb2dfc7db5a14d7847bba7c5d` 配合本地五端回执及 Pages 目录独立重判 56/60，缺 Windows W01–W04，进程按预期返回 1。与 #96 的合并候选分别计数。PR #96 的当前差异可以合并。本地 v0.5.3 仍待整合、送审和远端验证。

## 风险与后续事项

- #96 仍为 Draft。合并前复核 HEAD 和 base。合并后单独送审稳定性与发版准备，按实际合并候选完成 CI、Pages 和六端矩阵。Windows 文件面板注意英文路径分隔符和中文输入法状态。签名连续性、覆盖升级、数据保留和正式附件需用发布件另验。
- 真机 B08 严格窗口、两类历史 SIGSEGV、真实分屏和折叠设备仍需独立跟踪。保留首次异常。模拟器首次就绪后若再次出现锁屏，应在专用空模拟器记录窗口和锁屏时序，不能绕过前台保护。
- 本轮只作本地提交。未修改 PR、推送、打标签或发布。

## 给下一位 Agent 的备注

本机 `target/android-stability-0102/` 保存 `all{1,2,3}.json`、`ci{1,2,3}.json`、`matrix.json`、`grade.log`、`inputs/build.json`、`ci-native-android/post/`、`r8-*/`、`diag-{1,2}/` 和 `read-trace-{1,2}/`。正式矩阵只使用未注入故障的 `ci-native-android/`。本轮并行打包工作树和三台临时模拟器均已回收，保留原有未跟踪附件和其他分支。
