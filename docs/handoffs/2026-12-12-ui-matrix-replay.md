# PR #85 跨平台验收复核和 macOS 证据

- 日期：2026-12-12
- 作者 / Agent：Codex
- 分支：`codex/ui-experience-acceptance`
- 当前 HEAD：接手时为 `581c301f039c`，目标 `main@9cb28cc3e192`
- 相关 commit：本记录与本轮代码同批提交，提交前为 `commit: pending`，可用 `git log -1 -- docs/handoffs/2026-12-12-ui-matrix-replay.md` 定位
- 相关 tag / release：v0.2.4，无新发布
- 状态：`draft`

## 工作摘要

[草稿 PR #85](https://github.com/Develata/RSS-Reader/pull/85) 的单平台判定原来允许相互矛盾的成功标志，也没有从下载后的文件重新验证整份表。用失败样例确认两处边界后，收紧判定并新增跨宿主复核。按完整合并候选 SHA 分开报告自动化 60 项和实机 6 项。

## 影响范围

- 模块为 `scripts/*ui*matrix*.py`、macOS 原生驱动及判定器、验收矩阵和 CI。
- 涉及正式 Web、Windows、Linux、Android、macOS 与单独构建的 Pages。
- 不改产品界面、业务行为、数据格式或公开命令。结构化命令等确认后另开 PR。

## 关键变更

### 逐项判定

- 拒绝 `pass: true` 与 `failed` 或 `skipped` 同时出现。单条观察损坏时保留同一套件中可独立验证的其他结果。
- macOS 只操作原窗口，拒绝重用非空目录。P03 必须在目录关闭后焦点回到入口。P04 核对开关角色、名称、值、选中态和 SQLite 回读。每个用例检查 AX 快照编号，防止用旧画面冒充回访。

### 汇总

- CI 保存 Web 判定使用的原始 JSON。汇总时重新读取每个平台的源文件，校验运行编号、候选、宿主和逐项判定。缺失、跨平台借用、摘要变化和伪造人工结论都有反例。
- 加入 macOS 原生任务，固定驱动版本及两个可执行文件的 SHA-256。Pages 单独执行。完整汇总和本机操作见[矩阵](../testing/release-ui-coverage-matrix.md#同一候选的跨平台复核)。

## 验证与验收

### 自动化验证

- 本机为 Apple Silicon、macOS 27.2.1、Rust 1.100.1、Python 3.13.18、Node 24.24.0。按整个 PR 与 main 的差异检查。下列结果均为本地验证，远端以 [PR 检查页](https://github.com/Develata/RSS-Reader/pull/85/checks) 对应候选的实际结果为准。
- `actionlint`、`cargo fmt --all --check`、`git diff --check` 通过。`python3 scripts/check_ui_feedback_matrix.py` 识别 66 条和 80 个界面入口。`python3 scripts/test_ui_feedback_matrix.py` 31 项、`python3 scripts/test_ui_matrix_summary.py` 4 项和 test-tools 中四组 `node --test` 共 20 项通过。
- `cargo clippy --workspace --all-targets --locked -- -D warnings`、八个单包 Clippy、工作流的四种 wasm Clippy、Android ARM64 的 app 和 CLI 检查通过。CLI 帮助、目录导航、五项规则边界、wasm 测试驱动、打包和构建标识测试、Pages 快照示例通过。
- `cargo test --workspace --locked --no-fail-fast -- --test-threads=1` 通过 1,306、忽略 6、失败 92。单包以相同参数逐个重跑，合计通过 1,308、忽略 6、失败 92。失败名称相同，均有本机拒绝操作的错误，本地环回监听探针也报 EPERM。首轮四线程另有三项备份用例中断，独立临时目录串行复跑备份进程测试 4/4 通过。
- `python3 scripts/test_macos_ui_workflows.py --output "$RUN/macos"` 在接手基线运行。实际应用在 Dioxus 绑定本地编辑端口时收到 EPERM，未进入窗口，P03、P04 缺证。复用原目录被拒绝且原回执哈希不变。旧版 12 个独立 AX 快照可通过新增控件条件，仅作兼容对照。
- 旧候选 `842f9772d688` 的离线负对照保留 Web 40、Windows 4、Linux 2、Pages 1。旧 Android 仅 3 项满足当前判定，8 项无效，macOS 两项缺失，汇总正确返回非零。旧数据不计入新候选。
- 本机缺 Linux 和 Windows 宿主，无法启动 adb 服务或浏览器测试的本地服务，dx 为 0.7.10，工作流锁定 0.7.9。对应运行和安装包交给相应 runner。

### 手工验收

- H01–H06 均未执行，人工通过 0/6。无可操作的实体手机、读屏播报与实体中文输入记录。先按[矩阵](../testing/release-ui-coverage-matrix.md) 的 H03、H05 听或看首页首次返回提示，五秒内确认后检查最近任务、重开首页、旧提示消失及收藏保留。仍须覆盖目录、来源、错误、阅读和安全区等全部步骤。

## 结果

- 保持草稿。以合并候选 CI 的逐平台原始文件、`ci-matrix` 和同一候选的 Pages 回执复核。人工签收单列。
- Android 搜索关闭后轻点正文的历史单次异常仍待定位。对照 B08 的触摸、焦点、工具栏和首轮失败资料，不因重放通过宣称根因已消除。

## 风险与后续事项

- macOS 的窗口驱动需要图形会话和辅助功能权限。无权限、无快照或启动失败都不能算通过。读屏、真实边缘手势和中文候选窗另验。
- 按 CI 运行编号下载同一轮的产物，7 天内保存。判定器变化后使用原提交复核旧报告。

## 给下一位 Agent 的备注

- 先读 `docs/testing/release-ui-coverage-matrix.md` 和 `scripts/summarize_ui_matrix.py`。候选更新时不要沿用旧通过数。
- 原工作树停在 `f346f4f8d842`，本轮环境仅能读取。另在主仓库已忽略的 `target/pr85-review.0ELAinsp/pr85-verify.FY6r06/RSS-Reader` 按远端提交的树与历史逐一校验后续做。测试日志在该检出的上一级。主仓库原交接文件和 `.codegraph/`、前一临时检出的未提交内容均保留。
