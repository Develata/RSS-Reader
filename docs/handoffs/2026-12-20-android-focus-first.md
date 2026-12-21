# Android 搜索先回焦命中、真机全新安装与首页渲染对照

- 2026-12-20，Mac Codex 与 Windows Codex 协作。状态 `validated`，限下列本地自动化和离线重判。无 tag 或发布。
- 分支 `codex/android-exit-lifecycle`，起点 `b5787ae62a56b10d0f19c195c7f1f94ae4ddf907`，交接前 HEAD `35b0956163e712d0911d774bbe20efaa025bd22a`。
- 产品候选 `ce7818ea0c34403024b3cdca08409ba93616f9eb`。[构建与逐次证据](../testing/evidence/2026-12-20-android-focus-first.json) · [验收矩阵](../testing/release-ui-coverage-matrix.md) · [上轮非空查询](./2026-12-20-android-nonempty.md)

## 工作摘要

真机抓到 3 条要求的轨迹。非空 Esc 后，按钮聚焦时搜索仍挂载且展开，随后观察到表单移除，按下、抬起、click 均在原段。3 次按下时视口已恢复，同一输入法请求仍在等待隐藏完成。视口仍收缩的交集本轮为 0。全新安装在原进程完成首启与确认退出。没有复现有效轻点后工具栏仍可见、两种 SIGSEGV 或持续零高度。

另发现独立的画面问题。同一 APK 在本机软件渲染的 4 个空模拟器上出现重影，宿主 GPU 的 3 个对照都正常。该异常不计入首启画面通过。

## 影响范围与关键变更

仅改 Android 验收脚本、回归及文稿。产品候选至验收 HEAD 的 crates、assets、Cargo.toml、Cargo.lock、build-support 无差异。重新核对 5 份 APK，ARM64 libmain.so 摘要均为 `d0d92141fed557cfe3775990ec5d61f34d11e3ccedd260cf83958fef9b96904a`。

- `a2c82cbe`、`88499aec` 先写判据。`c10381ba` 在 [时序分析](../../scripts/android_search_timing.py) 新增 `focusFirstTap`，要求单次可信回焦、连续归属、观察到移除早于实际按下及完整原段命中。保留 `strictNonempty` 的独立输入法与视口条件。
- `02823ec3` 在 [Release 驱动](../../scripts/browser/android_release_exit_workflow.cjs) 拒绝同名安装和保留记录，禁止覆盖，检查首启前后标志。[首页采集](../../scripts/browser/android_release_home.cjs) 先截帧再读树。准备态也有“文章”，空库还需有面积的空订阅提示。按包和实际内容判定，允许嵌套 WebView。
- `90e76c6e` 在 [离线核对](../../scripts/android_ui_evidence.py) 复核启动身份、各次采集区间和最终 XML，另记首次返回前的 OCR 观察。旧报告无新增数据时沿用原判据，不能补算全新安装。`35b09561` 覆盖 resize 通知晚于 click、两行相同标题和缺失早帧。

## 验证与验收

### 真机 B08

小米 2201123C，Android 15 / API 35，Google WebView 157.0.8103.50，Node 22.24.0、Playwright 1.64.1。Windows 在 `fieldce78` 隔离包原 PID 4375 运行 `focusfirst.cjs`，随后独立运行 `edge.cjs`。同一资料库、392 CSS px、`reader:100` 第九个非空段落。使用 CDP 送入可信触摸，每次只采一个点。关闭后不改焦点、滚动或补点。

| 预定条件 | 试次 | 命中原段 | 核对结果 |
| --- | --- | ---: | --- |
| 移除且回焦后立即采点 | F1、F4、F5、F8 | 0/4 | 前三次按下时已换段。F8 按下、抬起命中，click 才换段 |
| 两轴偏移归零且视口首次恢复时采点 | F2、F3、F6、F7 | 4/4 | 前三次先回焦。F7 先移除，4.2 ms 后回焦 |
| 另起立即采点对照 | E1–E6 | 0/6 | 全部先回焦，按下时均已换段 |

