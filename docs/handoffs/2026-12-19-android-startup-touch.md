# Android 真机安装受阻、首次启动与搜索后点按复验

- 日期 2026-12-19
- 作者 Codex
- 分支 `codex/android-exit-lifecycle`，交接前 HEAD `938d7cf99734532f168e9af6a6f0f3e6a1433bc9`
- 固定产品候选 `ce7818ea0c34403024b3cdca08409ba93616f9eb`
- 相关提交 `908e07e0`、`5749f23f`、`938d7cf9`，无 tag 或发布
- 状态 `draft`，真机安装待确认，模拟器对照和自动化回归已完成
- [带 SHA、PID、任务号和原始文件索引的摘要](../testing/evidence/2026-12-19-android-startup-touch.json) · [前次双 WebView 与六端结果](./2026-12-18-webview-exit-six-hosts.md)

> 同日晚间续验见[小米真机退出、启动与 B08 复判](./2026-12-19-android-phone.md)。本记录保留首次安装受阻时的原始状态。

## 工作摘要

Windows 已识别用户接入的 Android 手机，完成设备、原包、签名和两份隔离包的交叉核验。第一次安装受系统限制，复查两包均未安装，真机退出与正文点按各 0 次。没有把这次拒绝当成应用启动失败。以下新增行为样本全部来自独立模拟器。

## 影响范围

Android 启动、退出和阅读器测试，以及[验收矩阵](../testing/release-ui-coverage-matrix.md)。从固定候选至本批测试提交，应用源码、资源、Rust 依赖和构建脚本无变化。保留 Android 原有窗口销毁后在 LoopDestroyed 时调用 `_exit(0)` 的处理和阅读器原有轻点规则。未更改可见设计、UI、设备安全设置或远端状态。

## 关键变更

- `908e07e0` 加强[正文轻点重判](../../scripts/android_ui_evidence.py)。按下、抬起和点击均要求明确无遮盖、无修饰键。从按下至两栏变化前，搜索按钮重新得到焦点会取消操作。旧判定器可放过 14 组矛盾回执，已加入反例。
- `5749f23f` 在[不可调试包首页采集](../../scripts/browser/android_release_home.cjs)复用单次启动意图、检查原进程和前台，区分根节点为空、WebView 外壳、外包同名文本、残留提示与真实首页。层级只读复查，保留首末 XML 和采样耗时，缺根节点时不读旧文件。失败时在卸载前尽量记录任务、同 PID 主日志、crash 与退出信息及渲染进程快照。截图前后都要求原进程仍有前台焦点。回归覆盖两种 SIGSEGV 与正常退出码矛盾的记录。
- `938d7cf9` 在[搜索点按记录](../../scripts/browser/android_search_tap.cjs)新增 `search-removed`，它记录首次观察到表单消失的回调时刻。命中和覆盖层仍取触点同步快照。补充关闭图标收到按下和抬起、没有 click、正文随后收到 click 的受控回放。没有为等回焦添加产品延迟或补点。

## 验证与验收

### 真机预检与阻塞

Windows 端连接一台小米 2201123C，Android 15 / API 35，WebView `com.google.android.webview 157.0.8103.50`，1080 × 2400、440 dpi。用户 0，普通 shell，首次预检已唤醒、未锁屏。手机原有正式包和 `.backpolicytest` 均为 0.1.0，未覆盖、启动、清库或卸载。

经用户同意用私人 Drive 传送两个专用 applicationId 的独立签名包与摘要，未开放分享。Windows 读回 ZIP 为 37,472,742 字节，SHA-256 `bf6c74e3f8418bfc18bf25381d7b825050d899f07e54e3206d367e07797a70dd`。两包的 ARM64 `libmain.so` 与候选相同，SHA-256 `d0d92141fed557cfe3775990ec5d61f34d11e3ccedd260cf83958fef9b96904a`，各自 assets 也与对应原包相同。包名、标签和签名有差别，不能替代正式包名验收。

| 用途 | applicationId 后缀 | APK SHA-256 |
| --- | --- | --- |
| RSSR Exit 78，R8 不可调试 | `.fieldce78r8` | `56f7f4b7b6cf3d69359f97a669a7b8ff6144dd0e629fc03aa03d800058df5008` |
| RSSR Test 78，调试与隔离夹具 | `.fieldce78` | `411b8455654ccce0dfb9fa8a2b5faee4d659c675c73071baf8e169ea9799083f` |
| 模拟器正式包名 R8 | 无 | `2b095ca0ee4a3c89671802edec82eb225790e32db1be1f509cd988c9e3402252` |

