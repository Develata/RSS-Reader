# Android 搜索关闭后的触点保护和退出崩溃取证

- 日期：2026-12-26
- 作者 / Agent：Codex
- 分支：`codex/android-v040-field-evidence`，仅本地
- 当前 HEAD：`67fb63a091eb875ba3a8923547bea8c5dce340e2`（本次证据与交接的父提交）
- 相关 commit：基线 `e02e87d51474ada59bbbed9cda826987025cd1f1`，探针 `6b539505`，崩溃取证 `67fb63a0`
- 相关 tag / release：`v0.4.0` 为脚本基线，设备包另有来源
- 状态：`validated`（仅限脚本、旧证据重判与隔离模拟器）

## 工作摘要

保留 B08 严格窗口定义，解决取证脚本遇到原值写回就停止的问题。把历史两类 SIGSEGV 与各自故障线程的图形错误分开核对。未修改产品代码、验收通过条件或系统设置。

## 影响范围

- Android 调试版阅读器和空库 R8 包的独立观测。脚本与测试在 `scripts/browser/`，使用方法见[固定隔离包](../testing/android-field-packages.md)和[退出复验](../testing/android-installed-relaunch.md)。
- 两套包均来自 `3231b623afc468486e51793d2f2c4d7fb96df1f5`，versionCode 98768。包名、证书、APK SHA-256、逐次采样摘要、崩溃首帧与归属见[证据索引](../testing/evidence/2026-12-26-android-field-evidence.json)。这些测量不计入 v0.4.0 和 PR #88 的验收。
- 未推送，未包含在 PR #88。人工验收独立保留。

## 关键变更

- B08 的旧观察器会拦截搜索层移除时正文中的全部待处理变更。在真实 `image_events.js` 下重现了四张图各四次属性写回。新的可选观察器逐条比较旧值与最终值。只允许原段落外、正文内、仍连接的图片重复写入四个已有非空属性。目标内写入、先变再还原、缺旧值、文本、子树、图片地址或其他属性变化仍中止。观察器只能读取一次，取消后失效。
- 保留原来的回焦、搜索层、可见性、选区、行框及逐点命中检查。未向正常矩阵加入等待或补点逻辑。没有旧值的历史材料不能事后判为可发点。
- 出现原生致命信号，先配对故障进程、线程、包名、地址和 debuggerd 首帧，再筛选同日同 PID/TID、信号前 1–2000 ms 的 Chromium 图形标记。仅保存类别和时差。`null` 表示无可用日志，`[]` 表示本次读取未找到匹配标记。排除镜像日志、其他线程和同毫秒记录。

## 验证与验收

### 自动化验证

- 旧探针拦截同值写入，旧采集器缺少图形证据。新增回归先失败再通过。`node --test scripts/browser/{android_task_state,android_installed_relaunch,android_launcher,reader_tap_timing}.test.cjs` 在 Node 24、Playwright 1.64.1 下 59/59。`python3 scripts/test_ui_feedback_matrix.py` 53/53，`python3 scripts/native_ui/test_android_field.py` 9/9。
- `android_field_device.py` 核对专用 APK，Android 15 arm64、WebView 124.0.6367.219、隔离 AVD。以 `android_installed_relaunch.py` 对 Cold 运行两组，每组启动、确认退出、重开、确认退出。旧采集器和新采集器各两次，4/4 均移除任务、进程正常退出，至少 1.5 秒后复查。未观察到两类 SIGSEGV。
- Tap 隔离库文章 100，WebView CDP，原段落同一行。共 11 次准备。A1 因上下文不支持触摸而无按下事件，A3/A5 英文仍在组词，Escape 未关闭搜索，无发点。其余中文四次、英文加空格提交四次，均先可信回焦、后移除搜索、再按下。每次待处理的 16 条均证实为同值写入。移层到按下 1.2–24.1 ms，按下、抬起、click 均命中原段，8/8 双栏收起。ImeTracker 仍处于隐藏过程中，但按下时视口未收缩，严格窗口 0/8。使用 `scripts/android_search_timing.py` 逐条判定，未用模拟器替代真机。
- 旧证据重判。逐个核对四份小米 2201123C 回传包的 SHA-256 及解压字节。Android 15、WebView 157.0.8103.50，Q1–Q8 同段点按均正常，严格 0/8，D1、M1 未触发正文输入，Cold 旧记录 3 次。另核对 12 月 18 日历史崩溃归档。`RenderThread` 进程 20213、线程 20227，libhwui 的 destroyFunctor+76，地址 0x40，缺少匹配的主日志。`Thread-6` 进程 3187、线程 3204，libwebviewchromium.so，地址 0x0，同线程提前 912 ms 出现上下文占用，提前 911 ms 出现 EGL_BAD_ACCESS 和 Skia 上下文丢失。不能据此断定根因，不能将两类合并。
- 本地证据目录在 `rssr-1a0c-focus-diagnostic/RSS-Reader/target/post-v040/`。保留 `avd-A*.json`、`cold-baseline/`、`cold-after/`、`history.py`、`historical.cjs`、`history-faults.json`、`evidence.py` 和 `logs/`。该目录不入库。

### 手工验收

H01–H06 按约定均未执行。真机自动化与人工分开计数。

## 结果

本轮 Windows Codex 主机不可达，未取得新回执，新增可核实的真机样本为 0。有效输入漏收栏和两类崩溃均未在本轮模拟器上复现。没有据此改动用户交互或退出逻辑。

## 风险与后续事项

- 重新连接后先查询在途任务与已有回执。使用已安装且摘要一致的 Tap 和 Cold，不更新、不清数据。非空中英文输入结束组词后，同一次记录必须同时满足 `focusFirstTap && strictNonempty`。保留系统输入法请求和完成时间、焦点、移层、原始按下时刻及交付延迟。若发生有效漏收栏，立即保全与成功组相同输入轨迹及工具栏变化，先做最小失败测试。
- 崩溃按 PID 和任务独立归档，核对 Build ID、故障线程、退出原因及延时复查。只有前序日志还无法判断是否同因。

## 给下一位 Agent 的备注

本机上述目录备有 `Windows-Codex-67fb63a0.md` 和仅含两项测试提交的 `rssr-android-field-67fb63a0.bundle`。需要 `e02e87d5` 前置提交。复用前确认目标设备、包及证书，禁止绕过系统确认或操作日用资料库。
