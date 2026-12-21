# 共享 Rust 逻辑第 1–13 项 Windows 原生验收收口

- 日期 2026-12-15，作者 Codex，状态 `validated`（本地自动化）
- 分支 `codex/windows-shared-closeout`，独立克隆 `C:\Users\QQ\Downloads\rssr-309ecf67`
- 构建与验收 HEAD `309e3cfc45824f6b386365e31bd8c5bc393ecf67`
- 文档基点 `e823a33e763c135c736b0be0f3b4ddd3b8cebe1d`，本记录随该基点之后的唯一文档提交交付，精确提交见增量 bundle 分支头。无 tag 或 release。

## 工作摘要

[共享清单](../design/native-shared-logic-inventory.md)第 1–13 项的本地自动化验收收口，60/60。Windows 新跑 4 项，另 56 项来自[原交接](./2026-12-15-presentation-finish.md)同一候选的历史证据重放。人工 0/6，均未执行。

## 影响范围

实际运行 Windows 原生 rssr-app、WebView2、独立 SQLite 夹具和系统文件面板。正式 Web 40、Pages 1、macOS 2、Linux 2、Android 模拟器 11 只重放。原仓库、其他工作树与用户库保持原状。未做远端操作、发布验收或跨语言宿主验证。

## 关键变更

只新增本交接。未变更产品、测试驱动、工作流或判分规则。独立克隆的 `target/` 存放工具、构建和运行材料。回传 ZIP 的 `evidence/` 对应 `target/win-b309e3cf/`，`history/` 保留首轮及诊断，`supplement/` 提供额外观察与本机审计脚本。仅原生入口和仓库判分脚本产生正式成绩。

## 验证与验收

### 输入与环境

- 输入 ZIP SHA-256 `3461277febb5074d4affce649d1ecb2fd1b29e1fc65d5e8750464cbe0d87d79a`。50 条 SHA256SUMS 全匹配。原 bundle `db34dabf717261d36a31512a8f085c6bcf53358f6e2e3265bbdb625c54ed8439` 经 `git bundle verify` 确认为完整历史。分支头的父提交是代码候选，`git diff --exit-code HEAD^ HEAD -- . ':(exclude)docs/**'` 在原交接头退出 0。五份原 workflow-results.json 与原索引 matrix.reports 的摘要逐一相符。
- Windows 11 家庭中文版 26H2 26300.10248 x64，系统 DPI 96，普通用户会话 1，WebView2 Evergreen 158.0.4370.61。Git 2.56.1.windows.2，稳定版 Rust/Cargo 1.99.1 MSVC，link 14.44.35229.0，Python 3.15.3，PowerShell 7.6.9 与 Windows PowerShell 5.1.26100.10248。默认 Node 26，验收进程局部使用 Node 22.24.0、npm 11.21.3、Playwright 1.64.1。详见 `environment.json`。
- 只构建一次。EXE SHA-256 `d34436651163c265cf2a053401c8c667d78fe6737dbbbc823c07a905364015e2`，造库工具 `2f0521070244f8420cb3bb55610ffddcdf432f7f9971f67101631746b97ace4d`。每组按入口复制 EXE 和关闭后的种子库，各用独立 WebView2 目录。100 篇文章、6 个本地来源。三份 process.json 与实际 EXE 摘要、回执身份、WebView2 父 PID、配置目录核对通过。

### 自动化验证

以下命令在干净的代码候选上分段执行。先把随包 evidence 下各平台目录复制到全新的 `$run`，不得预建 `$win`。构建和依赖安装只需一次。

```powershell
$code = '309e3cfc45824f6b386365e31bd8c5bc393ecf67'
$run = 'target/win-b309e3cf'
$win = "$run/ci-native-windows"
$env:PYTHONUTF8 = '1'
python scripts/summarize_ui_matrix.py --pages "$run/pages" --commit $code --evidence $run --output "$run/before.json"
$env:CARGO_PROFILE_DEV_DEBUG = '0'
$env:CARGO_INCREMENTAL = '0'
$env:CARGO_TARGET_DIR = 'target/native-windows-build'
cargo build --locked -p rssr-app --bin rssr-app -p rssr-infra --example browser_fixture_library
npm.cmd install --no-save --ignore-scripts --prefix target/ci-playwright playwright@1.64.1 node-win-x64@22.24.0 --no-audit --no-fund
$env:NODE_PATH = (Resolve-Path target/ci-playwright/node_modules).Path
$env:Path = "$env:NODE_PATH\node-win-x64\bin;$env:Path"
node -e "require('node:sqlite')"
python scripts/native_ui/host.py windows --binary target/native-windows-build/debug/rssr-app.exe --fixture-bin target/native-windows-build/debug/examples/browser_fixture_library.exe --output $win
python scripts/check_ui_feedback_matrix.py --profile windows --commit $code --evidence $win --output "$run/windows-recheck.json"
python scripts/summarize_ui_matrix.py --pages "$run/pages" --commit $code --evidence $run --output "$run/full.json"
```