Windows 的 `adb install -R --user 0 release.apk` 返回 `INSTALL_FAILED_USER_RESTRICTED: Install canceled by user`。没有证据区分系统策略、用户操作或弹窗超时。未重发安装，未尝试调试包。失败记录在 Windows 的 `E:\rc78\install-release-01.json`，脱敏预检在 `E:\rc78\preflight-v1.json` 和本批包中 `phone/preflight.json`。两包在尝试前后均不存在，包括保留数据的包。

### 退出与首次启动

本轮独立 Android 15 ARM64 模拟器使用 WebView 133.0.6943.137，系统构建 `AE3A.240806.019/12368160`。在本轮新建 AVD 中按上次同机换版方法从 124 切到 133，复核 WebView 文件及 libhwui.so 指纹。结束时两个隔离包均按指纹核对后卸载，正式包已由驱动卸载，读回无阅读器包或端口映射，模拟器已停止。

| 新采样 | 完成退出 | 证据 |
| --- | ---: | --- |
| 正式包名原 R8，恢复并查任务、快速双返、分次确认、普通恢复，顺序重复三轮 | 12/12 | `same-r8/`，每次独立核对 events、exit-info、原进程日志、任务号与层级 |
| 首次改造及补齐缺根节点后的 Release 驱动 | 2 + 2 | `post-driver/` 和 `post-driver-final/`，各通过首按提示 OCR、Home 恢复后确认、重开后快速双返三项 |
| 改包名 R8，与拟装真机包相同 | 3/3 | `control-exit/`，恢复、快速双返与分次确认各一次 |

19 个不同退出 PID 均为 `EXIT_SELF`、状态 0，未观察到 FORTIFY、SIGSEGV、ANR 或其他异常退出。结束时又读取了这些进程和阅读进程的 crash 缓冲，均为空。未在快速双返之间插入查询。

12 次原序对照中有 2 次先收到 UIAutomator 的缺根节点消息。12 次都经过 2 节点 WebView 外壳，最终都读到 34 节点的首页。最终版驱动 PID 9560 冷启动在 2732 ms 读到外壳、5213 ms 读到首页，Home 恢复仍为同一进程和任务。新 PID 9880 在 7653 ms 和 10244 ms 分别读到外壳与首页。读数包含系统采集耗时，不能当作首帧耗时。

**旧证据**。重读上轮候选 PID 12805 的 9 份 XML，第一份 2 个节点，后 8 份逐字节相同，均为 4 个节点，`main` 的上下界都在 y=158。与本次可恢复外壳有区别。缺当时截图，尚不能区分绘制、挂载与层级暴露问题。这个样本从未按返回，不能并入退出样本。另两次 SIGSEGV 均来自旧源码 `3cf8c379`。PID 20213 的 RenderThread 在销毁后 149 ms 访问 `0x40`，栈顶为 HWUI destroyFunctor，无 FORTIFY。PID 3187 的 Thread-6 在 915 ms 时访问 `0x0`，栈顶为 libwebviewchromium.so，先有 FORTIFY 和 EGL 上下文错误。重新审计原始记录，与旧摘要逐字节一致。没有证据证明两次同根或已经在实体设备消除。

### B08 同文同点对照

调试隔离包装入 100 篇夹具。固定 `reader:100` 第 9 个非空正文段落、PID 5940。关闭搜索前定位一次，关闭后不滚动、不重定位、不补点。主组 60 次含 42 次系统输入与 18 次原生 WebView 内 CDP 输入。系统点为 (541, 1140)，搜索为空或填入“阅读”，输入法采样由显示到收起。均有 PID 对应 ImeTracker、完整指针和一次正文 click。另有先导 3 次缺逐次 IME 日志，2 次已关后隐藏、1 次搜索持续在场，保留在 `control-touch/`，未并入表内。

| 按下时状态 | 收栏 | 未收栏 | 观察 |
| --- | ---: | ---: | --- |
| 搜索层已消失，按钮已回焦，三处触点均无遮盖 | 40 | 0 | 31 次 Escape 通过轻点判定，另 9 次关闭图标对照 |
| 搜索层仍在，按钮已回焦 | 10 | 0 | 关闭尚未完成，不能计作合格轻点 |
| 搜索层仍在，先触摸、后回焦 | 0 | 7 | 监听器在操作中或等待收栏时收到按钮 focusin |
| 图标未收到 click，搜索始终在场 | 0 | 3 | 图标有按下和抬起，仅正文合成 click |

