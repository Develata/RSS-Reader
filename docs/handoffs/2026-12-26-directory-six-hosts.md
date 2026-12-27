# 目录渲染与刷新优化候选的六端验收

- 日期：2026-12-26
- 作者 / Agent：Codex
- 分支：本地 `codex/directory-refresh-costs`，远端验收分支 `codex/verify-directory-12f859a8`
- 当前 HEAD：`4dc3b3d1db4bccd046d4b2f592cce2b52dcae5d7`（本次交接前的文档提交）
- 相关 commit：验收 `12f859a8d6b1312abdc55c346445edfdc571ae5d`，基点 `e35ff32c953e11bbbbb95047bb2255306e14a5a1`
- 相关 tag / release：v0.4.0 后的候选。未开 PR、合并、打标签或发布。
- 状态：`validated`（限同一提交的六端自动化）

## 工作摘要

已补齐[目录与刷新优化](2026-12-26-directory-refresh-costs.md)的 Windows 缺口。六端 60/60，271 项必需断言通过。
[CI 第 51964644069 次运行](https://github.com/Develata/RSS-Reader/actions/runs/51964644069)首次执行 19/19 个作业通过。
[证据索引](../testing/evidence/2026-12-26-directory-six-hosts.json)列出每份回执、制品、评测结果与离线包摘要。

## 影响范围

候选包含 `079a7b20`、`f3074430`、`12f859a8` 三项测试和性能变更。文档提交 `4dc3b3d1` 与本次交接均在其后。
使用独立的固定提交检出。保留原工作树及其他分支，未将 Android 专项脚本混入候选。未修改应用、矩阵、工作流或仓库设置。

## 关键变更

1. 本地五端先完成 56/60，明确缺 W01–W04。经授权只推送固定候选到独立分支，并以 `acceptance_long=true` 调用一次 `ci.yml`。核对远端分支 SHA、主线基点、运行事件、尝试号、作业及六份制品的来源与摘要。
2. 本地五端加上这次 CI 的真实 Windows 原生回执可重判为 60/60。另将远端五端单独重判为 59/59，与 CI 的 `ci-matrix.json` 逐字节相同。再加本地同候选 Pages 也得到 60/60。两套结果共用 Windows 和 Pages，不能相加。Pages 仅验证本地构建。

## 验证与验收

### 自动化验证

- 推送前在 macOS 27.3 arm64 完成格式、actionlint 1.7.12、测试工具、发布预检工具、原生模块和 WASM 检查。按 CI 选择的八个包分别执行 `cargo clippy --locked -p "$package" --all-targets -- -D warnings` 和 `cargo test --locked -p "$package"`，另跑规则边界、示例、commands 特性。Rust 1.101.0，WASM 浏览器契约 14/14。发布工具的 `python3 -X utf8 scripts/release-ui/tests/acceptance.py --bash "$(command -v bash)"` 27/27。保留 Cargo 关于未使用 workspace 依赖 getrandom 的告警。
- 正式 Web 用 `shasum -a 256 -c` 复核上轮固定的入口文件、JS、WASM、服务端和夹具生成器五个摘要，重用这些构建并重新执行 `bash scripts/run_ui_workflows.sh web "$OUT"`。其余本地原生运行使用隔离资料库。Pages 从该提交的 git archive 单独生成快照，执行 `dx build --platform web --package rssr-app --release --locked --features pages-demo --base-path /RSS-Reader --debug-symbols false`、`scripts/prepare_pages.py` 和 `bash scripts/test_pages.sh`。

| 平台 | 流程 | 必需断言 | 实际来源及入口 |
| --- | ---: | ---: | --- |
| 正式 Web | 40/40 | 207 | 本地同源服务与 CI 各跑一轮，含长验收 |
| Pages | 1/1 | 4 | 本地静态站独立构建 |
| macOS | 2/2 | 2 | 本机 WKWebView 与 CI，`scripts/test_macos_ui_workflows.py` |
| Linux | 2/2 | 2 | 本机 arm64 容器中 Xvfb、Openbox、WebKitGTK 2.50.6，`scripts/native_ui/run_linux.sh`。CI 为 x86_64 |
| Android | 11/11 | 35 | `scripts/native_ui/host.py android`，API 35 模拟器，本地 arm64 与 CI x86_64，阅读器 WebView 124.0.6367.219 |
| Windows | 4/4 | 21 | CI 真实 WebView2，回传后独立重判 W01–W04 |

- Windows 三组同一 EXE，摘要为 `014582469e17cd3e74f679224055baa43056c766e0d06f1b9fa5270304f0bba2`。返回和阅读组 WebView2 158.0.4370.61，各跑 1280 与 390 CSS px。系统文件面板在 1028 CSS px 实测取消、选择、预览、保存、重开与离页。含中文和特殊字符的文件路径原样读回，系统报告输入语言 0409。另跑 `pwsh -NoProfile -File scripts/native_ui/test_windows_file_focus.ps1` 26/26，覆盖分隔符被替换为顿号时拒绝提交。
- 两组 Android 的初装首页 OCR 均读到一个标题及空库提示。空查询与非空查询各一次，全部三点命中、双栏收起一次。用独立探针 `60762bc7` 对照同进程输入法日志，非空查询移层到按下本地 26.2 ms，CI 598.5 ms。本地仍在隐藏输入法，CI 已隐藏。两者在按下时视口均未收缩，均不满足严格窗口。没有拿矩阵 B08 通过推断真机专项通过。

### 手工验收

按约定 H01 VoiceOver、H02 NVDA、H03 TalkBack、H04 Orca、H05 实体边缘操作、H06 实体键盘与中文输入法全部未执行。上述路径回读不能代替人工输入。

## 结果

在固定源码中用 `python3 scripts/summarize_ui_matrix.py --commit "$PIN" --evidence "$ROOT" --pages "$PAGES" --output "$OUT"` 对两套证据独立重判。
远端单独复核使用 `GITHUB_RUN_ID=51964644069` 与 `--ci`。远端 59 项的汇总 SHA-256 为 `b62f31a6d8f59af71e62fd003add079cbc3a7f923a136fd89f3689fc456d408c`。
离线包重新解压后校验 410 个文件，三份汇总均逐字节复现。

## 风险与后续事项

Windows CI 无法操作接在另一台电脑上的手机。本轮没有取得该机上的新真机记录。B08 严格窗口、两条历史 SIGSEGV 和人工验收各自跟踪。若源码、驱动或判分变化，先定位受影响项，再选择重跑范围。此结果不包含合并、发布或线上 Pages 部署。

## 给下一位 Agent 的备注

隔离检出 `rssr-six-12f859a8/RSS-Reader/target/six/` 下保存本地 `evidence/`、`remote/`、预检日志和 `RSS-Reader-12f859a8-six-hosts-replay.zip`。
该 ZIP 的 SHA-256 为 `452e224c8c9882acb667c28afc5658e4b5e2167f73875d97b0a29bd9241311bb`。先核对摘要，解压到新目录后运行 `python3 -B -X utf8 replay.py`。它使用候选原有判分代码和原始回执，未打包个人资料库、应用安装包或签名材料。
