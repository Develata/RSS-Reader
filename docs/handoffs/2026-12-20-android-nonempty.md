# Android 非空搜索时序、真机严格命中与启动首帧

- 2026-12-20，Codex。Windows 真机及 Mac 本地采集于 12 月 19 日，次日完成独立复判和交接。
- 分支 `codex/android-exit-lifecycle`，起点 `2dbbabd8`，交接前 HEAD `eae4a6a5537dad96d945c8e711011871e71ee8a7`。
- 固定产品候选 `ce7818ea0c34403024b3cdca08409ba93616f9eb`。状态 `validated` 限下列专项。无 tag、发布、合并或远端写入。
- [构建、原始摘要和逐次结果](../testing/evidence/2026-12-20-android-nonempty.json) · [验收矩阵](../testing/release-ui-coverage-matrix.md) · [上一批空查询实测](./2026-12-19-android-ime-window.md)

## 工作摘要

非空查询取得 3 条严格完整点按。D1 由仓库观察器直接记录可信 Esc 的查询长度、修饰键、组合和重复状态。15、16 的非空值由第二个只读监听器按同一 Esc 时间戳核对。3 次均命中原段并收起工具栏。另有 11 次触摸在按下时已换段，保留失败。未复现有效点击原段后两栏仍可见。

真机 R8 进程冷启动后退出 3/3 正常。两次先截到可见首页，随后读取的首份系统层级仍只有外壳。该现象不能解释历史上连续 8 份主区域高度为零的记录。

## 影响范围

只改自动化、判分反例和文档。固定候选至本次交接的产品代码、资源、构建支持和 Rust 依赖无差异。Mac 重新计算 4 个 APK 的 SHA-256。4 份 ARM64 库摘要均为 `d0d92141fed557cfe3775990ec5d61f34d11e3ccedd260cf83958fef9b96904a`。

Windows 端使用小米 2201123C，Android 15 / API 35，Google WebView 157.0.8103.50。沿用已安装隔离包 `io.github.develata.rssreader.fieldce78` 和 `io.github.develata.rssreader.fieldce78r8`。核对 APK、设备、前台、用户及 PID。不重装、清库、强停或调整系统输入法。结束时已恢复隔离列表、清空本轮筛选、关闭输入法。

## 关键变更

- `5c823320`、`baca19bc` 先后补充矩阵的非空按键、回焦、故障栈、启动层级与截图判据。
- `d1b95ce7`、`eae4a6a5` 在[触摸观察器](../../scripts/browser/android_search_tap.cjs)跟踪起始编辑框，只采集长度和事件状态。另记失焦、回焦时的展开状态。[离线分析器](../../scripts/android_search_timing.py)将按下、完整命中和非空查询分开，组合态不能算严格命中。补充真实 Chromium 搜索框默认动作、两种宿主回调顺序、密码框隔离与无效证据反例。
- `058a28eb` 在[首页采集](../../scripts/browser/android_release_home.cjs)额外保存首次出现零面积主区域的层级和相邻帧。[离线校验](../../scripts/android_ui_evidence.py)核对末次主区域与 XML。[退出采集](../../scripts/browser/android_task_state.cjs)只在发现对应致命信号时查找系统打印的 #00 帧。用带时间的原始信号行定位，再按本包、故障 PID、线程、地址和同一报告进程筛选。缺栈仍保留原始错误。

## 验证与验收

### 真机 B08

Windows 端按预案运行 `nonempty.cjs`、`continuation.cjs`、`reopen.cjs`、`direct.cjs`。同一隔离资料库、PID 4375、392 CSS px、`reader:100` 第 9 个非空段落。CDP 送键，在已观察到搜索消失且按钮回焦时按可见坐标发一对触摸。收稳对照另等视口和输入法恢复。未补点或改投其他段落。中文和拉丁文是夹具查询，未宣称真实中英文候选窗覆盖。

共 16 次准备，15 次实际正文触摸。所有触摸的按键时查询长度均为 2，均有可信 input 和 search 将编辑框长度置零，滚动差为 0，两栏各收起一次。下列分组互斥。

| 样本 | 次数 | 观察与结论 |
| --- | ---: | --- |
| 15、16、D1 | 3 | 按下、抬起及 click 均在偏移 298.18 px 时命中同段。严格窗口完整通过。 |
| 18–22、R1–R4、D2、D3 | 11 | 采点偏移 298.18，送达按下时偏移已归零。布局中心 y=546.09，送出的可视坐标 y=247.90，最终 click 在 y=248，三处都换段。判失败。 |
| 23 | 1 | 收稳后完整命中，按下回调晚于系统隐藏完成 1,335 ms，仅计对照。 |
| 17 | 1 | 上一次拉丁文查询仍筛选列表，卡片数为零。准备超时，未送 Esc 或正文触摸。保留首次失败，只用应用搜索框清除已知夹具词。 |

