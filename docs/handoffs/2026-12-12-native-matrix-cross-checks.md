# PR #85 原生验收的输入、反馈与重查

- 2026-12-12，Codex，分支 `codex/ui-experience-acceptance`，状态为 `draft`。
- 工作基线为 `54108c645586b7baaa800f720591925d2042e46b`，目标为 `main@9cb28cc3e192769e950a8b9516ff87fe902bd7ec`，最近本地标签为 v0.2.4。验收代码与本记录同提交，使用 `git log -1 --diff-filter=A -- docs/handoffs/2026-12-12-native-matrix-cross-checks.md` 定位。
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

## 结果、风险与后续事项

[PR #85](https://github.com/Develata/RSS-Reader/pull/85) 按提交分别记录新一轮远端检查及 macOS 实跑结果。H01–H06 本轮 0 通过、0 失败、6 未执行。模拟器与 AX 结构无法代替人的实听、手指落点和实体键盘候选窗。Android 首败仍未定因。

## 给下一位 Agent 的备注

先查 PR 的当前 SHA、合并候选及各平台报告。优先用一台实体手机分两轮做 H03、H05，再做其余四项。按[实机操作表](../testing/release-ui-coverage-matrix.md#原生-ci-与实机留证)填写实际反馈及时间点。macOS 用可监听回环地址、有窗口操作权限的图形会话，使用全新目录保存 AX 和 SQLite 证据。结构化命令继续等待公开契约确认。
