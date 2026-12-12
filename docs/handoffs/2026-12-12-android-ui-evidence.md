# PR #85 的 Android 触摸取证与实机验收

- 日期为 2026-12-12，执行者为 Codex。分支为 `codex/ui-experience-acceptance`，目标为 `main@9cb28cc3e192769e950a8b9516ff87fe902bd7ec`。
- 核查时 HEAD 为 `f346f4f8d8429da14b76bcd01bed4d0f1fd3113a`，GitHub 合并候选为 `842f9772d68859217605b03d23c1d530d7b0fc07`。本次验收代码与本记录同提交，可用 `git log -1 --diff-filter=A -- docs/handoffs/2026-12-12-android-ui-evidence.md` 定位。原 PR 工作树只读，使用同一 HEAD 的独立本地检出。主仓库已有交接文件与索引目录均保留。
- 状态为 `draft`。最近本地标签为 v0.2.4，本轮无合并或发布。新提交的运行结果以 [PR #85](https://github.com/Develata/RSS-Reader/pull/85) 对应 SHA 的检查为准。

## 工作摘要

原候选的 60 条自动化流程已从原始报告重新判定，6 条实机专项均没有完整的人工证据。Android 关闭搜索后轻触正文曾超时一次。原报告只有最终状态，无法判断触摸在哪一步失效。保留未定结论，增强同一操作的取证和退出后的读回检查。

## 影响范围

- Android 模拟器的 B08–B11、共享阅读场景、离线判定器及其反例测试。Web 和 Windows 保留原有鼠标和选字步骤。
- 未修改产品源码、布局、交互、Penpot、公开命令或工作流。新证据仍随现有 Android 产物上传。

## 关键变更

- [B08 观察器](../../scripts/browser/android_search_tap.cjs)在 Esc 前挂载，在断言结束后释放。即使断言超时也尝试回收事件。一次触摸只发一次，保留原来的 5 秒断言。点击前后会核对目标段落、焦点、选区、文章和滚动位置，继续核对两栏实绘、命中及隐藏时开关的可访问名称和按下状态。
- [Android 证据核对](../../scripts/android_ui_evidence.py)独立检查 B09–B11 的提示文案和时长、两套系统任务记录、重开任务、操作前后和重开时同一文章的收藏值。Release 还核对三份系统窗口树和两份截图及 OCR。历史报告缺少新字段时须用其原提交复核。
- [实机操作表与留证格式](../testing/release-ui-coverage-matrix.md#原生-ci-与实机留证)合并列出听读、返回、物理屏幕和候选窗步骤。H03 与 H05 共用同一部手机，分开执行。

## 验证与验收

### 原候选与首次异常

在原工作树的 `target/host-ui/local/` 内保留以下材料。使用原版 `python3 scripts/check_ui_feedback_matrix.py --profile <平台> --commit <完整 SHA> --evidence <目录> --output <另存文件>` 重算。六个平台的流程、来源摘要及判定均与原汇总一致。

| 提交与证据 | 结果 |
| --- | --- |
| 合并候选 `842f9772d688` 的 [CI](https://github.com/Develata/RSS-Reader/actions/runs/48886815698) 与 [Pages](https://github.com/Develata/RSS-Reader/actions/runs/48886815883) | Web 40、Windows 4、Android 11、Linux 2、Pages 1。CI 18 项成功，Pages 构建成功、部署跳过。 |
| 源码 `f346f4f8d842` 的 `exit-macos-f346f4f8d842/macos/acceptance.json` | P03、P04 通过。报告 SHA-256 为 `f28e7644ff41badc717bfa26adc4e26a53dc3bc16bde9696406f940351da797c`。 |
| Android 15 ARM64 模拟器，WebView 124.0.6367.219，393 CSS px | 首次 `exit-android-f346f4f8d842/android/reader/` 中 B08 在第 9 段等待收栏，5 秒内 14 次查询均为 visible，B03 因后续步骤未执行而缺证。截图 `failure.png` 只说明终态两栏可见。 |
| 同一 APK 的 `exit-android-f346f4f8d842-observed` 和 `rounds-search-tap.log` | 全量复验 11/11。另一个进程中连续 12 轮均通过，共用一个页面。Esc 回调到搜索入口回焦 3.9–15.9 ms，首次正文点击回调到隐藏属性变化 284.2–338.4 ms。12 轮均先回焦搜索入口，再由正文接收点击。 |

原 APK SHA-256 为 `3aa6ba109f61ce42bbeffad065f09255a314b214112734e5bc4aec6443667f9f`，首败报告为 `17602acff679c017e87a3f69e67e842a35890e691f284faf2df31a28db329bfa`，首败截图为 `b35b91e598faf4fec126df32a7afe2e540adb86a63561426604b2cffaa3d1481`，12 轮日志为 `37c31eeae1f1b9f3021116e6e7549722cb9d07f67200c38c65c4e2e4bfdd302b`。

### 本轮自动化

| 命令或实验 | macOS 27.2.1 ARM64 的结果 |
| --- | --- |
| `python3 scripts/check_ui_feedback_matrix.py`、`python3 scripts/test_ui_feedback_matrix.py` | 66 条定义、80 个源码字面入口，20 项测试通过。旧 CI 的 Android 报告按新判据得到 7/11，B08 缺新断言，B09–B11 缺新增首页数据。保留旧报告原样。 |
| Node 22 的 `--check` 与受控事件实验 | 4 个改动脚本语法通过。用原 `reading_controls.js` 与新观察器跑受控事件序列，正常点击收起。取消、无 click、点击后 70 ms 导航回焦、收起后导航再回焦均留下不同轨迹，终态都可见。此实验不证明原故障的成因。 |
| Node 24 的 `node --test` 三组 CI 脚本、`actionlint` 1.7.12、独立 wasm runner 测试、macOS 打包、Web 打包、构建标识测试 | 分别通过 17 项、工作流检查、10、8、4、1 项。独立 release-ui runner 的格式、Clippy 及测试通过。 |
| `cargo fmt --all --check`、`cargo clippy --workspace --all-targets --locked -- -D warnings`、逐 crate Clippy、`python3 scripts/check_rule_boundary.py entries entries_state feeds settings reader --target-dir target` | 通过。Android ARM64 的 app 与 CLI 交叉检查、CI 四组 wasm Clippy、Pages 快照示例测试通过。 |
| `cargo test --workspace --locked --no-fail-fast -- --test-threads=1` | 1306 通过，6 忽略，92 失败。92 条失败日志均含本机权限错误，回环监听单独验证得到 EPERM。 |
| `adb devices -l`、`python3 scripts/test_macos_ui_workflows.py --output <隔离目录>`、Playwright 1.64.1 启动 Chrome | ADB 服务无法监听，macOS 隔离库已建，Dioxus 建立本机编辑套接字被拒，未进入原生窗口。Chrome 启动中止。网络、浏览器、Android、Windows 与 Linux 交由本提交托管检查补验。macOS 两项仍须另行实跑。 |

### 实机专项

以下六项对应本记录开头的源码候选，人工通过 0、失败 0、未执行 6。没有实际听读、手势或实体键盘记录的单元格均保留未执行。新候选须重新填写完整 SHA。

| 项目 | 可核实的部分 | 尚需实机证据 |
| --- | --- | --- |
| H03 | Android 15 模拟器首按提示约 4.999 秒，Release 截图识别到“再按一次返回键退出”，任务 14 移除、重开 15。隔离包重开读到文章 100 的收藏。 | TalkBack 版本、焦点与实际逐步播报，尤其是首按语音。 |
| H05 | B06 的四个操作命中，B01 关图，B09–B11 的按键和两份任务记录。 | 真机、横竖屏、字体档位、安全区与手指落点，最近任务和重开录像。 |
| H01 | Mac18,1，macOS 27.2.1，VoiceOver 应用版本 10。已有 AX 目录证据。 | VoiceOver 实听、语言、键序、时间点。 |
| H06 | 同一台 Mac 已安装微信输入法 3.0.3。B04、W02、B03 覆盖部分输入行为。 | 实体键盘布局、实际候选窗、按键及结果。 |
| H02 | W01、W02 原生 WebView2 输入和弹层。 | Windows、WebView2、NVDA 版本及实听、Speech Viewer 记录。 |
| H04 | G01、G02 的 WebKitGTK 会话及文件取消。 | Linux 桌面、WebKitGTK、Orca 和语音输出、键序及实际播报。 |

## 结果

原有结果与本次修改后的验收分开计数。自动化不替代人工签收，保留草稿。

## 风险与后续事项

仅在取得失败事件或可靠重现后调整产品。切勿用增加固定等待、补点或放宽断言掩盖失败。

## 给下一位 Agent 的备注

先核对 PR 的实时 HEAD 与合并 SHA，再按[离线复核入口](../testing/release-ui-coverage-matrix.md#android-失败定位与离线复核)比对 Android 报告。H03 与 H05 先做，H01 和 H06 可在同一台 Mac 上顺序执行。公开命令另行确认。