预检退出 1，56 passed，仅 W01–W04 missing。构建、依赖和 SQLite 加载通过。最终 host、grade、full 均退出 0，21 个必需断言全部通过。三个 source 均 passed，无页面或判分错误。原判、独立重判的 sources 与 workflows 一致，两份文件逐字节相同。汇总无 differences、error 或外部待计项。

### Windows 实测

路径以 `evidence/ci-native-windows/windows/` 为基准，各组见 `acceptance.json`。PID 按应用 → WebView2 列出。

| 流程 | 进程和宽度 | 观察与结论 |
| --- | --- | --- |
| W01 通过 4/4 | back 7524 → 19124，1280、390 | 长文 Esc 先关图并回焦，激活与恢复分别为 220→220、175→175 px。两宽各三次工具栏返回，900 px 处重开原段，偏移差均为 0。关闭来源回列表，窄屏目录关闭回列表，退出订阅编辑回订阅页。13 张图见 back/。 |
| W02 通过 6/6 | reader 18876 → 2076，1280、390 | M、F 切换并还原，正文未换挂载节点。J 和右箭头切篇后回同一 ID 和原文，文档位移分别为 0、96 px，四次视口偏差均为 0。核对 reader:100 → reader:99、关图回焦、输入与组合事件保护。退出后键盘、手势、图片、弹窗和观察器计数归零，锁滚样式清除。 |
| W03 通过 3/3 | files 26488 → 29256，1280 | 两次真实“打开”面板均由 26488 持有，驱动逐次检查前台。Esc 显示“已取消载入 CSS 文件。”，草稿与库不变。选择 `RSS Reader sample.css`，显示“已从文件载入并预览自定义 CSS。 尚未保存。”，计算值 17，库未变。显式保存显示“设置已保存。”，重进值相同。再编辑出现“离开此页会放弃未保存修改。”，离页重开仅恢复已保存值。独立 Node 只读连接分阶段断言，退出后 Python 只读确认相对种子仅 user_settings.custom_css 变化，值为 `:root { --rssr-picker-proof: 17; }`。 |
| W04 通过 8/8 | 同一 reader 进程，1280、390 | 点按两栏同步，隐藏前后原段分别为 377.171875、353.71875 px，差值均为 0。滚轮、End、PageUp、Home、正常行高翻页、Tab、搜索“j 阅读”、双击选词、关图回焦及切篇返回 reader:100 均通过。见 reader/{1280,390}-bars-{visible,hidden}.png 和同目录其余 6 张图。 |

### 首次失败与复验

- `history/win-a309e3cf/` 保留首次完整运行，三个退出码均为 1，59/60。W03 在 PID 18004 的文件面板发键前发现失焦，未发 Esc。WINFILES 为 failed，W03 因断言缺失由脚本记为 missing。首次 files 回执 SHA-256 `631c3f4fc5ea5cdc993c0a81c0dca996bbaef226396680fb627350f8c56f89c6`。
- `history/files-probe1` 至 `files-probe6` 为同一 EXE 的 `--suite files` 诊断。1、3、5 复现前台切回 ChatGPT，2、4 选择后未关闭。第 4 次窗口初始布局为中文，路径仅首字符匹配且有非 ASCII 字符。曾向测试对话框请求已有英文布局。第 6 次实测英文布局，路径完整匹配，W03 通过。局部运行仍缺另两组，均未计入最终成绩。
- 完整复跑新建目录，观察进程只针对测试窗口。用 `node target/observe.cjs $run` 核对进程和采集 WebView 反馈，`python target/focus.py $run ime` 记录面板及布局，失焦时尝试用 agent-desktop 1.4.0 激活本次应用的“打开”窗口。最终布局为 0x08090809，实际输入 111 字符完全匹配。额外激活请求在取消窗口已消失时返回 WINDOW_NOT_FOUND，未发送输入。所有文件选择和按键均由仓库驱动执行，未变更系统策略或判据。判断为前台与输入环境干扰，未确认产品缺陷。
- `files-visible.json` 含六次页面读数。补采截图 `files-1.png` 至 `files-4.png` 记录草稿至保存，第 5 张为切页过渡帧，末次截图遇宿主关闭，未生成第 6 张。重进由字段断言和库读回确认。补采不参与矩阵评分。