| 同段命中且先回焦 | 查询方式 | 回焦至观察到移除 | 移除至按下事件 | 按下回调至 onHidden |
| --- | --- | ---: | ---: | ---: |
| F2 | 中文沿用 | 41.0 ms | 6.6 ms | 431 ms |
| F3 | 中文新编辑 | 42.0 ms | 13.1 ms | 447 ms |
| F6 | 拉丁文沿用 | 34.8 ms | 10.3 ms | 431 ms |

14 次 Esc 时查询长度均为 2，未组词、重复或带修饰键。两份监听按同一事件时间匹配。每次按下与送达均落在本包同 PID、同令牌的隐藏请求和完成之间。14 次均无覆盖层或选区，阅读位置偏差 0，工具栏收起一次，重开查询匹配。原筛选已恢复。只将 4 次三处完整命中计为有效原段点按。中文及拉丁文为夹具查询，未做真实候选窗验收。

立即组采点时布局中心 y=546.09，减去 298.18 后触摸 y=247.90。9 次按下时偏移已归零，另一次在 click 时归零。F5、F8、E4 的 resize 回调分别晚于 click 6.8、8.1、7.5 ms。按回调顺序推断触点会误判。上述证据可以解释这批自动化换段，不能解释用户报告的未收栏，也无法定位系统键盘动画的确切一帧。

### 真机全新安装与退出

沿用同一原生库和资源，以独立应用 ID `io.github.develata.rssreader.freshce78v2`、名称 RSSR New 078 和临时测试签名生成不可调试 R8 包。SHA-256 为 `c1b94793e13e482454b9c20e57adcd2b46cccb3922050d2a8a35289ff544a47e`。通过两端会话传递 APK 差分，Windows 核对 v2/v3 签名、DEX、资源及安装后摘要。

首次安装被系统取消。复查包名含保留数据在内仍为空，获用户确认后只重试一次。用户 0 安装前无包、历史进程、任务，安装后 `stopped`、`notLaunched` 均为 true，启动后均为 false。仅发一个 MAIN/LAUNCHER 意图，COLD，PID 11464、任务 7013。

| 从启动命令前起算 | 证据 |
| --- | --- |
| 914–1260 ms | 早帧。Windows 看图确认单标题、单套导航与工具栏、0 篇、空订阅提示完整，无旧退出提示 |
| 1893–4358 ms | 首份 XML 只有 2 个本包节点，未就绪 |
| 6184–8584 ms | 第二份 XML 有 33 个节点，标题、主区和空库提示均有面积。随后 8 份同样完整 |

Windows 临时脚本限定恰有一个 WebView，因同边界内嵌两层而报 `home not ready before Back`。保存原始失败和红绿重放。Mac 核对原始节点摘录、截图摘要、前后台归属与原 PID。完整 XML 的层级和原图由 Windows 核对，早帧、home-9、续验和返回前的画面摘要一致。home-6 不同，排除该帧的视觉结论。采样结束时刻不能当作首绘时间。

原进程上首按提示“再按一次返回键退出”，间隔 2550 ms 再按。任务和最近记录移除，进程事件及系统记录均吻合，EXIT_SELF 状态 0。3533 ms 后复查一致，无崩溃。退出后前台不是桌面，未执行可选真机快速双返回。新隔离包留在手机，原有测试包及用户资料保留。

### Mac 模拟器、退出与旧样本

7 个新建 API 35 ARM64 空环境，无快照。固定 Android 构建 AE3A.240806.019/12368160、libhwui 和不可调试 APK `2b095ca0ee4a3c89671802edec82eb225790e32db1be1f509cd988c9e3402252`。133 从同签名系统镜像安装并核对设备文件和进程加载记录。

| 实际 GLES 后端 | WebView 124.0.6367.219 | WebView 133.0.6943.137 | 返回前系统截图 |
| --- | ---: | ---: | --- |
| SwiftShader / ANGLE | 2 | 2 | 4/4 重复标题和导航，未正常显示空库提示 |
| 宿主 GPU | 1 | 2 | 3/3 单标题，空库提示可见 |

