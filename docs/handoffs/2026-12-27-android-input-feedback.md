# Android 阅读器点按与两条原生崩溃的取证

- 日期：2026-12-27，实测于 12 月 26 日，次日完成复核
- 作者 / Agent：Codex
- 分支：`codex/android-strict-window`，沿用独立检出
- 当前 HEAD：`78b485d1a2c9a74adbd5914d7e7ca5b2f5d1400b`（本交接前）
- 相关 commit：应用 `12f859a8d6b1312abdc55c346445edfdc571ae5d`。专项脚本 `60762bc7`、`05d2f0b2`、`82fd1ff4`、`78b485d1` 仅本地提交
- 相关 tag / release：v0.4.0 后续诊断，未发布
- 状态：`draft`，模拟器和离线回归已完成，真机严格窗口阻塞

## 工作摘要

同一应用候选的[六端自动化](https://github.com/Develata/RSS-Reader/actions/runs/51964644069)已补齐。六端交接另见 `706978ae:docs/handoffs/2026-12-26-directory-six-hosts.md`。这里单列矩阵之外的实验。[证据索引](../testing/evidence/2026-12-27-android-input-feedback.json)固定了源码、APK、旧包、每组结果和离线重放包。

本轮未收到接手机的 Windows 主机应答或新回执，新增真机点按和退出均为 0。模拟器未确认有效短按漏收栏，未复现两条历史 SIGSEGV。对照得到了一个会过早结束观察的采集反例，并补回了 RenderThread 旧案所在进程的主日志。

## 影响范围

仅改 Android 专项判读、原生退出诊断、相关测试和文档。未改阅读器、手势、输入法、原生退出策略或六端候选。测试分支以 `e02e87d5` 为基点，采集与分析代码和应用版本分别固定。没有把本地新增脚本的检查计入候选 CI。

## 关键变更

- `60762bc7` 把一次有效输入与工具栏结果分开。先判同一轨迹是否满足 `strictFocusFirstInput`，再看 `strictFocusFirst`。合格输入后工具栏没收起，可以独立保留这次输入。原矩阵仍要求工具栏按预期变化。
- `05d2f0b2` 未观察到状态变更时，从 click 监听回调起算观测时长。少于 280 ms 就结束的记录标出 `toolbar.endedBeforeTapDelay`。不能据此断言收栏成功或失败。生产监听器的回归覆盖 click 延后送达 301 ms、收到后 279 ms 可见、280 ms 收起。
- `82fd1ff4` 在按 PID 读取的记录和含 debuggerd 的缓冲区分别检查唯一致命信号。把历史 SIGABRT 的 PID 改成与旧 SIGSEGV 相同的离线反例，旧采集器会错配 Thread-6。现在保留原始异常，拒绝归属。
- `78b485d1` 的 `graphics` 只含故障线程，`otherThreadGraphics` 只在任务和销毁回调已确认、同进程其他线程有界内标记时出现。两者共享同一次日志读取和三类标记筛选。排除日志转发副本、同毫秒边界和错任务。详见[已装包退出复验](../testing/android-installed-relaunch.md)。

## 验证与验收

### 自动化验证

- `node --test scripts/browser/*.test.cjs scripts/browser/*.test.mjs` 104/104，加 `--test-concurrency=1 --test-timeout=30000` 复验 104/104。Node 24.24.0、Playwright 1.64.1、Chrome 159。退出回归新用例在旧采集器失败，更新后 `android_task_state.test.cjs` 26/26。
- `python3 scripts/check_ui_feedback_matrix.py` 检查 66 项定义、74 个入口。`python3 scripts/test_ui_feedback_matrix.py` 60/60，`python3 scripts/test_ui_matrix_summary.py` 7/7，`python3 scripts/native_ui/test_android_field.py` 10/10。定义和用例数均不计入实机。
- 隔离 arm64 AVD，使用同一份测试库和版本号 98770 的 Tap、Cold QA。核对 APK 的哈希、签名、包名、安装结果及进程。非调试 APK 和两份 QA 共用同一份 libmain。WebView 145 来源为官方 Android 17 默认系统镜像，移到 Android 15 的一次性 AVD 时核对证书与 APK 摘要。没有在日用设备上更换系统组件。

#### B08 非空搜索

文章 100、首段首行，已提交的中英文查询。记录 Esc、回焦、移层、按下、松开、click、覆盖层、选区、阅读位置和双栏变化。依次对比常规回调、发 Esc 前按帧偏移 0/4/8 ms、30 Hz 虚拟屏、Android 系统输入。发点按后不补点。`python3 scripts/android_search_timing.py "$TRIAL"` 以同一轨迹及其同 PID 输入法日志重判。

| 系统与 WebView | 完整点按 | 观察到收栏 | 移层时收缩 | 按下回调时收缩 |
| --- | ---: | ---: | ---: | ---: |
| Android 15，124.0.6367.219 | 8 | 8 | 0 | 0 |
| Android 15，133.0.6943.137 | 9 | 8 | 0 | 0 |
| Android 15，145.0.7632.218 | 32 | 32 | 31 | 0 |
| Android 17，145.0.7632.218 | 4 | 4 | 1 | 0 |

55 份 JSON 中 2 次移层时视口已恢复，按条件未发送。其余 53 次先回焦后移层，按下、松开、click 均命中同段，52 次观察到收栏，其中 44 次另核对了上下栏透明度、可点击性和实际命中。另有 1 次早期采样器误在阅读区内部查找顶部栏，得到空节点，只有部分日志。共发送 54 次，未将残缺记录计入完整样本。候选判分器与专项判分器对 53 份完整记录结论相同。

- 133 组 `default-133-b/avd-C1.json` 中原生按下至 click 仅 0.1 ms，松开至 click 回调却相隔 300.9 ms。临时采集器在 click 回调后 255.6 ms 停止。原记录未通过。另起隔离实例保持文章、坐标、输入和包不变，对照 4 次，在 click 后 245.1–245.9 ms 两栏仍可命中，283.3–321.8 ms 观察到收起，最终均透明且不可命中。正式流程原有 `expectBars` 继续使用。
- [Chromium 的 WebView 说明](https://chromium.googlesource.com/chromium/src/+/main/android_webview/docs/insets.md)记录 M139 起输入法可独立调整视觉视口。124 和 133 本轮未测到两个视口高度分离。145 在 Esc 前的视觉高度约 518 或 567 CSS px，布局高度 753 px。32 次移层时仍收缩，其中 20 次按下时间戳早于首次观察到恢复，按下回调却都已恢复。不能用 resize 回调先后反推按下时高度。Android 15 的 49 次可配对隐藏中，Android 17 的 4 次缺匹配日志。
- Android 系统输入的 8 次包含在上表。由页面和 WebView 窗口几何核对目标后，用 `cmd input tap 521 1068` 在固定模拟器上发送。移层至按下 9.2–49.8 ms，均正常。坐标只适用于该实例。严格输入和严格通过均为 0。

#### 退出专项

- `python3 scripts/native_ui/android_installed_relaunch.py` 直接退出和加 `--resume-before-exit` 的同任务恢复各 22 次，均包含重开。44 次 Cold QA 任务移除，进程以 `EXIT_SELF`、状态 0 退出，1500–1503 ms 后复查相符。前 24 次使用矩阵动画设置，覆盖宿主图形与 SwiftShader、124 和 133。后 20 次保留系统动画，追加 Android 15/17 与 145 对照。
- `node scripts/browser/android_release_exit_workflow.cjs "$SERIAL" "$INPUTS" "$OUT"` 在这 5 组默认动画环境中，每组验证一次后台恢复后确认退出、一次重开后连续返回。10 次非调试包退出均为状态 0。与上述默认动画的 20 次 Cold 共用 5 个隔离实例，包名不同。按目标 PID 核对实际 WebView 版本。
- 共 54 次正常退出，53 次能由独立日志配对到销毁回调，回调至进程死亡 4–25 ms。保留 `stock-145-a` 的 PID 3750、任务 11，正常结束且延迟复查一致，缺 `wm_on_destroy_called`，销毁时差未知。补跑 `stock-145-b` 六次均匹配，未替代原始记录。未用系统发出销毁请求的时间代替应用回调。

#### 旧证据复核

- 小米 2201123C，Android 15，WebView 157.0.8103.50。旧 D/F/E、Q、V 三组分别来自 `ce7818ea`、`3231b623`、`e9f5c31b`。33 份记录中 5+8+8 次点按通过，严格先回焦输入为 0。D1 移层早于回焦 3.7 ms，F8 的 click 偏离原段。Q/V 均在回焦后移层且原段命中，按下回调时已恢复。不能拼接不同次的条件。
- 另核对 `6cf33d4d` 的模拟器 `visit-07/08` 两份原始摘要。相同进程、位置与目标 DIV，均未命中预定段落。按下至 click 事件时间差依次为 0 和 788.4 ms，回调间隔仅 8.1 和 4.9 ms。后者超过 450 ms 轻点上限且未收栏，不能解释合格短按漏收栏。
- 对 `3cf8c379` 的原始工作树，按旧打包脚本、当时打包开始时间重建 310 个条目的归档，长度与 SHA-256 均匹配旧索引。在 `exit/automation-late.log` 找到先前精简取证包遗漏的日志，另核对 `confirmed.json`、崩溃与事件日志逐字节一致。因此补充[上一轮记录](2026-12-26-android-strict-window.md)中 RenderThread 的图形证据。完整判读如下。

| 原进程、任务、信号 | 故障线程与首帧 | 销毁回调后的时间关系 |
| --- | --- | --- |
| 20213，46，SIGSEGV | RenderThread 20227，`libhwui.so`，`destroyFunctor(int)+76`，地址 0x40 | 其他线程 20231 在 +2 ms 上下文占用、EGL_BAD_ACCESS，+14 ms Skia 上下文丢失。故障线程未匹配三类标记，+149 ms 收到信号 |
| 3187，12，SIGSEGV | Thread-6 3204，`libwebviewchromium.so`，地址 0x0 | 同一线程 +3 ms 上下文占用，+4 ms EGL_BAD_ACCESS 和 Skia 上下文丢失，+915 ms 收到信号。FORTIFY 属于 3251/3252 |
| 4450，18，SIGABRT | hwuiTask0 4512，出现 FORTIFY | 4468 也有 EGL 和 Skia 错误。采集器未把该信号归入任一 SIGSEGV |

- 历史双 WebView 包按 `ce7818ea` 时的原判分器复核，避免用新版要求的启动字段改判旧数据。修复前 48 次有 45 次出现 FORTIFY，含上表 3187 与 4450。20213 来自另一组。修复后 48 次均正常，另有 PID 12805 在按返回前首页未就绪，仍排除在退出次数之外。以上均未加入本轮 54 次。

### 手工验收

H01 VoiceOver、H02 NVDA、H03 TalkBack、H04 Orca、H05 实体手机边缘手势、H06 实体键盘与中文输入法均按约定未执行。自动提交的中英文查询未覆盖输入法组合过程。

## 结果

本轮只补充诊断和回归。两条 SIGSEGV 的线程、模块、时序已区分，图形错误本身不足以判定根因。B08 尚无按下回调仍收缩且先回焦的真机样本。没有据此修改产品交互或退出顺序。

## 风险与后续事项

Windows 原生矩阵由独立 CI 补齐，该 runner 无法操作接在用户电脑上的手机。指定 Windows 会话的主机未连接。最新发送请求等待 15 分钟仍未取得送达确认，回传位置未见结果。未确认手机当前安装版本。恢复连接后先查是否已有回执。若已启动 `1608c2e4` 或 `60762bc7` 任务，只收回已有结果，不重复操作。

未启动过以上任务时，使用私有增量包 `RSS-Reader-Android-78b485d1.zip`。其摘要见索引的 `phoneCurrent`。在只含 v0.4.0 基点的本地裸仓库中运行 `git bundle verify`、导入和 `git fsck`，还原 `78b485d1`。确认改动限于测试与文档，不含 APK。仅在授权手机、已装的 98769 或 98768 两包、签名及测试库完整匹配后开始，不覆盖或清空应用。

离线检查 `check-pairs.py` 在 25 个组合中只接受两套同版本包，`check-arm.cjs` 16 组通过。`check-gate.cjs` 拒绝 13 个不合格前置状态、15 个异常数据包和 16 个重复请求。另以 V 组 8 份旧真机数据和 38 份本轮模拟器数据复核发送条件，识别 6 份移层时视口已恢复的模拟器记录。此检查不产生触摸。它不改变已采样的结果。

按[真机取证条件](../testing/android-field-packages.md#重判非空搜索)，同一条轨迹必须满足非空输入、先回焦、再移层、按下时仍收缩且输入法正在隐藏、按下至 click 原段命中。中英文各最多四次，首个合格漏点立即停止并封存，单独记录拒发和实际反馈。Cold 分开执行直接退出与后台恢复。收到旧版探针记录后用本轮分析器复核可用字段，缺失原始日志时不能追补其他线程的归属。

## 给下一位 Agent 的备注

本机隔离检出 `rssr-six-12f859a8/RSS-Reader/target/six/` 保存原始目录、`ci/` 辅助脚本与 `RSS-Reader-12f859a8-android-probes.zip`。包的 SHA-256 为 `8cee1a95878dce150c63c7aa6313225b65bd7339e198434ed993f2ce10e801b3`。解压到新目录，在根目录运行 `python3 -B -X utf8 replay.py`，要求 Python 3.11+、Node 24。已核验 538 个文件，四份汇总逐字节复现。手机部分仅有历史摘要。六端包和专项包均在含中文、空格、括号的路径下重放成功，分别在临时副本改动一个字节均被拒绝。
