# Windows 阅读器回执与文件路径输入

- 日期 2026-12-16（Mac 本地），Windows 端的本地日期为 2026-12-15
- 作者 Codex，Mac 与 Windows 两端协作
- 分支 `codex/reader-scope-b08`，Mac 使用既有 `~/.codex/worktrees/reader-body-status/RSS-Reader`
- 阅读器验收候选 `fcfe1e1bee9fd80960611458dc79649b40fe92f8`
- 文件面板测试提交 `63b104b5c7352601651053985d0770842b698353`
- 交接与[证据摘要](../testing/evidence/2026-12-16-windows-reader-input.json)另作本地文档提交。无 tag 或 release。
- 状态 `draft`，阅读器已验证，原生文件面板待解锁续验。

2026-12-17 已解锁并续验，见[原生文件名框与中英文布局实测](./2026-12-17-windows-file-picker.md)。以下记录保留 12 月 16 日的候选和结果。

## 工作摘要

[上轮交接](./2026-12-16-reader-scope-b08.md)待验的 W02 和 W04 已在 Windows 原生应用上通过。旧版阅读器日志有 24 条 `__copy_value_hoisted`，新调试构建为 0。文件面板另做独立回归，避免中英文输入法影响自动化选择的路径。

## 影响范围与关键变更