7 次早帧均为空白。首树 3 次无根、4 次为外壳，均在原进程到达有面积的标题及空库内容。最终树各有一个标题。host133 另截到“正在准备你的阅读入口…”和标题同时出现。前四次原始 XML 经最终规则重判，随后新建 explicit124、finalsoft133、finalhost133 三组运行最终驱动。显式指定 swiftshader 仍实际使用 swangle。与后端有关的重影可重复，尚未证明具体绘制故障位置或其他平台表现。

- `node scripts/browser/android_release_exit_workflow.cjs <serial> <inputs> <output>` 在固定候选目录调用当前驱动。7 组每组 3/3 返回断言通过。B09 的退出提示判断与首启画面专项分列。
- `rssr_back_navigation_acceptance.cjs --home-only true` 和 `--reader-only true --reader-host true` 在 api124、api133 各用隔离资料库实测 5/5 和 9/9。按 [矩阵检查器](../../scripts/check_ui_feedback_matrix.py) 的 grade 重判 B08–B11，各 5、3、3、2 项通过。模拟器的 B08 是空查询，单列于真机。
- 14 个 Release 退出进程和 4 个隔离包退出进程均核对 PID、任务、启动与死亡事件、EXIT_SELF 状态 0 及崩溃记录。延迟至少 1600 ms 后再查 crash、main，未见两种 SIGSEGV、FORTIFY 或 ANR。7 台测试环境关闭前已确认应用命名空间和端口转发为空。
- **旧证据**只重放。PID 20213 为 RenderThread / libhwui 的 destroyFunctor+76，地址 0x40。PID 3187 有两条 FORTIFY，Thread-6 / libwebviewchromium.so，地址 0。PID 12805 的历史启动在外壳后连续 8 份主区高为零且缺标题。本轮没复现，未证明两类崩溃同根、已消失或与重影相关。

### 本地自动化与人工边界

基线 Node 22 相关测试 43 项、Python 矩阵 49 项通过。保留新断言首次失败和最终结果。

- Node 22.24.0 运行 `node --test scripts/browser/{android_task_state,android_launcher,reader_tap_timing}.test.cjs`，48/48。Node 24.24.0 运行 `node --test scripts/browser/*.test.*`，65/65。两套有重叠。受控 Chromium 回放仅作回归。
- `python3 scripts/check_ui_feedback_matrix.py` 核对 66 条定义、74 个入口。`test_ui_feedback_matrix.py` 52/52、`test_ui_matrix_summary.py` 4/4、`test_prepare_android_bundle.py` 3/3。改动的 Python 文件 Ruff 通过，`git diff --check` 通过。
- H01 VoiceOver、H02 NVDA、H03 TalkBack、H04 Orca、H05 物理边缘、H06 实体键盘与中文输入法均未执行，0/6。未刷新其他平台或整套六端成绩。

## 结果、风险与后续事项

没有改动产品时序、焦点或退出行为。下次 B08 在有效原段未收栏时保留首例，逐事件核对选区、覆盖层、click、回焦及 280 ms 等待期。先用原时标建立失败回归。要区分页面与系统合成重影，下一组宜在同一空库隔离调试包、同 PID 对照 WebView 页面截图和系统截图，再跨后端复测。持续零高度时保留相邻帧、渲染进程与同 PID 日志，禁止重开冲掉现场。

## 给下一位 Agent 的备注

本地证据目录 `target/android-focus-fresh-20261220`。Mac 的 `~/Downloads/RSS-Reader-ce7818ea-android-focus-first-20261220.zip` 共 290 项，SHA-256 为 `2af7cad7b05f1c69dc887fe33c49cbef4049b97972583865d4263986c0fd72de`。重新解压后 289 项摘要全部匹配。在仓库根目录运行包内 `python3 -B "$D/verify.py" | cmp - "$D/verdict.json"` 和 `node "$D/audit-history.cjs" | cmp - "$D/history/faults.json"`，均逐字节一致。D 指解压目录。Mac 仅将 4 份回传档案作为数据核验。手机原件在 Windows 的 `E:\rc78\fresh-02\first`。

远端 main `9cb28cc3`，#85 开放草稿 HEAD `e605263e`，合并候选 `7c2dc349`。原主检出两处修改与 #85 工作树均保留。未推送、变更 PR、发布或触发远端工作流。