### 人工验收

H01–H06 均未执行（0/6）。同一候选在隔离库中准备两个来源、至少三篇未读和一篇带图、文末链接的长文。按[实机签收单](../testing/release-ui-coverage-matrix.md#原生-ci-与实机留证)记录版本、按键、逐步反馈及录音录像时间点。

| 项目 | 下一步 |
| --- | --- |
| H01 VoiceOver | 选两来源听状态和数量，目录首尾与 Esc 回焦，清空刷新间隔再修正。 |
| H02 NVDA | Tab、Shift+Tab、空格选一行听全选框半选。切换浏览与焦点模式，检查来源和窄屏目录首尾、Esc 回焦、间隔错误与修正。留 Speech Viewer 顺序及实听记录。 |
| H03 TalkBack | 滑动探索、双击目录和来源，系统返回听回焦、选择摘要及间隔错误修正。再验首页双返。 |
| H04 Orca | 切换模式听来源、字段错误与修正、目录回焦，取消主题文件选择听反馈并核对草稿。 |
| H05 手机边缘 | 真机最大字号、手势导航、横竖屏核对首尾、安全区、文末链接、四项阅读操作及关图落点。再验首页双返。 |
| H06 实体键盘与中文输入法 | 搜索和订阅编辑分别组词、左右选词、Esc 取消，核对查询与文章不变。重输并提交，核对汉字和结果，退出编辑按 J 只切一篇。录候选窗与键序。 |

H01–H04 还须收栏后依次听已读、收藏名称和状态，分别操作一次，确认只切一次并回原段续读。H03、H05 首页首次返回应有退出提示，5 秒内再返回，核对最近任务无卡片、重开回首页、旧提示消失且收藏保持。

## 结果

原判与独立重判 SHA-256 均为 `8f412b8b22c4761e0f52c50f047aada5eba0bc090878894c5ad4af6aa401ba28`，最终 full.json 为 `06d03cb933167a02f99ec26abd41946cd40b4da143253294b81bb1dd1e988e95`。详见回传包 `evidence/audit.json` 和根目录 SHA256SUMS。结论仅适用于该 SHA 的本地自动化。

## 风险与后续事项

- 各组启动时对六个回环夹具来源的刷新均有请求失败警告。原生进程先于浏览器驱动的本地 HTTP 服务启动，files 组不启动该服务。本次使用已造好的隔离库，未验收在线刷新。
- reader/app.log 有 24 条 Dioxus `__copy_value_hoisted` 警告，指向 `reader_page/session.rs:161` 在 shell 写入完成时对页面状态的 `try_peek()`。本次未见崩溃、错误归属或清理失败。跨作用域读取风险保留跟进，未据此改变候选。
- 无人工参与。未重跑全工作区、其他五端或排查 Android B08。保留 #85 现状。

## 给下一位 Agent 的备注

在含原交接提交的仓库核验 `git bundle verify windows-closeout.bundle`。解压 ZIP 后先在包根运行 `shasum -a 256 -c SHA256SUMS`。将 `evidence/ci-native-windows` 单独复制到原 Mac 五端 evidence 的新副本中，勿混入 history。令 `R` 指向该副本，在原代码候选执行以下命令。

```bash
python3 scripts/summarize_ui_matrix.py --commit 309e3cfc45824f6b386365e31bd8c5bc393ecf67 --evidence "$R" --pages "$R/pages" --output "$R/mac-replay.json"
```

预期退出 0、60 passed，人工 6 项独立列出。回传包不含应用、SQLite、WebView 用户数据和构建缓存。原始 JSON 保留测试路径、PID 和已结束的回环端口，补充审计脚本需要本机保留的隔离库和 EXE，Mac 重判无需这些文件。
