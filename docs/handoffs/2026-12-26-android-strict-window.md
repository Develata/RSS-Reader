# Android 非空搜索按下窗口与两类退出崩溃

- 日期：2026-12-26
- 作者 / Agent：Codex
- 分支：`codex/android-strict-window`（本地）
- 当前 HEAD：`1608c2e4e3becd5841f8d02e0b682d9fa1d2a779`（交接前的验收脚本）
- 相关 commit：`9369937d` 为[前次交接](./2026-12-26-android-field-evidence.md)，本轮 `5241143d`、`09ef5f7f`、`1608c2e4`
- 相关 tag / release：`v0.4.0` 源码 `e02e87d5`，本轮未变动发布物
- 状态：`draft`（脚本和模拟器已验证，缺本轮真机回执）

## 工作摘要

加强 B08 的单次轨迹判定，按任务和线程重建两次历史 SIGSEGV 的时间线。补测直接退出、回桌面恢复后退出。当前没有新手机回执，不能认定已覆盖严格时间窗口或已消除崩溃。

## 影响范围

- Android 测试驱动、Python 回执重判、Node 崩溃采集及[现场包说明](../testing/android-field-packages.md)、[退出说明](../testing/android-installed-relaunch.md)。未修改产品、交互、正式矩阵通过条件和工作流。
- [摘要及逐轮证据](../testing/evidence/2026-12-26-android-strict-window.json)区分脚本和安装包。Tap 与 Cold 均为 `3231b623afc468486e51793d2f2c4d7fb96df1f5` 的 arm64 隔离包，versionCode 98768。真机旧记录取自 Tap，模拟器本轮只复用已装的 Cold。不能记为正式 APK 的验收。

## 关键变更

- `5241143d` 增加成对记录的非空分支选择。同条轨迹上同时满足 `focusFirstTap` 和 `strictNonempty` 才有 `strictFocusFirst`。Esc 前的隐藏请求、隐藏期间交叠的显示或隐藏请求均不证明输入法时序。区分按下事件时间、按下回调和首次观察到视口恢复的时间。
- `09ef5f7f` 将崩溃采集独立到 `scripts/browser/android_native_fault.cjs`。仅匹配到本进程 SIGSEGV 后再查生命周期。用启动、原任务的 finish、同一 Activity 标识的主线程 destroy 及进程边界限定时间线。配对失败保留未知，不凭相邻日志补全。
- `1608c2e4` 为已安装 Cold 增加可选的返回、Home、恢复原任务、再确认退出路径。核对桌面前台、PID、任务、首页和旧提示。默认路径不变。异常停止，不补发操作。

## 验证与验收

### 自动化验证

- Node 24、Playwright 1.64.1，`node --test scripts/browser/android*.test.cjs scripts/browser/reader_tap_timing.test.cjs` 69/69。`python3 scripts/test_ui_feedback_matrix.py` 56/56，`python3 scripts/native_ui/test_android_field.py` 10/10。新增负例先在旧逻辑失败，再随修复通过。另跑续测包内 `node check-arm.cjs` 的离线夹具 16/16，只有 16 条同值图片属性写入的对照组允许发信号，其余 15 组拒绝。离线试验未操作手机。
- Android 15 API 35 arm64 模拟器，WebView 124.0.6367.219。先以 `python3 scripts/native_ui/android_field_device.py` 核验 Cold，再按[退出说明](../testing/android-installed-relaunch.md)用 `android_installed_relaunch.py` 各取新的输出目录。直接退出两轮（`09ef5f7f`），加 `--resume-before-exit` 两轮，再直接退出两轮（后四轮为 `1608c2e4` 对应脚本）。六次均见任务移除、EXIT_SELF 状态 0、1501–1502 ms 后复核一致，未见两类 SIGSEGV。恢复组两次均为 HOT，同一任务、同一进程、同一 Activity 各见两次 resume。独立 events 日志仅 5/6 见 destroy，PID 4029、任务 19 有 finish 和进程结束但缺 destroy 记录，不能推断是否执行回调。
- 历史回放先核 ZIP 摘要，再取同包原始记录。手机单次用 `python3 scripts/android_search_timing.py "$TRIAL"`。成对数据用 `python3 scripts/android_search_timing.py "$ROOT/android/reader/acceptance.json" --nonempty --ime-log "$ROOT/processes/reader/ime.log"`，去掉 `--nonempty` 查空查询。
- 小米 2201123C，Android 15，WebView 157.0.8103.50。旧 Q1–Q8 全部先回焦、后移层、原段命中、双栏收起。移层时为 520 px，按下回调时已恢复至约 818 px，输入法仍在隐藏。移层后首次观察到恢复为 3.2–21.3 ms，7 次在 resize，Q8 在按下回调。Q1 和 Q5 的按下事件时间早于 resize 回调也不能证明按下时仍收缩。严格窗口 0/8。
- 主线 `e35ff32c` 的旧 CI 模拟器记录有独立 ImeTracker 日志。前次重判未传入。在 `codex/v040-pages-verified` 的 `7a6b8b77` 更正。空、非空查询的 onHidden 分别早于按下回调 258、586 ms，视口均已恢复。无新 CI 或六端全量重跑。
- 两份旧模拟器崩溃使用 `captureFault` 对照原始 fatal、debuggerd、events 重新配对。错误任务号均得不到退出时间。以下间隔以 events 的 destroy 日志为基准，不代表因果。

| 历史进程 / 线程 | 首帧与地址 | finish 到 destroy | destroy 到 SIGSEGV | 同线程图形记录 |
| --- | --- | ---: | ---: | --- |
| 20213 / 20227，RenderThread | libhwui.so，destroyFunctor+76，0x40 | 203 ms | 149 ms | 对应主日志不可用 |
| 3187 / 3204，Thread-6 | libwebviewchromium.so，0x0 | 132 ms | 915 ms | destroy 后 3 ms 上下文占用，4 ms 出现 EGL_BAD_ACCESS 与 Skia 上下文丢失。其他线程的 FORTIFY 不计入 |

### 手工验收

H01–H06 按要求全部待验。未启用无障碍服务或修改输入法、系统设置。

## 结果

Windows 新会话尚无可验证的送达或回传，本轮真机新增记录 0。上述触摸成功来自旧轨迹，本轮新退出记录来自模拟器。没有足以支持修改手势处理或 WebView 销毁顺序的新证据。

## 风险与后续事项

先核验手机、已安装 APK 摘要和签名。沿用文章 100 的首段同一行，分别使用已提交的中英文非空输入，每种最多四次。只在可信回焦且移层时命中检查全部成立后发一次点按。记录拒发与故障，首个有效漏点立即保留原始触点、焦点、覆盖层、视口、输入法、click 和双栏变化，停止后续输入。未获同次收缩证据时继续标待验。

两条退出路径各自保留 PID、任务及延时复核。新崩溃先收集原包的信号、线程、首帧和 Build ID，再分别核对 destroy 时间及同线程图形记录。不得跨设备或 WebView 版本合并归因。

## 给下一位 Agent 的备注

本地隔离树 `rssr-post040-android/RSS-Reader/target/strict-field/` 保存日志、`cold-{reuse,resume,final}/`、`cold-events.log`、`verify-old.py`、`replay-faults.cjs`、`summary.py` 与续测包。原始日志及 APK 不入库。增量 bundle 的前置提交为 `e02e87d5`，先检查是否已经在跑，避免重复调度。
