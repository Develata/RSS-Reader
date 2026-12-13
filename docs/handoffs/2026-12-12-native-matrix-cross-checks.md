# PR #85 原生验收的输入、反馈与重查

- 2026-12-12，Codex，分支 `codex/ui-experience-acceptance`，状态为 `draft`。
- 工作基线为 `54108c645586b7baaa800f720591925d2042e46b`，目标为 `main@9cb28cc3e192769e950a8b9516ff87fe902bd7ec`，最近本地标签为 v0.2.4。首轮提交为 `6deb464154ba`。本次补验和本记录更新同提交，可用 `git log -1 -- docs/handoffs/2026-12-12-native-matrix-cross-checks.md` 定位。
- 主检出的交接文件及索引目录保留。原 PR 工作树只读，仍在 `f346f4f8d842`，沿用同分支的独立检出。无合并、发布、界面或公开命令变更。

## 工作摘要

[上轮交接](./2026-12-12-android-ui-evidence.md)的候选在合并提交 `fc358f41e545` 上通过 [CI](https://github.com/Develata/RSS-Reader/actions/runs/48903593938) 和 [Pages](https://github.com/Develata/RSS-Reader/actions/runs/48903593922)。58 条托管流程通过，macOS 两条未取得该版证据。原生 Rust 分包测试漏掉一项轮询取消对照。

本轮复制历史原始报告后，分别替换 Windows 阅读套件的 EXE 摘要并删去桌面宽度、清空 Android 选区和按钮记录并把字形改为缩小、移走 macOS 全部窗口快照。旧判定器仍把对应 W01–W04、B04–B06、P03–P04 记为通过。原材料未修改。

## 影响范围与关键变更

- [矩阵判定器](../../scripts/check_ui_feedback_matrix.py)先比对同一宿主各报告的二进制摘要。Windows 从 WebView 逐次读取实际宽度。Android 隔离包与正式包不得共用同一摘要。单个读数不符时在来源的 `evidenceErrors` 记录具体断言，保留其他独立项目的判定。
- [Android 输入](../../scripts/browser/android_input_workflows.cjs)和[离线核对](../../scripts/android_ui_evidence.py)检查输入法返回、复制菜单与粘贴、系统 200% 字号、四个按钮的命中与文案。收藏须同时核对外观、按下状态和返回列表后同一文章的操作名称与值。B08 在设备日志打印一次轻触的事件时间、焦点和工具栏变化，未补点或延长等待。
- [macOS 驱动](../../scripts/test_macos_ui_workflows.py)和[离线核对](../../scripts/macos_ui_evidence.py)把 12 份窗口快照绑定到原报告。P03 要求目录关闭后的完整树。P04 分别摘要化 CSS 与其余设置，核对预览、保存和重新进入四次独立读库结果。进程提前结束时直接记录退出码和日志位置。
- [rssr-infra](../../crates/rssr-infra/src/lib.rs)只在原生单测下额外编译已有 HTTP 模块。单独测试该 crate 时包含“已取消不再轮询，未取消继续轮询”的正反例。生产和 wasm 的特性选择保持不变。浏览器 E01 独立执行，流程总量不变。

## 验证与验收

在 macOS 27.2.1 ARM64 本机执行以下检查。

| 命令或实验 | 结果 |
| --- | --- |
| `python3 scripts/check_ui_feedback_matrix.py`，`python3 scripts/test_ui_feedback_matrix.py` | 66 条定义、80 个源码字面入口，25 项测试通过，涵盖前述反例和同套件内异常归属。 |
| Node 22.24.0 语法检查与正文事件实验 | 三个改动脚本通过。使用现有正文逻辑和受控事件，正常、取消、无 click、迟到回焦、收起后再显示五条日志可区分。没有据此判定历史 Android 超时的根因。 |
| 用新脚本检查 `842f9772d688` 和 `f346f4f8d842` 的旧材料 | Web 40、Windows 4、Linux 2、Pages 1 与原汇总一致。macOS 12 份旧 AX 快照各自可识别，但旧报告缺摘要与 SQLite 读数。Android 缺新增的输入、轻触和首页证据。旧版结果只按原判定器解释。 |
| `cargo fmt --all --check`、工作区及八个 crate 的 Clippy、`python3 scripts/check_rule_boundary.py entries entries_state feeds settings reader --target-dir target` | 通过。Android ARM64 交叉检查和四组 wasm Clippy 通过。 |
| `actionlint` 1.7.12、Node 24.24.0 的三组 `node --test`、wasm runner、打包与构建标识、独立 release-ui、Pages 快照 | 均通过。Linux Debian 打包和各平台原生任务由托管环境执行。 |
| `cargo test --workspace --locked --no-fail-fast -- --test-threads=1` | 1306 通过，6 忽略，92 失败。92 个 panic 均含本机权限拒绝。独立监听回环地址也得到 EPERM。 |
| `cargo test --locked -p rssr-infra --lib -- --list` 及 `cargo test --locked -p rssr-infra --lib http_backend::tests::` | 默认分包发现并执行了 `a_wait_given_up_between_polls_polls_no_more`，本机在监听前失败。复查远端时按完整测试名核对。 |
| `adb devices -l`、USB 设备列表 | ADB 无法建立监听，USB 未见手机。macOS 原生宿主也需要本地回环监听。 |

## 补验与失败定位

首轮源码 `6deb464154ba` 的合并候选 `1bac4abcbcc4` 在 [Pages](https://github.com/Develata/RSS-Reader/actions/runs/48958730476) 构建通过。[CI](https://github.com/Develata/RSS-Reader/actions/runs/48958730490) 中 16 个任务通过，Android UI 失败并使汇总失败。核对 5 份流程表得到 57 项通过、B07 失败。P03、P04 启动时在 Dioxus 本地监听处遇到 EPERM，进程以 101 退出，未取到窗口。上述 92 项 Rust 测试逐个按完整名称在该候选的原生任务中确认通过，含轮询取消对照。

- [Android 首轮日志](https://github.com/Develata/RSS-Reader/actions/runs/48958730490/job/150584280607) 中，B07 的前 7 个检查通过。第 8 个 `delayed-edit` 已收到可信点击，等待 DocumentsUI 超时，仍是 MainActivity 前台，后两项未执行。保留失败记录，根因未定。[文件导入驱动](../../scripts/browser/rssr_theme_import_android.mjs)按操作标记点击和前台观测时刻，失败时补记窗口和页面反馈，不重试输入。另查边界文件全文、预览变量和放行前的编辑结果。
- 同一日志的 B08 从搜索框回到按钮后，目标段在 568 ms 收到按下，602.8 ms 收到点击，905 ms 记录收栏。该轮通过，不能由此解释旧截图。
- 故障注入覆盖 263 处引用。51 项流程取自可复用的历史原始报告，245 处引用逐个删除、置失败、置跳过，共 735 次核对。另 9 项用隔离样例覆盖其余 18 处，共 54 次核对。初次删去 Release 首按记录时，B10、B11 一并被误判无效。改为两包分别在首次按键前记录初始任务，分项校验首按、两次恢复、确认和快速双返。修正后 789 次判定均符合预期。这些是对判定器的核对，不计入实机或流程通过数。
- 本机中间版 `python3 scripts/test_ui_feedback_matrix.py` 28 项通过。新增矩阵依赖测试对 250 个不同的来源与断言组合逐一注入四种结果，覆盖共享断言。B09–B11 对原始样例另有 24 个删除、失败、跳过反例。随后 Mac 连接中断，在首轮精确提交上恢复分项检查并加入 B07 的第 29 项测试。V8 解析三份改动脚本并模拟导入成功、输入失败、未收到可信点击、等待前台失败及取证失败五条路径。最终版 Python 与原生任务以 PR 中对应 SHA 的运行记录为准。

## 重开阶段的进程观测

源码 `0837b4f866bf` 的合并候选 `fab258004368` 在[判定器测试](https://github.com/Develata/RSS-Reader/actions/runs/48960528920/job/150588511214)通过 29 项。[Android 日志](https://github.com/Develata/RSS-Reader/actions/runs/48960528920/job/150589850809)显示 B07 的 10 个检查通过，`delayed-edit` 在 68 ms 和 123 ms 分别观测到可信点击和系统选择器。B08 正常收栏。正式包首按看到提示，任务 14 退出后重开为 15，快速返回后再次清空。两个历史偶发问题仍未定因。

隔离包确认退出后，启动器命令返回，唯一一次 `pidof -s` 查询以 1 退出，两路输出均为空。该套件中断，B09 的单项检查虽通过，整套失败使 B09 未通过，B10 和 B11 缺少后续证据。记录不足以判定应用是否崩溃。

- [启动器](../../scripts/browser/android_launcher.cjs)与原有首次启动的进程等待使用相同的 30 秒上限和 250 ms 查询间隔。仅无输出且返回 1 的未命中允许再查。系统窗口接手焦点后只启动一次，首页就绪后复读进程号。启动和连接过程纳入 B10 的断言，失败有明确归属。保留新任务、文章、收藏和双返后两个系统列表的全部要求。
- [启动器测试](../../scripts/browser/android_launcher.test.cjs)覆盖立即出现、延迟出现、一直缺失、启动被拒、设备离线、异常退出和非法进程号。Mac 仍离线，在 V8 用受控时钟验证 30 秒无进程共查询 120 次、发起启动 1 次。另模拟连接成功、进程被换、连接失败、首页未就绪及关闭出错五种情况，各自仅分配并释放一次端口。同一提交的 `node --test scripts/browser/android_launcher.test.cjs` 和模拟器实跑结果见 PR。

## 结果、风险与后续事项

[PR #85](https://github.com/Develata/RSS-Reader/pull/85) 按提交分别记录新一轮远端检查及 macOS 实跑结果。H01–H06 本轮 0 通过、0 失败、6 未执行。模拟器与 AX 结构无法代替人的实听、手指落点和实体键盘候选窗。Android 首败仍未定因。

## 给下一位 Agent 的备注

先查 PR 的当前 SHA、合并候选及各平台报告。优先用一台实体手机分两轮做 H03、H05，再做其余四项。按[实机操作表](../testing/release-ui-coverage-matrix.md#原生-ci-与实机留证)填写实际反馈及时间点。macOS 用可监听回环地址、有窗口操作权限的图形会话，使用全新目录保存 AX 和 SQLite 证据。结构化命令继续等待公开契约确认。
