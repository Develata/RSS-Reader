# 双版本 WebView 退出对照、搜索后点按与六端重判

- 日期为 2026-12-18，作者 Codex。分支 `codex/android-exit-lifecycle`，状态 `validated`，限下列本地自动化。
- 固定构建、驱动和判分候选为 **`ce7818ea0c34403024b3cdca08409ba93616f9eb`**。旧 R8 对照为 `3cf8c379b9bb0ba1d34de4eda179f1999f668b6a`。
- 写交接前 HEAD 为 `200d5050f291b7bc11a02a8599d2976fb98dc3e9`。候选之后只有测试、CI 接线和文档变化。交接与[机器摘要](../testing/evidence/2026-12-18-webview-exit-six-hosts.json)另行提交。无 tag 或发布。

## 工作摘要

六端同一候选本地自动化 **60/60**，共 267 个必需断言。Android 15 更换 WebView 后与 Android 16 各补测 B01–B11，分别 11/11。额外退出对照中，旧包发生一次 SIGSEGV 和一次 SIGABRT，修复包 48 次退出全部正常。另一次启动未能确认首页，未进入退出动作。旧的 RenderThread 故障栈没有再次出现。新增 80 次系统触摸都收栏，仍未捕获搜索完全关闭后点按失效。

## 影响范围

- 先补[矩阵的进程证据要求](../testing/release-ui-coverage-matrix.md)，再加[采集回归](../../scripts/browser/android_task_state.test.cjs)，接入 [CI 的 Android UI 步骤](../../.github/workflows/ci.yml)。仅本地提交 `200d5050`，未触发远端工作流。
- 沿用[上轮](./2026-12-17-android-exit-lifecycle.md)的 Android 退出修复、`1243db9b` 的 B10/B11 判分和 `f9e0af88` 的搜索时序回归。未修改产品、交互、驱动、评分阈值、依赖或数据模型。
- 使用独立资料库与新建 AVD。Android 为 ARM64 模拟器，1080×2340、440 dpi、SwiftShader、LatinIME。没有实体手机或人工读屏证据。

## 关键变更

### 退出回执与版本对照

任务先消失时，采集器要等到本次主进程的退出记录，再分别读 system_server 报告的崩溃和应用 PID 的 crash 缓冲。新增三例覆盖迟到的原生崩溃、退出码 0 伴随已销毁互斥锁，以及上一次启动与其他包的噪声。临时副本单独去掉 `am_crash` 后，首例按预期失败。使用的原始时序和反例差异见证据包的 `collector/` 和 `ci/collector-counter.log`。

在同一台 API 35 模拟器 `emulator-5576` 上先用 WebView 124.0.6367.219，再安装 API 36 官方系统镜像内置的 133.0.6943.137。先核对包名、签名和设备端 APK 摘要，安装后从 WebView 服务、实际加载日志与设备端文件复核。两次 Android 构建均为 `AE3A.240806.019/12368160`，libhwui.so 的 SHA-256 不变。另在 API 36 的 `emulator-5578` 上用原装 133，系统为 `BE2A.250530.026.D1/13818094`。API 35 只在本轮隔离 AVD 内升级，未改其他 AVD 或用户设备。

| 安装包 | SHA-256 |
| --- | --- |
| 旧 R8，正式包名 | `9524441b8070553c56bab90bb764bee2a673b03af902ee6bdf519d88f91ef65b` |
| 候选 R8，正式包名、不可调试、本地签名 | `2b095ca0ee4a3c89671802edec82eb225790e32db1be1f509cd988c9e3402252` |
| 候选隔离包，B08 取证 | `2ae8a8f4a1d8d88ab318fc45780b211b7ee488369fd1748a4fd12f83c803bdad` |
| 两个系统实际加载的 WebView 133 | `f8de4be08a57064fcf3b81591a96ccc271f81f82f80af2938ca210f7886565d2` |

### 两次段错误的证据边界