- Windows 通用文件面板的测试驱动、测试夹具、[验收矩阵](../testing/release-ui-coverage-matrix.md)和回执检查。产品 Rust 代码、交互、依赖和输入法设置均未改。
- [旧 W03 诊断](./2026-12-15-windows-shared-closeout.md#首次失败与复验)记录中文布局下一次路径读数仅首字符匹配，未保留完整误输字符串。用户报告的 `/` 被替换为 `、` 作为明确反例。驱动原来用 SendKeys 逐键输入，转义按键符号仍会经过输入法。
- 选文件时只对候选进程的前台对话框操作。[PowerShell 驱动](../../scripts/native_ui/windows_file_dialog.ps1)定位文件名框，直接写入 Unicode 路径。按 Enter 前必须逐字读回一致并保持焦点。[W03 夹具](../../scripts/browser/windows_file_workflows.cjs)文件名为 `RSS Reader 中文 + (sample).css`。回执检查取消、选择、所属进程、输入语言与完整路径。路径写入使用 [ValuePattern.SetValue](https://learn.microsoft.com/en-us/dotnet/api/system.windows.automation.valuepattern.setvalue?view=windowsdesktop-9.0)，不依赖键盘布局生成路径字符，也不使用剪贴板。

## 验证与验收

本地证据根目录 `S=target/reader-tap-20261216/windows-sync`。通过已授权的 Windows 会话传递增量 Git bundle 和原始回执。两端先核对 SHA-256、前置提交和实际检出。Windows 使用新的短路径检出、隔离 SQLite 和独立 WebView2 配置。Mac 从对应源码执行判分，核对回执、进程、驱动和日志。原始 Windows 汇总保留 CRLF，Mac 生成 LF，统一换行后逐字节比对。

### 阅读器 fcfe1e1b

- Windows 11 x64 build 26300.10248，Rust MSVC 1.99.1，Node 22.24.0，Playwright 1.64.1，WebView2 158.0.4370.61。用 `cargo build --locked -p rssr-app --bin rssr-app -p rssr-infra --example browser_fixture_library` 构建，开启调试断言。EXE SHA-256 为 `3f85b77f60706748c669a2febe1788ca71a9531d2da8fd9e6d75b5fc1effdcbd`。
- `python scripts/native_ui/host.py windows … --suite reader` 通过 W02 的 6 项、W04 的 8 项。1280 与 390 CSS px 插入 96 px 后段落返回偏差均为 0 px，工具栏切换偏差均为 0 px。每档测得 6 个组合状态下的按键未被截获，退出后键盘、手势、图片、弹窗与观察器计数均清零。
- 应用 PID 20940、WebView2 PID 5256。进程日志 1322 字节，两档记录的日志 SHA-256 一致。命中阅读页作用域警告 0 条，另有 6 条隔离夹具刷新警告。窗口输入布局采样为中文 `0x08040804`。系统前台曾切走，文档焦点采样为 50/50、103/103。两类采样分开记录。
- Windows 原判和重判逐字节一致。Mac 对 `S/fcfe1e1b-reader-small.zip` 解包，核对哈希后用 `git archive fcfe1e1b` 中的 `scripts/check_ui_feedback_matrix.py --profile windows --commit <完整 SHA>` 重判，结果一致。W01、W03 未选，整体退出 1。16 张原生截图留在 Windows 的 `C:\rssr-fcfe1e1b\target\fcfe1e1b-reader-full.zip`。

### W03 输入法与文件面板

- 回归先行。使用原判分器时，读回含顿号、全角冒号、尾部多字符、空值、进程不符、面板未关闭和缺失输入语言的七种反例仍会误过。加上明确的正斜杠替换反例后，`python3 scripts/test_ui_feedback_matrix.py` 的 34 项通过，`python3 scripts/test_ui_matrix_summary.py` 的 4 项通过。`python3 scripts/check_ui_feedback_matrix.py` 核对 66 行定义，不能用它单独证明实测。
- `node --check scripts/browser/windows_file_workflows.cjs`、PowerShell 语法解析和 `git diff --check` 通过。Mac 上 `pwsh -NoProfile -File "$S/probe-input.ps1" -Driver "$PWD/scripts/native_ui/windows_file_dialog.ps1"` 在模拟的文件名框上运行实际驱动选取分支，正确路径只确认一次，取消只发 Esc，顿号替换、全角冒号、末尾多字符、失焦、错误进程与非子窗口均未按 Enter。此项只验证控制流程。
- Windows 复验使用 `python scripts/native_ui/host.py windows --binary <应用> --fixture-bin <同次构建的夹具> --output <新目录>`。单项加 `--suite files`，完整套件不加此参数。单项中其他行缺失时总判分退出 1，按分项实测记录。
- 首次在中文布局打开面板时，测试对话框 PID 11328 未取得系统前台。驱动在发送 Esc 前中止，保留失败，不将其归为路径错字。第二次 PID 33428 同样未取得前台。两个面板线程均记录输入语言 0804。事后系统报告 Windows 会话 1 已锁定，无前台窗口。两次均未走到选路径，不能据此判定输入法造成失败。
- 两次的 EXE SHA-256 均为 `c9868bbf35dded7f24c9b4a65adccc62cc05ee8325c4d470dd6fdf09d091a943`。两份 `acceptance.json` 的状态为 `failed`，无已完成断言，矩阵 W03 为 `missing`。独立 SQLite 读数都确认设置未变。Mac 收到 `S/63b104b5-focus-small.zip` 后用对应 SHA 的判分器复核，两次结果均与 Windows 一致。
- Windows 单独核对路径传递。Node 22.24.0 通过 `execFileSync` 将夹具路径传到 Windows PowerShell 5.1.26100.10248，再以 UTF-8 JSON 返回。首次临时探针读到 PowerShell 附有元数据的字符串，保留记录，另建目录使用纯文本读取。第二轮 `/` 和 `\` 均逐字往返并读到相同 CSS。分别替换这两种斜线为顿号、冒号为全角冒号的三种输入均在读文件前被拒绝。Mac 核对 `S/transport-02.json` 的原始 SHA-256、退出码与内容摘要，5/5 通过。未调用原生面板。

## 结果、风险与后续事项

- W02、W04 对 `fcfe1e1b` 的 Windows 复验已完成。`63b104b5` 的真实 W03 尚未通过，中文和英文路径选择均待执行。未继续启动依赖交互桌面的 Windows 全套。
- 输入语言取自对话框线程的 [GetKeyboardLayout](https://learn.microsoft.com/en-us/windows/win32/api/winuser/nf-winuser-getkeyboardlayout) 低位语言标识。确认布局和文本读回仍不能替代真实中文组词、候选窗、实体键盘或辅助技术反馈。本轮人工 H01–H06 未执行，0/6。
- 历史 `309e3cfc` 自动化 60/60 只适用原候选与原判分规则。没有将本轮不同 SHA 的结果相加。PR #85 和原检出未动，未推送、触发远端工作流、合并或发布。

## 给下一位 Agent 的备注

- 先看 `scripts/native_ui/windows_file_dialog.ps1`、`scripts/browser/windows_file_workflows.cjs` 和 `scripts/check_ui_feedback_matrix.py`。前台、输入语言、文件名框逐字读回和 SQLite 结果是四个独立观察点。失焦时先核实测试窗口和进程，保留失败，在全新隔离目录复验。
- 用户在 Windows 本机解锁并保持会话可交互后，从 `C:\rssr-63b104b5` 核对 HEAD 和 EXE 摘要，可复用同一构建。选择新的 `target/` 输出目录，先在当前布局完成 W03，再仅向测试窗口请求另一已安装布局，用同一 EXE 跑完整 Windows 套件。记录 0804、0809 的实际值及前台、取消、预览、保存、重进和 SQLite 读回。窗口归属或前台不符时停止输入，不改系统设置。
- Mac 留存 `S/RSS-Reader-Windows-recheck-20261216.zip`，含 20 个已核验文件，SHA-256 为 `ccae4731f3f601a6c86e19f41234078ac40ae80f087cd7af9ff8d53904731c2b`。完整失败记录在 Windows 的 `C:\rssr-63b104b5\target\63b104b5-focus-full.zip`。
- 人工输入按[矩阵 H06](../testing/release-ui-coverage-matrix.md)验拼音组词、左右键与 Esc、提交汉字、退出编辑后再切篇。不要用自动化的组合状态事件替代真实候选窗。
