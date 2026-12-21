# Windows 中英文文件选择与阅读器复验

- 日期 2026-12-17
- 作者 Codex，Mac 与 Windows 两个会话协作
- 本地分支 `codex/reader-scope-b08`，检出位于 `~/.codex/worktrees/reader-body-status/RSS-Reader`
- 构建与验收提交 `6cf33d4d77effdc9ffc282608dcce91fe6a049d7`。前次驱动 `63b104b5c7352601651053985d0770842b698353`。文档及[实测摘要](../testing/evidence/2026-12-17-windows-file-picker.json)单独提交。
- 无 tag 或 release。本次验证范围为 Windows 本地原生自动化。

## 工作摘要

接续[前两次失焦记录](./2026-12-16-windows-reader-input.md)。桌面解锁后，旧驱动在中文、英文布局下都停在识别文件名框这一步。真实控件是 `Edit`，但 UI Automation 将其报告成 `ControlType.Pane`，没有提供 `ValuePattern`。这三次都未写入路径，不能归因于标点被输入法改写。

## 影响范围

本轮只改 Windows 文件面板测试驱动、W03 回执检查、反例与[验收矩阵](../testing/release-ui-coverage-matrix.md)。应用、阅读交互、依赖和工作流不变。没有修改用户资料库、全局键盘设置或剪贴板。

## 关键变更

