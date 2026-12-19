# 六端验收矩阵与打标前核对

- 日期为 2026-12-20（UTC+8），Mac Codex 与 Windows Codex 协作。
- 分支 `codex/android-exit-lifecycle`，工作树 `/Users/develata/.codex/worktrees/reader-escape-scroll/RSS-Reader`。
- 产品与构建固定在 `ce7818ea0c34403024b3cdca08409ba93616f9eb`。本轮采集时 HEAD 为 `e0ca8e8f6e49433dcda2dcc56edc903b6d75a685`。交接前 HEAD 为 `6e6c72c3d20c2647722dd2534bf82503b3df5f7a`，该提交包含矩阵说明、汇总和反例测试。
- 状态为 `validated`，范围限本地自动化。未创建 tag，未发布。[机器摘要](../testing/evidence/2026-12-20-matrix-preflight.json)列出每行断言数、各端回执与包摘要、进程和时间记录。

## 工作摘要

六端 **60/60**，共 **267/267** 个必需断言。原候选旧包在当时规则下可逐字节重建 60/60。现行判分读不到旧 Release 回执的 `launches`，首次重判为 57/60，B09、B10、B11 均缺证。保留该次失败，重跑整套 Android 后再汇总。人工 **0/6**。

## 影响范围

改动限[验收矩阵](../testing/release-ui-coverage-matrix.md)、[汇总脚本](../../scripts/summarize_ui_matrix.py)、[回归](../../scripts/test_ui_feedback_matrix.py)和本地交接。产品、样式、触摸行为、CI 工作流与判分条件均未改。两份 APK 与[原六端记录](./2026-12-18-webview-exit-six-hosts.md)的构建清单逐一核对。产品 SHA 与采集、汇总脚本 SHA 分开记录，不能把本轮记作新 HEAD 的发布构建。

## 关键变更

汇总从复核一致的 B09 提取首次返回前的空库 OCR，单列在平台表下及 `hosts.android.firstInstallScreen`。重复标题、空库提示与无法确认分别报告。没有全新安装凭证或 B09 失效时不采信画面结果。先补说明和测试，旧脚本因缺少字段失败。补实现后，替换 OCR 为看似正常的文本仍会导致 B09 失效。B08 说明同步写清填写搜索词后先清空再 Esc 的既有顺序。

## 验证与验收

### 自动化验证

| 宿主 | 流程 | 必需断言 | 本轮动作 |
| --- | ---: | ---: | --- |
| 正式 Web | 40/40 | 204 | 原始文件重判 |
| Pages | 1/1 | 4 | 本地 Pages 包独立重判 |
| macOS | 2/2 | 2 | 原生回执重判 |
| Linux | 2/2 | 2 | aarch64 WebKitGTK 原生回执重判 |
| Windows | 4/4 | 21 | WebView2 原生回执重判，含 W03 中英文布局与路径读回 |
| Android | 11/11 | 34 | 新跑 back、reader、home、input、files、release-exit 六组，再离线重判 |

- 固定产品检出执行 `bash scripts/run_release_ui_regression.sh` 默认四阶段。wasm 检查通过，app 459 通过、2 忽略（同一手工性能测量在两个目标中各一次），host contracts 19 通过，Web 104 通过。Cargo 提示 workspace 的 `getrandom` 未使用。未运行可选 `--full`、独立长验收或全仓发布构建。
- 采集目录为本工作树的 `target/android-home-pairs-20261220/`。使用 `full.py` 调用固定产品检出的 `scripts/native_ui`、原造库夹具副本和采集提交的六组驱动。每组独立资料库。Android 15 API 35 arm64、WebView 124.0.6367.219、393 CSS px、宿主 GPU，Node 22.24.0。隔离 APK 为 `2ae8a8f4…`，正式包名不可调试的本地签名 R8 为 `2b095ca0…`。
- `python3 scripts/check_ui_feedback_matrix.py` 核对 66 行、74 个 UI 入口。`python3 scripts/test_ui_feedback_matrix.py` 52 项及 `python3 scripts/test_ui_matrix_summary.py` 4 项通过。Node 24.24.0 的 `node --test` 覆盖 api_traffic、server_acceptance、workspace_response_probe、android_launcher、reader_tap_timing、android_task_state，65/65。改动的 Python 文件通过 Ruff，`git diff --check` 通过。
- 重解压旧归档核对 1858 个文件摘要。新版包 `RSS-Reader-ce7818ea-matrix-20261220.zip` 在上述采集目录内，共 175 个条目，SHA-256 为 `943fb9b52f30c5f43ddd5c607f5afb85fc83bc51cb705c62c9dd157c6fa3f6bf`。独立解压并从汇总提交导出脚本和矩阵。六份重算回执与包内 JSON 一致，汇总与 `current.json` 逐字节一致。

### 手工验收