| 试次 | 查询 | 移除至按下 | 回焦至按下 | 按下派发延迟 | 隐藏请求至按下回调 | 按下回调至隐藏完成 |
| --- | --- | ---: | ---: | ---: | ---: | ---: |
| 15 | 中文 | 14.9 ms | 11.0 ms | 16.8 ms | 29 ms | 495 ms |
| 16 | 拉丁文 | 10.9 ms | 7.7 ms | 16.6 ms | 23 ms | 474 ms |
| D1 | 中文 | 12.5 ms | 8.8 ms | 6.8 ms | 16 ms | 504 ms |

按下取事件时间戳，移除取首次观察到移除的回调。按下事件及送达时刻都落在同包、同 PID、同标识的 ImeTracker 隐藏请求内。视口快照和系统记录不能定位键盘动画的确切一帧。15、16 各发送一次无修饰的按下、抬起，旧观察器没有直接记录修饰和重复标志，单独用新命令读取旧轨迹仍显示查询未知。D1 的两条监听均直接确认无修饰、无重复且未组词。

### 回焦与移除

9 次先回焦，回焦时搜索仍在且按钮展开，26.7–60.7 ms 后观察到表单移除。另 6 次先观察到移除，再过 2.9–3.9 ms 回焦，回焦时搜索已收起。前者 9 次均换段，后者仍有 R2、R3 换段。仅靠回调顺序无法保证命中。

R1、R3 从空框编辑，R2、R4 沿用已恢复查询。每组内都出现过两种顺序。沿用查询的两次均有 change，从空框编辑的两次均无。R1–R4 和 D1–D3 共 7 次在同一篇重开、编辑前精确读回夹具，均匹配。不能从 DOM 清空推断宿主草稿已丢。D1 与 D3 也说明没有 change 仍可出现两种顺序。

[AppNav](../../crates/rssr-app/src/components/app_nav.rs) 在 [shell](../../crates/rssr-app/src/ui/shell.rs) 改变导航状态后经 document::eval 请求按钮回焦。锁定的 Dioxus 0.7.9 中，desktop 的 src/query.rs 调用 evaluate_script，src/edits.rs 另发编辑批次。interpreter-js 的 src/ts/native.ts 在普通可见窗口经 rafEdits 和 requestAnimationFrame 提交编辑。已在实际 APK 的 libmain.so 内核对这条帧回调和 preventScroll 回焦代码。两条路径没有等待彼此完成的约束。它可以解释不同顺序，尚未定位每次调度快慢的具体原因。

### 真机启动与退出

Windows `early.cjs` 在同一不可调试包做三次，原始回执由 Mac 逐项调用 active_task 和 removed 重判。每次进入或恢复只发一次启动意图，核实首页与原 PID 后才按返回。三次冷启动均为 2 → 33 个本包节点，第一次缺 main，第二次标题与主区均有可见面积。从 Home 恢复后未见旧退出提示。三次均移除任务、退出原因为 EXIT_SELF 且状态 0，即时和延迟复查一致，无 SIGSEGV、FORTIFY 或 ANR。

| 操作 | PID / 任务 | 首份画面采集区间 | 首份 XML 采集区间 | 两份退出记录间隔 |
| --- | --- | --- | --- | ---: |
| 快速双返回 | 26149 / 7008 | 872–1203 ms | 1864–9664 ms | 3015 ms |
| 首按后确认退出 | 27250 / 7009 | 4846–5230 ms | 860–4332 ms | 3048 ms |
| Home 恢复后确认 | 27756 / 7010 | 814–1140 ms | 1800–3403 ms | 2967 ms |

采集区间从发出启动命令前计时。第一组提前截图与最终首页摘要相同。第三组提前截图已有首页，底角仍有过渡边缘。第二组先读树，不能推断之前的画面。热恢复沿用 PID 和任务，首份树为 33 个节点。图片和 XML 原件留在 Windows 的 `E:\rc78\early-01\exits`。Mac 核对原始文字、摘要、前后台归属和 Windows 视觉记录，未复看手机原图。既有安装的进程冷启未覆盖全新安装首启。

### 本地回归与历史重放