- [面板驱动](../../scripts/native_ui/windows_file_dialog.ps1)保留进程、前台、焦点与父子窗口检查，同时要求类名 `Edit` 和控件 ID `1148`。实际采样中外层 `ComboBoxEx32` 也有相同 ID。
- 通过带超时的 [SendMessageTimeoutW](https://learn.microsoft.com/en-us/windows/win32/api/winuser/nf-winuser-sendmessagetimeoutw) 调用 [WM_SETTEXT](https://learn.microsoft.com/en-us/windows/win32/winmsg/wm-settext) 写入 Unicode 路径，再用 [WM_GETTEXT](https://learn.microsoft.com/en-us/windows/win32/winmsg/wm-gettext) 读回。除终止符外多留一个字符，防止尾部有多余字符却被截成相同前缀。逐字相等且焦点仍在文件名框才能按 Enter。
- [判分器](../../scripts/check_ui_feedback_matrix.py)同时核对控件身份、对话框所属进程、取消和选择顺序、关闭结果、输入语言与完整路径。[反例](../../scripts/test_ui_feedback_matrix.py)覆盖错误控件、错误 ID、斜杠或反斜杠变为顿号、全角冒号、尾部多字和其他缺失读数。

## 验证与验收

### 复现与本地检查

1. `63b104b5` 使用已核对摘要的原构建。前两次失焦后，本轮在已解锁的 Windows 11 26300.10251 和 WebView2 159.0.4402.55 上新增三次 W03。进程 31084、29692、4324 的选择面板布局分别为 0804、0804、0809。三轮都通过取消及草稿保留，随后在写路径前中止。三次独立读库均未改变设置。原始回执为 `failed`，矩阵 W03 为 `missing`，保留全部五次中止记录。
2. 先更新文稿，再补错误控件与 ID 两个反例。原判分器在这两项误判通过。修正后 `python3 scripts/test_ui_feedback_matrix.py` 通过 34 项，`python3 scripts/test_ui_matrix_summary.py` 通过 4 项。仅运行 `python3 scripts/check_ui_feedback_matrix.py` 核对 66 行定义、74 个入口。Windows 也重跑了 34 项。
3. Mac PowerShell 解析脚本并编译原始 C# 绑定。包内 `probe-picker.ps1` 用模拟控件和消息接口运行 18 项控制流程检查。包括正反斜杠改为顿号、全角冒号、额外字符、失焦、控件和进程不符、消息失败和超时。异常路径均没有按下 Enter。此项只验证控制流程。

### 原生自动化

Windows 从已核验的增量 bundle 检出 `C:\rssr-6cf33d4d`。系统及 WebView2 版本同上述三次复现。Rust 1.99.1 MSVC，Node 22.24.0，Playwright 1.64.1，开启调试断言。每组使用全新隔离 SQLite 资料库和独立 WebView2 目录。两轮使用同一 EXE，SHA-256 为 `ce734b85b2fa7b47be0408fbb8535457de59e79e68c5056e8870008244fa046a`。造库工具、进程与回执摘要见[实测数据](../testing/evidence/2026-12-17-windows-file-picker.json)。

```powershell
cargo build --locked -p rssr-app --bin rssr-app -p rssr-infra --example browser_fixture_library
python scripts/native_ui/host.py windows --binary $app --fixture-bin $fixture --output target/files-01 --suite files
python scripts/native_ui/host.py windows --binary $app --fixture-bin $fixture --output target/full-01
```

上面用 `$app`、`$fixture` 指代实际构建的两个可执行文件。重做时另取未使用的目录名。

| 运行 | 输入语言实测 | 结果 |
| --- | --- | --- |
| files-01，PID 11088 | 取消和选文件均为英文 0809 | W03 通过 3/3。另三项未选，矩阵总退出码 1。 |
| full-01，文件面板 PID 22572 | 取消为英文 0809。只对核实过的选择面板请求切换，窗口和驱动均读到中文 0804。 | W01 4/4、W02 6/6、W03 3/3、W04 8/8。总退出码 0。 |

- 两轮都在真实文件面板逐字读回包含 `RSS Reader 中文 + (sample).css` 的完整路径。取消保留草稿，选择后显示预览，保存并重进后内容一致，再次离页只丢弃未保存的变更。Windows 分别独立读库，只有 `custom_css` 按预期改变。原生路径使用反斜杠，正斜杠另做传递和反例检查。
- 1280、390 CSS px 下共六次原生返回段落偏差为 0 px。两档在段落上方增加 96 px 后恢复偏差、工具栏显隐偏差均为 0 px。每档六个组合态按键未被截获，离页后键盘、手势、图片、弹窗和观察器计数清零。
- 阅读器进程 30224 的日志 1316 字节，阅读页 `__copy_value_hoisted` 为 0。另有六条夹具订阅刷新警告，本次未验收在线刷新。附加观察器在宿主退出时有一次页面采样中断。正式文件组无页面错误，三条断言、重入字段检查和独立读库均已完成。

### Mac 重判与手工边界

- Windows 分别以原候选的 `python scripts/check_ui_feedback_matrix.py --profile windows --commit <完整 SHA> --evidence <运行目录> --output <重判文件>` 复判，与宿主汇总逐字节相同。Mac 解包并通过各自提交的判分器独立重放，统一 CRLF 和 LF 后逐字节相同。另在完整回执的副本注入七个反例。斜杠与反斜杠换成顿号、同 ID 的父控件、错误 ID、路径尾部多字均仅使 W03 无效。插入阅读器警告或将日志改成空白均仅使 W02 无效。
- H01 VoiceOver、H02 NVDA、H03 TalkBack、H04 Orca、H05 实体手机边缘、H06 实体键盘与中文组词均未执行，人工 0/6。布局观测无法证明候选窗操作和拼音提交。[手工最短步骤](./2026-12-15-windows-shared-closeout.md#人工验收)。

## 结果

`6cf33d4d` 的 Windows 本地自动化通过 4/4，共 21/21 个必需断言。单跑 W03 不重复计数。历史 `309e3cfc` 的六端 60/60 和 `fcfe1e1b` 的 [Android B08 对照](./2026-12-16-reader-scope-b08.md)各自独立。未推送、合并、发布、改动 PR 或触发远端工作流。

## 风险与后续事项

- 后续 Windows 版本若变更原生控件结构，先采集类名、父子关系、控件 ID、输入语言和焦点，再判断兼容方式。识别不符时应中止。
- 真实键盘组词需在搜索和订阅编辑中分别核对方向键、Esc、选词提交与离开后按 J 的效果。Android 实体点按仍待同轨迹成功与异常对照。

## 给下一位 Agent 的备注

- Mac 可复验包 `~/Downloads/RSS-Reader-Windows-input-6cf33d4d.zip`，SHA-256 为 `ac1927b57ff6070c7970a11e50cacd7f5ebb7bb1351de6f401e08cfae65ae9e8`。解包后在包根运行 `python3 verify.py /Users/develata/.codex/worktrees/reader-body-status/RSS-Reader`。脚本在临时目录按对应 Git 对象重放。已核对 31 个条目并从解包副本复验。
- 上轮 Mac 的 `target/reader-tap-20261216/windows-sync` 本次未在原位找到。通过 Windows 会话取回前次三份小包，核实摘要后放入新包。新包还包含解锁后的三次失败、两次成功、反例检查及增量 bundle。完整截图留在 Windows。失败包为 `C:\rssr-63b104b5\target\63b104b5-edit-full.zip`，成功包为 `C:\rssr-6cf33d4d\target\6cf33d4d-windows-full.zip`，后者含 34 张截图。完整包摘要由 Windows 报告，Mac 核对的是精简包。