对照 `observer/trace-02.json` 与 `guarded/trace-02.json`。同进程、非空查询、滚动位置 1316、Esc 和同坐标。前者紧邻输入，按下后 2.0 ms 回焦、6.0 ms 收到正文 click、192.0 ms 观察到搜索移除，工具栏保持可见。后者两次输入之间复查原 PID 和前台，因此存在额外间隔。回焦、搜索移除回调分别早于按下 301.9 和 153.2 ms，click 后 314.3 ms 隐藏。这里都是观察回调差。另在 `timing/` 的 6 次 40 ms 间隔中仍有 2 次输入与搜索层重叠。不能以固定等待替代状态核验。搜索已关且回焦后单击仍不收栏的现象本轮未复现。

### 自动化命令与证据

- `node --test scripts/browser/android_task_state.test.cjs scripts/browser/android_launcher.test.cjs scripts/browser/reader_tap_timing.test.cjs` 33/33。Node 22.24.0、Playwright 1.64.1，受控监听器测试显式指定本机 Chrome。首次默认浏览器路径缺运行文件，改用本机已安装的 Chrome 完成。新回归开发中的失败和最终结果分开保存。
- `python3 scripts/test_ui_feedback_matrix.py` 35/35，`python3 scripts/test_ui_matrix_summary.py` 4/4。`python3 scripts/check_ui_feedback_matrix.py` 核对 66 项定义与 74 个字面入口。
- 从固定产品检出执行 `node "$ROOT/scripts/browser/android_release_exit_workflow.cjs" "$SERIAL" "$E/inputs" "$P/post-driver-final"`。ROOT 为本批脚本检出，E 为其 `target/exit-study`，P 为 `target/physical-android-20261219`。该入口仅供空白模拟器。
- 固定候选原始六端回执经 `check/six.py` 重新判读，Web 40、Pages 1、macOS 2、Linux 2、模拟器 11、Windows 4，共 60/60。与上轮 `six-proof.json` 字节一致。用本批更严格的判定器对 Android 原矩阵和两组 WebView 133 补充回执另行重判，结果也不变。均属旧证据复算。本轮没有重跑六端，也没有把 60 次轻点加进六端成绩。
- 本机 `~/Downloads/RSS-Reader-ce7818ea-android-diagnostics-20261219.zip` 仅作本地留证，SHA-256 `17bc9a10afde278b7a9a4d15ab3adfc1572711eaebad9a588b96b5f3c07110a9`。已重新解压并核对 317 个文件的摘要，从脚本检出执行 `python3 "$P/verified-unzip/audit.py" | cmp - "$P/verified-unzip/verified.json"` 一致。ZIP 不含安装包、密钥或手机屏幕资料。原始六端输入另见上轮交接。

### 手工验收

按本轮安排，H03 TalkBack、H05 物理边缘手势、H01 VoiceOver、H06 实体键盘与中文输入法、H02 NVDA、H04 Orca 均未执行，人工 0/6。中文夹具填值不验证中文输入法组合过程。[单页手工步骤](../testing/release-ui-coverage-matrix.md#原生-ci-与实机留证)保持独立。

## 结果

测试采集与重判已落地。产品未改动。真机应用行为、两种信号的底层成因、持续空首页和搜索已关后仍不收栏四项保留待验。不构成发布批准。

## 风险与后续事项

1. 用户能查看安装提示时再协调 Windows 端核对设备、包名与哈希，逐个安装两个隔离包。若系统继续拒绝，记录提示并停止。不能改安全设置、覆盖旧包或清库。若系统输入权限受限，CDP 只作应用内补充，系统双返回仍记阻塞。
2. Windows 在 `C:\rssr-ce7818ea` 的固定候选上使用 `E:\rc78\field-exit.cjs` 进行 6 次不可调试包退出。先留首次启动层级、焦点、系统任务和原 PID。发生信号时保留任务销毁和死亡顺序、线程、故障地址、Build ID 及可取得的墓碑。
3. 调试包仅在确认是新安装后写入隔离夹具，通过 `E:\rc78\field-touch-guarded.cjs` 比较系统输入与 CDP，记录额外前台检查的间隔。若再现合格轻点失败，先冻结首份原始轨迹，再制作最小失败用例。

## 给下一位 Agent 的备注

操作检出为 `/Users/develata/.codex/worktrees/reader-escape-scroll/RSS-Reader`。主检出原有两处在途改动保留，固定检出与 #85 工作树未改动。核对时 main 为 `9cb28cc3`，#85 仍 Draft、未合并，远端 HEAD `e605263e`，合并候选 `7c2dc349`。本地 #85 分支另有在途提交，勿混作远端或验收候选。未推送、改 PR、发版或触发远端 CI。