按用户安排暂缓。下列各项均无本轮人工操作或听感证据。[最短步骤与回填字段](../testing/release-ui-coverage-matrix.md#原生-ci-与实机留证)按同一安装包分项记录。

| 次序 | 项目 | 结果 |
| --- | --- | --- |
| 1 | H03 TalkBack | 未执行 |
| 2 | H05 实体边缘手势和安全区 | 未执行 |
| 3 | H01 VoiceOver | 未执行 |
| 4 | H06 实体键盘和中文输入法 | 未执行 |
| 5 | H02 NVDA | 未执行 |
| 6 | H04 Orca | 未执行 |

## 结果

- **B08** 常规空查询用例一次成功。回焦后 14.5 ms 观察到搜索层移除，随后 22.4 ms 按下。输入法已隐藏，按下、抬起、click 均命中原段落，工具栏收起一次。
- **非空查询专项**。Windows 端小米 2201123C，Android 15、WebView 157.0.8103.50、隔离包 `411b8455…`、PID 4375。交错直发 Esc 和等下一帧各 4 次。Mac 核对脱敏包摘要与 19 个清单项，逐条用 `android_search_timing.search_timing` 重判。8/8 按钮先回焦，33.6–49.6 ms 后观察到移除。采点时视口偏移 298.18 CSS px，按下时均已回零，系统隐藏回执再晚 428–466 ms。8 次都点在别段，均有一次可信 click、一次收栏、原查询读回和零滚动偏差。严格命中 **0/8**，不并入 B08。没有复现准确命中后不收栏。
- **B09 首启**。空环境单次启动，PID 5868 首次采样 5694 ms 时只有 2 个本包节点，9519 ms 时读到完整空库。重开 PID 6218 也由 2 个节点到就绪，末次采样 13371 ms。这些是采样完成时刻。无重发启动或超时。首按前 OCR 为单标题和空库提示，按后读到“再按一次返回键退出”。
- **B10、B11**。隔离进程 3261、3523 与 R8 进程 5868、6218 各自匹配启动、任务结束、进程死亡及 `EXIT_SELF 0`。延迟复查四个 PID 均无崩溃。另有四个首启对照进程正常退出，均单列。四个隔离 AVD 均已停止，确认测试包、正反向端口映射无残留。
- **渲染对照**。模拟器复用同一进程对照系统截图与 WebView。四组各有一套 DOM 标题、导航和空库提示，四张 WebView 页面摘要相同，各组前后两张系统截图摘要相同。软件后端的系统画面出现重复标题，宿主 GPU 未出现。切换后端是本机规避措施，现有证据未定位底层原因。后续矩阵只依赖结构化回执、OCR 和摘要。

## 风险与后续事项

1. **当前不适合打新发布 tag**。远端最新 [v0.2.4](https://github.com/Develata/RSS-Reader/releases/tag/v0.2.4) 已指向 `87ce46c6`。固定候选的 `cargo metadata --locked --no-deps --format-version 1` 仍为 8 个 0.2.4。[发布工作流](../../.github/workflows/release.yml)对 `v*` 检查全部 workspace 版本。新版本应先同步 Cargo.toml、Cargo.lock 和发布说明。
2. 远端 main 为 `9cb28cc3`。[#85](https://github.com/Develata/RSS-Reader/pull/85) 仍为 Draft，HEAD 为 `e605263e`，合并候选为 `7c2dc349`。[CI 19/19](https://github.com/Develata/RSS-Reader/actions/runs/48980543156) 和 [Pages](https://github.com/Develata/RSS-Reader/actions/runs/48980543158) 属于该 PR。产品候选已包含 PR HEAD，较 main 多 135 个提交，GitHub 查询该产品 SHA 返回 422。需先明确发版范围，整合并锁定最终源码，在最终候选验 CI 和受影响平台。人工验收、风险接受与发布授权另计。
3. 历史两种 SIGSEGV 和单次持续未就绪未在本轮复现。若再出现，保留启动 PID、每次节点数、退出事件和首个故障栈。真机严格窗口下次应缩短页面观察到输入实际送达的路径。Node 收到通知到发送仅 0.028–0.125 ms，不能代表页面事件已到达。仍以原段落、按下时视口和同 PID 输入法记录判定，禁止补点或更换目标。

## 给下一位 Agent 的备注

在汇总提交或本交接提交的仓库根目录执行以下命令。D 指向独立解压目录。脚本不需要连接设备即可重判。平台原始回执保留在 `matrix/` 下，真机附加原始轨迹在 `phase/reader/`。

```bash
D="$PWD/target/android-home-pairs-20261220/reopened"
SHA=ce7818ea0c34403024b3cdca08409ba93616f9eb
(cd "$D" && shasum -a 256 -c SHA256SUMS)
python3 -B scripts/summarize_ui_matrix.py --commit "$SHA" --evidence "$D/matrix" \
  --pages "$D/matrix/pages" --output "$D/../replay.json"
cmp "$D/current.json" "$D/../replay.json"
```

保留主检出原有两处改动和 #85 独立工作树。本地提交，不推送、合并、改 PR 或触发远端任务。