**新捕获的旧包故障**见 `api35/old/05-resume-check/`。从启动器进首页，返回一次，按 Home，恢复同一任务，再按返回并核对仍在前台，第二次返回。任务 12、PID 3187 在 00:59:10.946 进入系统销毁记录。同毫秒两个 HWUI 工作线程报告锁已销毁。3 ms 后 TID 3204 报告同一 EGL 上下文不能同时绑定到不同线程，4 ms 时出现 EGL_BAD_ACCESS 和 Skia 上下文丢失。915 ms 时该线程收到 SIGSEGV，地址 `0x0`，墓碑只展开到 `libwebviewchromium.so+0x4e9b5ac`，Build ID 为 `ded47e362d7d55aec5351e475b8df0a6ef4b81a0`。退出前线程快照名为 Thread-5，墓碑为 Thread-6，以 PID、TID 和时间为准。系统另记 `am_crash` 和原生崩溃状态 11。另一次分次确认退出时，PID 4450、任务 18 在销毁后 1001 ms 收到 SIGABRT，见 `api35/old/11-confirm/`。

**历史故障**见 `history/` 和[当时交接](./2026-12-17-six-hosts-b08.md)。同一旧包的 PID 20213、任务 46 在销毁后 149 ms 由 RenderThread 访问 `0x40`，该 PID 没有 FORTIFY。墓碑的 `WebViewFunctorManager::destroyFunctor(int)+76` 与本次读回的 libhwui.so Build ID `ef1b07470a106b29f768d74baf71122d` 匹配。对应指令先取 `x9 = [x1]`，再读 `[x9, #0x40]`，当时 x9 为零。结合 [AOSP 对 functor 的遍历](https://android.googlesource.com/platform/frameworks/base/+/android-15.0.0_r3/libs/hwui/WebViewFunctorManager.cpp#349)，这能解释故障地址，尚不能确定谁令指针为空。新旧两次线程、栈顶、地址及诊断都不同，保留为两条线索。

**处置**。保留[现有 Android 入口](../../crates/rssr-app/src/main.rs)只在窗口销毁后收到 LoopDestroyed 时执行 `libc::_exit(0)`。它避开进程全局析构与仍在运行的图形线程并发，跳过 C 层退出回调和缓冲刷新。已确认收藏在新进程读回，未确认的写入仍无保证。没有提前终止进程、禁用硬件加速或加入等待。升级 WebView 本身未消除旧包的锁错误。两次 SIGSEGV 是否同根仍未确定。

## 验证与验收

### 自动化验证

| 六端正式计数 | 流程 | 必需断言 | 来源 |
| --- | ---: | ---: | --- |
| 正式 Web | 40/40 | 204 | 本轮实际同源服务器和 Chrome 159.0.8154.59 |
| Pages | 1/1 | 4 | 本地发布模式，2 个源、6 篇文章，重载复原 |
| macOS | 2/2 | 2 | 本轮 macOS 27.3 ARM64 原生宿主 |
| Linux | 2/2 | 2 | 本轮 Ubuntu 24.04.5 ARM64，WebKitGTK 2.52.6、Xvfb |
| Android | 11/11 | 34 | 同候选 API 35、WebView 124 原始回执重判 |
| Windows | 4/4 | 21 | Windows Codex 本轮真实宿主回传，Mac 独立重判 |
| 合计 | **60/60** | **267** | 无跨提交拼接 |

- 本机从固定候选执行 `bash scripts/run_ui_workflows.sh web`（附证据目录）、`bash scripts/test_pages.sh`、`python3 scripts/test_macos_ui_workflows.py` 与容器内 `bash scripts/native_ui/run_linux.sh`。参数与版本见包内 `ci/`。Web 和 Windows 使用 Node 22.24.0、Playwright 1.64.1。用 `scripts/check_ui_feedback_matrix.py` 逐端重算，再执行 `scripts/summarize_ui_matrix.py`。六份原始成绩与重判逐字节一致，Windows 跨平台比较只统一换行。汇总 SHA-256 为 `7f44400f3f85e2ea5a9cd24f4395cc94acf78a406f7ec56a32962edf0ea594ec`。
- Windows 11 26300.10251 x64，WebView2 159.0.4402.55，EXE SHA-256 为 `7e6e78f2b80da59657bf55ecc614ff2741e53f4120f64c99fb83202df50ead42`。W03 英文布局 0809 取消，中文 0804 选择，再单独用 0809 选择。核对原生 Edit 控件 1148、完整路径和文件名 `RSS Reader 中文 + (sample).css`，SQLite 独立读回只有夹具 CSS。两档宽度 1280 和 390 的阅读器回焦偏移均为 0，阅读器日志未见作用域提升警告。小包原件已核对 SHA-256，完整截图包保留在 Windows 的 `C:/rssr-ce7818ea/target/ce7818ea-windows-full.zip`，该大包的哈希仅由 Windows 端提供。Linux 和 Windows 夹具的后台刷新警告、Windows 观察器退出提示未对应到断言失败。
- `node --test scripts/browser/android_task_state.test.cjs scripts/browser/android_launcher.test.cjs scripts/browser/reader_tap_timing.test.cjs` 为 27/27。运行 `python3 scripts/test_ui_feedback_matrix.py`、`python3 scripts/test_ui_matrix_summary.py` 分别 35/35、4/4。运行 `python3 scripts/check_ui_feedback_matrix.py` 核对 66 个定义和 74 个字面入口。`actionlint .github/workflows/ci.yml` 使用 1.7.12 通过。上述测试未计入 60 项。上轮额外 Android 严格 Clippy 的两个基线提示本轮未重跑，见上轮记录。

### Android 换版复测

执行 `python3 scripts/native_ui/host.py android`，按设备传入 `--serial`、`--binary`、`--fixture-bin`、全新 `--output` 与选跑的 `--suite`。每组保留实际退出码。选跑过程缺其余套件，整体返回 1。包内 `partial.py` 逐组复核，要求已采来源均通过，按同设备、同候选与同安装包合并互不重复的原始来源，再用候选判分器完整重算。R8 身份没有 serial 字段，额外用设备端两次启动和死亡事件、PID 及实际加载的 WebView 版本核对归属。

| 环境 | 结果 | 首页提示 | 重开同一篇 | B08 阅读器 PID |
| --- | ---: | ---: | --- | ---: |
| Android 15 / 124，原矩阵重判 | 11/11 | 5011.3 ms | 100 已收藏 | 8887 |
| Android 15 / 133，换版后分组实测 | 11/11 | 5007.2 ms | 100 已收藏 | 18887 |
| Android 16 / 133，原装分组实测 | 11/11 | 5003.1 ms | 100 已收藏 | 7322 |

每组各 34 个必需断言。三组均先看到“再按一次返回键退出”，Home 恢复后未沿用旧提示，收藏从 false 变为 true，确认退出后从启动器打开新任务读回 true。隔离包和 R8 包的两次退出均过进程核对。三组 B08 的 `searchTap` 都在搜索消失且回焦后按下，命中正文并收起两栏。新两组独立于正式汇总，不将同一流程重复计分。

### 额外 R8 退出与最小复现

运行包内 `ci/sweep.sh`、`ci/sweep-swap.sh`、`ci/paired.py` 所记对照，使用 `exit-audit.py` 复核。前三组各执行三轮，每轮包含恢复后首按检查再确认、连续两次返回、分次确认、Home 恢复后分次确认。第四组在另一台 API 35 模拟器上交替跑六对 R8 驱动，各包含两次退出。只为对照在临时副本中改导入位置和各自固定源码身份，逐包验证安装摘要，不改产品或最终判断。驱动仅报告页面成功时，仍由 `scripts/android_ui_evidence.py` 拒绝退出异常的记录。

| 环境 | 旧包退出 | 含 FORTIFY | 其中致命信号 | 修复包无异常 / 退出 |
| --- | ---: | ---: | --- | ---: |
| 15 / 124，换版前 | 12 | 12 | SIGSEGV、SIGABRT 各 1 | 12/12 |
| 15 / 133，同机换版 | 12 | 11 | 0 | 12/12 |
| 16 / 133 | 12 | 12 | 0 | 12/12 |
| 15 / 124，交替对照 | 12 | 10 | 0 | 12/12 |
| **合计** | **48** | **45** | **2** | **48/48** |

- 旧包有 43 次系统记成正常退出但带 FORTIFY。候选 48 次均为 `EXIT_SELF`、状态 0，无匹配的 FORTIFY、致命信号、系统崩溃或 ANR。表内不含矩阵退出、历史样本、独立程序和未进入返回步骤的启动。重复实验不代表线上故障率。
- **单列启动异常**。换版后的候选第 5 次启动，PID 12805，`am start -W` 返回成功，9 次 UI 层级读取都没找到首页“文章”。未发送首次返回，无同 PID 的 crash 记录。缺当时截图，无法判定实际画面或归因。原记录在 `swap35/fixed/05-resume-check/`。保留先前完成的 4 次，重新安装同一 APK 后按原序补齐 8 次，见 `fixed-more/`，采集副本为后续未就绪增加屏幕截图。
- **独立 Android 程序**。见包中 `probe35/src/` 和 `probe35/tiles/src/`。仅 Activity、静态 HTML WebView 与 JNI，从 onDestroy 启动线程，交替走 C 的 `exit(0)` 或 `_exit(0)`。第一组单 WebView，在创建前注册回调，部分样本用 180 ms 诊断停顿。第二组不注册该早期回调，比较一个和四个 WebView。普通退出 20 次中 18 次有 FORTIFY，含两次 SIGABRT，直接退出 20 次均正常。两次致命信号均来自单 WebView、无诊断停顿的样本。独立程序复现了锁错误，未复现 SIGSEGV。

### B08 搜索关闭与正文焦点

另用系统输入命令复测同一隔离 APK、同一篇 `reader:100`、设备坐标 (541, 1140)。每组先校准视口。同进程交错测试紧邻输入与等待搜索移除且按钮回焦后再触摸。输入前定位原段落，关闭后不滚动、不补点、不改目标。保存搜索节点、IME、焦点、覆盖层、触点、命中、选字、click、工具栏变化和滚动。下表只算本轮附加输入，单列于三组 B08 驱动及[上轮 84 次](./2026-12-17-android-exit-lifecycle.md)。

| 环境 | 送达 | 搜索已关闭且收栏 | 与关闭重叠且收栏 | 未收栏 |
| --- | ---: | ---: | ---: | ---: |
| 15 / 124 | 20 | 15 | 5 | 0 |
| 15 / 133 | 30 | 23 | 7 | 0 |
| 16 / 133 | 30 | 22 | 8 | 0 |
| 合计 | 80 | 60 | 20 | 0 |

- Esc 50 次、按钮 30 次。关闭时软键盘显示 68 次、已用系统返回收起 12 次。12 次保留“阅读”，12 次有轻微水平移动。30 次等到搜索移除和回焦，另有两组各 10 次严格复跑上轮的按键顺序，含定时对照。文字由程序填入，未验证中文组合输入。
- 80 次按下时焦点均已回到搜索按钮。每次只收到一次可信正文 click，按下、抬起、click 都命中同段落，无选字、取消和滚动偏移。60 次合格输入的按下至 click 事件间隔为 0–158 ms，click 回调至收栏为 283.0–356.5 ms。另 20 次按下时搜索节点仍存在，保留在重叠组。
- 对照包中 `prior/`、`swap35/`、`alt/` 的 `system/pair/same-visit-sequence/visit-03/trace.json`。同一份驱动、Esc、坐标和键盘状态。历史 PID 21290 在 Esc 后 20 ms 按下，焦点仍是 INPUT，按下回调后 255.9 ms 才回焦，未收栏。新 PID 16760 和 10403 分别在 12 和 18 ms 按下，回焦分别早于按下回调 4.1 和 27.7 ms，均收栏。前一例搜索节点在按下后 52.3 ms 才消失。事件间隔与回调相对时刻分开比较。相同输入命令未必对应同一焦点时序，不能用固定延迟推断合格点按。

### 手工验收

人工 **0/6**。H03 TalkBack、H05 实体手机边缘手势缺实体设备。H01 VoiceOver、H06 实体键盘与中文输入法、H02 NVDA、H04 Orca 均未执行。按[矩阵的单页步骤和记录表](../testing/release-ui-coverage-matrix.md#原生-ci-与实机留证)续验，H01–H04 还要走共用沉浸阅读路径。模拟器、系统自动化与窗口输入布局不抵扣人工项。

## 结果

本候选六端本地自动化已齐。两版 WebView 支持保留当前退出修复，尚无证据要求再次修改产品或手势。人工待验、远端 CI 和发布决定各自独立。复核时 [PR #85](https://github.com/Develata/RSS-Reader/pull/85) 仍是开放草稿，main 为 `9cb28cc3`，head 为 `e605263e`，merge ref 为 `7c2dc349`。本地验证候选和这三个引用分别记录，未改 PR、推送、合并、发布或修改设置。

## 风险与后续事项

1. 优先在实体 Android 上用同一构建重复确认退出、Home 恢复和快速双返回。重开之前按任务号、包名、主进程 PID 保存 events、crash、exit-info、墓碑、WebView 与 libhwui Build ID。遇到信号 11 时先对线程、地址和栈顶分类，不能用没有互斥锁诊断排除崩溃。需要匹配的 WebView 符号或更完整调用栈才能继续定位 `0x0`。
2. 首屏未就绪若重现，先抓整屏、焦点窗口、Activity、层级、渲染进程和同一时间段日志，再决定是否重启。不要把未进入的退出检查计为通过。
3. B08 先读 `android/reader/acceptance.json` 的 `searchTap.events` 与 `processes/reader/ime.log`。若搜索已移除、回焦已完成且可信单击同一段落后两栏仍在，保存原始输入、截图、当前文章和 APK 哈希，与相同触点的成功轨迹对照，先在[生产监听器测试](../../scripts/browser/reader_tap_timing.test.cjs)中固定失败。未复现时保留[原有手势与焦点保护](../../crates/rssr-app/src/pages/reader_page/webview/reading_controls.js)。
4. 本轮环境问题均保留过程记录。Android 36 下载曾不完整，首次启动时镜像还未解压完，之后按官方清单复核完整文件，等待系统完成启动并确认启动器取得焦点。换版后的首次输入校准缺少 save-lock，补齐同哈希助手并换全新证据目录完成。Linux 用 HTTPS 取得缺失的两个依赖包并与 apt 索引校验后离线安装。首次离线重放对 Windows 观察器混合事件错误地假定都有 group 字段，已按事件种类分别核对窗口、布局变更和关闭回执，原始成绩未改。

## 给下一位 Agent 的备注

- 本地分支在 `/Users/develata/.codex/worktrees/reader-escape-scroll/RSS-Reader`。固定候选的独立检出在 `/Users/develata/.codex/worktrees/reader-verify-ce7818ea/RSS-Reader`，原始材料位于该目录的 `target/recheck/`。原主检出的两处在途改动与 #85 工作树保留。三台本轮模拟器和隔离 Linux 容器均已停。换版与 Android 16 测试设备停止前确认应用已卸载、端口映射为空、动画与显示软键盘设置恢复。
- 下载目录中的 `RSS-Reader-ce7818ea-six-hosts-webview.zip` 共 39,744,125 字节，SHA-256 为 `fbff0df69262054caaa737db1d8df6681023744ee306adb4e75fe5a48ae457ca`。本地工作副本与下载副本分别解压，1,858 个清单文件及清单自身共 1,859 个条目，含 231 张 PNG。未包含二进制安装包、密钥、SQLite、浏览器资料或构建缓存。
- 解压到空目录，使用包含候选对象的 Git 仓库执行以下命令。脚本从固定对象还原判分器，在临时目录依次核对六端、进程及触摸记录。两个副本的重判输出一致。包内 `README.md` 说明各组目录和计数边界。

```sh
shasum -a 256 -c SHA256SUMS
python3 replay-all.py /Users/develata/.codex/worktrees/reader-escape-scroll/RSS-Reader
```