- Node 22.24.0 / Playwright 1.64.1。基线 39/39，本批 `node --test scripts/browser/{android_task_state,android_launcher,reader_tap_timing}.test.cjs` 43/43。Node 24.24.0 按 CI 组合运行流量、服务、工作区响应及启动测试 20/20，另跑触摸和任务采集 40/40。两组有重复，不累加。
- `python3 scripts/test_ui_feedback_matrix.py` 从 44/44 到 49/49，`python3 scripts/test_ui_matrix_summary.py` 4/4，`python3 scripts/check_ui_feedback_matrix.py` 核对 66 项和 74 个入口。旧逻辑的失败日志保留，包括 11 个退出或层级互相矛盾的反例。3 个改动的 Python 文件 Ruff 通过。
- Mac Chrome 159.0.8154.110，正式同源服务 `dev-ce7818ea0c34` 和隔离库。`node scripts/browser/rssr_reader_host_acceptance.cjs` 16/16。另跑 6 次真实阅读器 Esc，均在按钮回焦后观察到移除，未出现 input/search 清空。独立页 15 组对照复现 search 非空框默认清空，text 和取消默认动作组没有。取消默认动作只在独立页。未改变应用行为。
- API 35 隔离模拟器、WebView 133.0.6943.137。运行 `android_release_exit_workflow.cjs` 两轮各 3/3，`rssr_back_navigation_acceptance.cjs` 阅读器两轮各 9/9，首页 5/5 一轮复用。B08–B11 重判分别 5、3、3、2 项通过。6 个退出 PID 延迟复查 crash 均空。4 次冷启动在 2 节点首树后 170–189 ms 采完的截图都与后续首页逐字节相同。已核对无遗留包或端口并停止该模拟器。
- 模拟器专项 probe 前两次中文均命中，第三次拉丁文 Esc 的 isComposing 为 true，输入长度从 2 到 0，搜索框仍在，等待关闭超时。原失败保留，未发正文触摸。另起隔离对照 contrast，中文、空查询及不再编辑共 6 次均有效命中并读回。上述 8 次命中都先回焦，均未作为真机严格验收。
- 旧档在固定检出运行 `exit-audit.py`，exits.json 和 trials.json 与原档逐字节一致。历史候选退出 48/48 沿用。`node audit-history.cjs` 用原日志摘录重放两次旧版 `3cf8c379` 崩溃。PID 20213 的 RenderThread 首帧为 HWUI destroyFunctor，地址 0x40，无 FORTIFY。PID 3187 的 Thread-6 首帧为 libwebviewchromium.so，地址 0x0，先有两条 FORTIFY。写栈进程分别为 20482、3407。未假定同根。
- 历史 PID 12805 的 9 份树仍是首份 2 节点，后 8 份 4 节点且主区高度 0。Failed to open rendernode 和 EGL_BAD_CONFIG 在本轮正常启动的 PID 2137、2473 同样出现，均不能单独解释未就绪。

### 人工及未覆盖项

H01 VoiceOver、H02 NVDA、H03 TalkBack、H04 Orca、H05 实体边缘、H06 实体键盘与中文输入法均暂缓，0/6。未重跑 Pages、macOS、Linux 或 Windows 桌面原生整套。历史六端 60/60 不增加新计数。

## 结果、风险与后续事项

非空严格窗口已覆盖。有效点按后未收栏、两种 SIGSEGV 和持续未就绪本轮均未复现。没有依据修改交互、超时、启动或退出代码。下次 B08 优先保留回焦早于移除且点击仍在原段的第一份现场，逐项核对焦点保护、选区、覆盖、触摸和 280 ms 待处理期间的工具栏变化。出现完整有效输入不收栏时，先按原时间戳做最小失败用例。首次安装只在空的授权测试环境进行，若又出现持续零高度，先保留相邻帧、渲染进程和末次层级，不按返回或重启覆盖现场。

远端 main 为 `9cb28cc3`，#85 仍为开放草稿且未合并，HEAD `e605263e`，合并候选 `7c2dc349`。原主检出两处修改及 #85 独立工作树均保留。未推送、修改 PR 或触发工作流。

## 给下一位 Agent 的备注

本机 Downloads 中 `RSS-Reader-ce7818ea-android-nonempty-20261220.zip` 的 SHA-256 为 `9a2950536f461bf3607efeada3a4a22c4184fca2554c1daa1380d3c764c26f9a`。4 个回传包共 48 个条目，Mac 从原始字节重算。最终 ZIP 解压后 177 项摘要、独立判定和崩溃重放均相符。请从本次复判脚本检出运行以下命令，EVIDENCE 指向解压目录。现场脚本仅供审计。

```sh
(cd "$EVIDENCE" && shasum -a 256 -c SHA256SUMS)
python3 -B "$EVIDENCE/verify.py" | cmp - "$EVIDENCE/verdict.json"
node "$EVIDENCE/audit-history.cjs" | cmp - "$EVIDENCE/history/faults.json"
python3 -B scripts/android_search_timing.py "$EVIDENCE/received/direct/reader/trial-D1.json"
python3 -B scripts/android_search_timing.py "$EVIDENCE/received/direct/reader/trial-D2.json"
```
