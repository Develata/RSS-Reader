# Android 窗口最小宽度变化与 Activity 生命周期

- 日期：2027-01-01
- 作者 / Agent：Codex
- 分支：`codex/fix-android-window-resize`，从 `codex/fix-directory-resize` 分出
- 当前 HEAD：`885c70c76f638df26d493f4a1e4575f0736e96b5`（交接前）
- 相关 commit：`2efdf5f2b9928a1cd7de78a77060fe3db50db6ca` 为对照，`885c70c7` 为打包变更
- 相关 tag / release：v0.5.2 之后的本地候选
- 状态：`validated`（限定下述 Android 自动化）

## 工作摘要

列表从侧栏切换到抽屉时，固定短边的原生缩窗已经通过。改变短边时，同一包会重建 Activity 并更换进程。用一位配置的对照实验复现后，单独修正 Android 打包。未改变目录模式、页面交互或退出策略。

## 影响范围

仅影响 Android 生成工程的主 Activity 及打包脚本测试。原始 Web 与桌面布局修复独立送审。未修改 Rust、Kotlin、存储或签名配置。

## 关键变更

- 缩窗时系统报告配置变化 `0xd00`，其中 `screenLayout` 和 `screenSize` 已由模板声明，缺少 [`smallestScreenSize`](https://developer.android.com/guide/topics/manifest/activity-element#config)。[打包准备脚本](../../scripts/prepare_android_bundle.py)将它加入现有整数资源。当前模板的结果从 `0xc00005a0` 变为 `0xc0000da0`。保留模板标记、系统资源和字号处理。重复处理上次生成的工程时也会补齐这一位。
- [回归测试](../../scripts/test_prepare_android_bundle.py)覆盖当前模板、模板已有声明、旧资源升级、重复处理、空值、未知标记及其他 Activity 不变。

## 验证与验收

### Android 15 隔离模拟器

API 35 ARM64、系统 WebView 124.0.6367.219。专用模拟器，测试 APK 使用独立包名，R8 包仅用临时密钥签名。测试进程、资料库与用户日用安装隔离。

1. 对照包固定短边 300、宽度依次为 1200、390、1200、320、1200、1000、1001、720、1200，PID 2453 及页面不变。窄屏回调内和稳定后均无空列或工具栏溢出。
2. 高度改为 1600，宽度从 1200 缩至 390，首次 CDP 观测到页面断连，系统事件记录 PID 2151 退出、2259 启动。保留该次失败。两次前置试验分别遇到 WebView 不支持浏览器下载配置、种子库标记位置错误，均未到达缩窗动作。后续按仓库驱动设置 `noDefaults` 和应用私有目录。
3. 断开 CDP，用系统界面树确认宽屏就绪后再缩窄。对照包、仅改配置的实验包、对照包依次执行。在相同构建上检查 APK 内容，排除签名元数据后只有 `resources.arsc` 不同。宿主和 R8 包各只有一个字节从 0x05 变成 0x0d。用 `aapt dump xmltree` 和 `aapt dump --values resources` 交叉核对。

| 组别 | 缩窗前后 PID | 系统记录 |
| --- | --- | --- |
| 对照宿主，两次 | 3162 → 3299、3807 → 3951 | 均为 `wm_relaunch_resume_activity`，旧进程 `EXIT_SELF 0` |
| 仅改资源的实验宿主 | 3538 → 3538 | 无重建 |
| 修复提交重新构建的宿主 | 4632 → 4632、4906 → 4906 | 均无重建 |
| 对照 R8 | 5177 → 5319 | 重建，旧进程 `EXIT_SELF 0` |
| 修复提交的 R8 | 5562 → 5562 | 无重建 |

4. 在 `885c70c7` 上重新执行宽度序列，高度 1600、密度 160、根字号 20 px。PID 4239 和页面标记始终不变。390 和 320 时工具栏可用宽度分别为 354、284 px，等于内容宽度。再分别保持搜索词 `Directory 72` 和打开的 `Directory 72 Alpha 09/02`，各做一次 1200 → 390 → 1200，搜索框读回与文章标题均保留。

### 自动化命令

- `python3 scripts/test_prepare_android_bundle.py` 初次对旧实现新增用例后出现三项断言失败、一项异常。最终 7/7 通过，`git diff --check` 通过。
- 按[构建说明](../roadmaps/android-release-roadmap.md)重新执行 `dx bundle`、资源准备、Gradle、`scripts/native_ui/android_package.py` 和 `scripts/native_ui/host.py android`。独立模拟器 11/11 通过。宿主 SHA-256 为 `6880b2c15c5e0a8453e3862d38102ec491c60c3f043f5b8af9c2bed419c882ce`，R8 APK 为 `9784a68194e456baeaab59687f710f159091e62a7c8fb63b7f3ad62378611d97`。
- B08 空和非空查询点按均成功。非空查询先回焦，20.3 ms 后移除搜索层，再过 28.7 ms 按下，视口已经恢复。严格窗口未命中。宿主与 R8 包的 4 个退出 PID 均为 `EXIT_SELF 0`，延迟复查崩溃缓冲为空。

### 手工验收

H01–H06 暂未执行。未在实体折叠屏或真机分屏环境复验，未覆盖正式签名升级。

## 结果

最小宽度变化引起的进程重启已独立复现并通过本地修复验证。该重启有明确的配置重建事件，没有捕获两类历史 SIGSEGV 的信号或线程栈。继续单独保留两项崩溃调查。

## 风险与后续事项

仅在本地提交。后续送审应基于合入后的主线核对差异并重新构建。发布前补验系统分屏、折叠设备和原生输入法。当前验证没有对系统回收后的状态恢复作出保证。

## 给下一位 Agent 的备注

原仓库 `target/review-resize-0101/` 的 `wm-*`、`r8-*`、`resize-native-*` 记录对照和实验，`fix/` 记录重新构建结果。仅在专用空模拟器上运行。先确认原物理尺寸和密度均无覆盖，再设置 160 dpi，使用 `adb -s <serial> shell wm size 1200x1600` 和 `390x1600` 切换。对齐 PID、事件中的任务号、页面身份和 `dumpsys activity exit-info`，最后恢复测试尺寸和密度。旧进程正常退出不能单独证明页面连续。
