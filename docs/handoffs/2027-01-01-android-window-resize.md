# Android 窗口最小宽度变化与 Activity 生命周期

- 日期：2027-01-01
- 作者 / Agent：Codex
- 分支：`codex/fix-android-window-resize`，从 `codex/fix-directory-resize` 分出
- 送审 HEAD：`7625d60f4e2ded3ec2719ae822d0ffdcab97ee27`（晚间交接前）
- 相关 commit：`2efdf5f2b9928a1cd7de78a77060fe3db50db6ca` 为对照，`885c70c7` 为打包变更
- 相关 tag / release：v0.5.2 之后的候选，未发版
- 状态：`validated`（限定下述自动化，PR 仍为草稿）

## 工作摘要

列表从侧栏切换到抽屉时，固定短边的原生缩窗已经通过。改变短边时，同一包会重建 Activity 并更换进程。用一位配置的对照实验复现后，单独修正 Android 打包。未改变目录模式、页面交互或退出策略。

## 影响范围

仅影响 Android 生成工程的主 Activity 及打包脚本测试。原始 Web 与桌面布局修复独立送审。未修改 Rust、Kotlin、存储或签名配置。

## 关键变更

- 缩窗时系统报告配置变化 `0xd00`，其中 `screenLayout` 和 `screenSize` 已由模板声明，缺少 [`smallestScreenSize`](https://developer.android.com/guide/topics/manifest/activity-element#config)。[打包准备脚本](../../scripts/prepare_android_bundle.py)将它加入现有整数资源。当前模板的结果从 `0xc00005a0` 变为 `0xc0000da0`。保留模板标记、系统资源和字号处理。重复处理上次生成的工程时也会补齐这一位。
- [回归测试](../../scripts/test_prepare_android_bundle.py)覆盖当前模板、模板已有声明、旧资源升级、重复处理、空值、未知标记及其他 Activity 不变。

## 验证与验收

### 首次验证 · `885c70c7` · Android 15 隔离模拟器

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

### 晚间送审与独立复验

[PR #95](https://github.com/Develata/RSS-Reader/pull/95) 合入后，同步主线 `afa17d81` 到本分支。核对 [PR #96](https://github.com/Develata/RSS-Reader/pull/96) 的完整差异，执行文件只有打包准备脚本和对应测试。送审 HEAD 为 `7625d60f4e2ded3ec2719ae822d0ffdcab97ee27`，GitHub 合并候选为 `fb98065ab0e2a70d3e1323d465858b7bf5a26fa4`。二者的树均为 `c17c8d2ae32b6cc7b6cbb6357c201bbb73e273d5`。

- Rust 1.101.0 的 `cargo fmt --all --check`、工作区和各 crate 的 Clippy 与测试通过。原生及边界检查 23 组，Android 和 Wasm 21 组，工具和脚本 22 组，含 `python3 scripts/test_prepare_android_bundle.py` 7/7。工具使用 Node 24，浏览器与模拟器使用 Node 22、Playwright 1.64.1。
- 重新构建送审 HEAD。用 `aapt dump --values resources` 核对宿主和 R8 包均为 `0xc0000da0`。宿主 APK SHA-256 为 `48a02dc9aa3b596491ab5c2848cb432e2be879d4f86f580e0a1fbec0fa76bd3c`，R8 为 `8e1183e8fe2da261b73a0c12e8cd726bb15fd1d6dab161923784f9ba6638000c`。
- 复用上文实测步骤。在专用 API 35 ARM64 模拟器上，PID 2396 和 WebView 页面标记在 8 次连续缩放中均保持不变。搜索和阅读各做一次 1200 → 390 → 1200，搜索框和文章标题读回一致。不接 CDP 的 R8 对照中，旧包 `2efdf5f2` 的 PID 2343 → 2554，伴随 `wm_relaunch_resume_activity` 和 `EXIT_SELF 0`。新包 PID 2795 → 2795，未重建。以上均为临时签名的测试包。
- 通过 `scripts/run_ui_workflows.sh web`、Pages 冒烟、`scripts/test_macos_ui_workflows.py`、`scripts/native_ui/run_linux.sh` 和 `scripts/native_ui/host.py android`。用 `scripts/summarize_ui_matrix.py` 独立重判本地 56/60，Web 40、Pages 1、macOS 2、Linux 2、Android 11。Windows 4 项无本地证据。Android 两次普通点按均成功。非空查询先回焦，169.7 ms 后移层，再过 141.3 ms 按下，视口已恢复。4 个退出 PID 的延迟复查均无崩溃记录。
- macOS 27.3 应用在隔离资料库下完成 8 次尺寸观测，目录开合回焦正常。宽屏时辅助功能接口的相邻按钮矩形重合 1 点，最初的严格矩形断言失败。独立系统 WKWebView 中实测按钮宽均为 44 CSS px，相邻边界相接。将各按钮左右边界向外取整后，和原生辅助功能矩形逐项一致。对照 v0.5.2 与本次构建，稳定后各宽度的 `elementFromPoint` 采样完全相同，离右边缘 0.75 px 的采样可命中下一项，中心均命中自身。这是几何和命中查询，未对真实手指落点作结论。未修改布局或放宽仓库断言。

### 远端验收和异常记录

[Pages](https://github.com/Develata/RSS-Reader/actions/runs/53142741147) 在 PR 上构建和冒烟通过，跳过部署。[CI](https://github.com/Develata/RSS-Reader/actions/runs/53142741023) 各轮使用同一个合并候选。核对 GitHub 压缩包 SHA-256 后，使用 `scripts/summarize_ui_matrix.py` 分别复核 `--ci` 和加入 `--pages` 后的结果。仅复跑 Android 和下游汇总，每轮的 Android 11 项统一取自该轮，保留非 Android 的同 SHA 成功回执。

| 轮次 | 六端结果 | 现场与判定 |
| --- | --- | --- |
| [首轮](https://github.com/Develata/RSS-Reader/actions/runs/53142741023/job/164565795234) | 57/60 | B05 长按选中和粘贴均读回 `Reading`。清空并提交后，`dumpsys input_method` 返回部分输出、退出码 255、空 stderr。随后恢复字号和键盘设置均报 `device offline`。B04 自身断言通过，整组中断后 B04、B05 判失败，B06 缺证。 |
| [第二轮](https://github.com/Develata/RSS-Reader/actions/runs/53142741023/job/164568674764) | 58/60 | B04–B06 均通过。B02 捕获场景首个系统返回键发送前，`assertForeground` 未确认测试包位于前台，因此拒绝注入。CDP 仍连接，PID 2998 的崩溃日志为空，缺少该次原始前台清单。B01 和 B02 随整组判失败。 |
| [第三轮](https://github.com/Develata/RSS-Reader/actions/runs/53142741023/job/164572046025) | 60/60 | Android 全组 11/11，CI 最终 19/19。正式 Web 40、Pages 1、macOS 2、Linux 2、Windows 4 均来自同一合并候选的首轮。 |

三轮 Android 宿主 APK 的 SHA-256 相同，均为 `1600ebf2547ac16ac58e3ed26c24762e06e82ab7a39c22b8b8bc8a3dfd43045a`。各轮本地重判的 59 项汇总与当轮远端 `ci-matrix.json` 均逐字节一致。最终包含 Pages 的重判文件 SHA-256 为 `c5acb4a0df16a54503a064f92990805c4e8a5a04d821881ed127d38a326fc061`。

合并候选三轮 B08 空与非空查询共 6 次点按均成功，非空查询先回焦，移层后分别为 447.1、503.6、512.4 ms 按下，视口已恢复。严格窗口 0/3。确认退出采集的 12 个 PID 均为 `EXIT_SELF 0`，未捕获两种历史 SIGSEGV。没有新增实体手机证据。

首轮的隔离错误注入验证了一个采集边界。`scripts/browser/android_ime_state.cjs` 遇到无 stderr、无信号的退出码 1 时，询问 `adb get-state`。若确认 offline 才在重验前台及 WebView 焦点后重读。退出码 255 时未探测连接状态。不能仅凭 255 或稍后的离线记录推断最初失败的原因。

另在独立 API 35 ARM64 模拟器，用送审 HEAD 的同一宿主 APK 连跑三次 `python3 scripts/native_ui/host.py android --suite back --suite input`。只记录两种只读系统查询的返回值和时延，保持输入和断言不变。每轮 B01、B02、B04、B05、B06 逐项通过，129 次前台查询及 18 次输入法查询均正常。专项未运行其他组，整表报告缺项且进程返回 1，未计入六端结果。下次应同步留存失败时的退出码、前台清单及设备连接状态，避免重放输入或移除前台保护。

原检出 `target/android-window-review-0101/` 留存回执。原生对照在 `resize-native-*/`、`r8-*/`、`base/r8-*/`、`real-resize-*/` 和 `wk-edges/`，专项回执和查询原文在 `diag-*/` 与 `read-trace-*/`，远端重判在 `pr/`。本轮创建的四个测试模拟器和并行构建工作树均已回收，用户附件保留。

### 手工验收

H01–H06 暂未执行。未在实体折叠屏或真机分屏环境复验，未覆盖正式签名升级。

## 结果

最小宽度变化引起的进程重启已独立复现并通过本地修复验证。该重启有明确的配置重建事件，没有捕获两类历史 SIGSEGV 的信号或线程栈。继续单独保留两项崩溃调查。

## 风险与后续事项

PR #96 保持草稿，尚未合并。后续优先补足 B05 断连与 B02 前台判定的取证，分别排查，保持判分和输入保护。发布前补验系统分屏、折叠设备和原生输入法。当前验证没有对系统回收后的状态恢复作出保证。

## 给下一位 Agent 的备注

原仓库 `target/review-resize-0101/` 的 `wm-*`、`r8-*`、`resize-native-*` 记录对照和实验，`fix/` 记录重新构建结果。仅在专用空模拟器上运行。先确认原物理尺寸和密度均无覆盖，再设置 160 dpi，使用 `adb -s <serial> shell wm size 1200x1600` 和 `390x1600` 切换。对齐 PID、事件中的任务号、页面身份和 `dumpsys activity exit-info`，最后恢复测试尺寸和密度。旧进程正常退出不能单独证明页面连续。
