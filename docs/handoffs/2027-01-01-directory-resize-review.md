# 列表缩窗的原生对照与 PR #95 送审

- 日期：2027-01-01
- 作者 / Agent：Codex
- 分支：送审 `codex/fix-directory-resize`，本记录随本地 `codex/fix-android-window-resize` 留存
- 当前 HEAD：`4f67ee2aabc1627fa00146655f45b7211fcab519`（本记录之前）
- 相关 commit：送审 `2efdf5f2b9928a1cd7de78a77060fe3db50db6ca`，合并候选 `cba544be4c27f9cfa8f7503872dc57a19ea634ca`
- 相关 tag / release：已发版的 v0.5.2 仅作对照
- 状态：`validated`（下述自动化范围）

## 工作摘要

[PR #95](https://github.com/Develata/RSS-Reader/pull/95) 已于当天晚间合入主线。送审时在系统 WKWebView 和 Android 宿主上实测了[列表缩窗与 Android 采集器修订](./2026-12-31-directory-resize-android.md)。另发现改变窗口短边会触发 Android Activity 重建，已[单独复现并本地修复](./2027-01-01-android-window-resize.md)。后者不在 PR 内。

## 影响范围

文章列表 CSS、正式 Web 的布局回归、Android 主进程退出证据。未修改用户资料、权限、版本或发布件。

## 关键变更

- `435abddb` 在窄屏立即释放旧目录列与间距，保留主题明确指定的侧栏。测试 `e98bac39` 区分相邻控件的小数边界和真正重叠。
- `224ee696` 同时匹配进程名和 PID，避免历史 WebView 沙箱记录使退出采集提前结束。保留同名同 PID 的多条主进程记录供复核。
- 合并候选的父提交依次为 `main@bb265c45c90cd59cec229fb7dd0f5af4ae4b55da` 和送审 HEAD。两份候选的 Git tree 均为 `6255218f2bb19d826c18083aee145f8407a0c93f`。按提交分别计数，见[回执摘要和校验值](../testing/evidence/2027-01-01-directory-resize-review.json)。

## 验证与验收

### 本地送审提交

- Rust 1.101.0，`cargo fmt --all --check`、`cargo clippy --workspace --all-targets --locked -- -D warnings`、`cargo test --workspace --locked` 均通过。工作区 1518 项通过、14 项忽略，排除一次嵌套进程单测重复计数。各 crate 独立测试及 Clippy、分层边界、CLI 等 23 组，Android 与 wasm 21 组，工具和发布脚本 22 组均通过。
- 正式 Web 同源服务器使用隔离库，运行 `bash scripts/run_server_web_regression.sh` 的回归、主题、长验收和订阅场景，以及 `bash scripts/run_ui_workflows.sh workspace`。由 `scripts/check_ui_feedback_matrix.py` 判分。Node 22 和 24 各得 Web 40/40、Pages 1/1、Android 11/11。Linux 在 Xvfb 与 WebKitGTK 运行实际原生应用 2/2。
- `python3 scripts/summarize_ui_matrix.py --commit <送审提交> --evidence <本地回执> --pages <同提交的 Pages 目录> --output <输出>` 重判 54/60。macOS 应用已启动，`scripts/test_macos_ui_workflows.py` 调整窗口时因屏幕锁定中断。Windows 主机不可达。两端共 6 项在本地缺证。
- 保留失败记录。Linux 首轮容器内构建目录与测试入口错位，映射到预期目录后复跑。Node 22 首次 Pages 测试读取了不同的 RSS 快照，改用构建时的同一快照后通过。

### 缩窗时刻与稳定布局

macOS 27.3 的系统 WKWebView 使用独立窗口加载正式 Web。隔离数据 50 张文章卡片、根字号 20 px。从 1200 px 出发，捕获窗口尺寸变化回调内的几何，再等页面报告新的目录模式后复测。此项测量独立于 macOS 原生应用矩阵。

| 宽度（CSS px） | v0.5.2 首次回调 | 送审提交首次回调 |
| --- | --- | --- |
| 390 | 旧目录占 208，工具栏溢出 30 | 预留 0，溢出 0 |
| 320 | 旧目录占 208，工具栏溢出 100 | 预留 0，溢出 0 |
| 1000、720 | 旧目录占 208 | 预留 0，溢出 0 |

稳定后两版窄屏均为抽屉。送审提交恢复至 1001 和 1200 px 后侧栏均可重现。Android 15 的原生宿主在系统 WebView 124.0.6367.219 上固定短边 300，连续 8 次缩放保持页面身份，窄屏未残留空列。改变短边的行为见[单独对照](./2027-01-01-android-window-resize.md)。

### 远端合并候选

[CI 53106083396](https://github.com/Develata/RSS-Reader/actions/runs/53106083396) 首轮 19/19 通过。[Pages 53106083349](https://github.com/Develata/RSS-Reader/actions/runs/53106083349) 构建及冒烟通过，PR 按工作流跳过部署。逐个核对 7 份压缩包的 GitHub 摘要、来源工作流、分支 HEAD，并核对六端回执的实际构建 SHA。

1. 解压后以 `GITHUB_RUN_ID=53106083396` 运行 `python3 scripts/summarize_ui_matrix.py --ci --commit <合并候选> --evidence <解压目录> --output <本地重判>`，结果为 59/59，和远端 `ci-matrix.json` 逐字节相同。
2. 将 `--ci` 改为 `--pages <同提交的 Pages 目录>`，核对 Pages 回执的 run ID，原始证据重判 60/60。正式 Web 40、Pages 1、macOS 2、Linux 2、Windows 4、Android 模拟器 11。首启 OCR 单独识别到一个标题和空库提示。
3. macOS 26.7.3 原生应用缩至 720 × 800 后，目录打开、关闭和焦点归还均通过，主题持久化有独立读回。Windows 返回与阅读覆盖 1280 和 390 CSS px，文件面板另验。桌面矩阵不测每一帧的尺寸。

### Android 专项

用 `python3 scripts/android_search_timing.py <阅读回执> --nonempty --ime-log <同轮日志>` 重算非空搜索，另去掉 `--nonempty` 判空查询。送审提交两轮本地模拟器共 4 次点按均成功。两次非空查询先回焦，12.9 / 16.2 ms 后移层，再过 49.2 / 34.3 ms 按下，届时视口已恢复。两轮共 8 个退出 PID 均为 `EXIT_SELF 0`，延迟复查无崩溃记录。

合并候选的远端 Android API 35 模拟器空、非空查询各成功 1 次。非空回焦至移层 96.9 ms，移层至按下 520 ms，视口已恢复。严格窗口在送审提交为 0/2，在合并候选为 0/1。远端 4 个退出 PID 均为 `EXIT_SELF 0`，保留日志未见崩溃信号。

### 手工验收

H01–H06 均未执行。本轮无新增小米真机回执。上次真机 8 次非空搜索记录和本地 Android 后续修复的回执均未并入 PR 矩阵。

## 结果

晚间最终审阅核对了 11 个文件的完整差异和远端检查，无未解决的审阅意见。重新解压并按上述命令重判，60/60 的结果与首次重判逐字节一致。`node --test scripts/browser/android_task_state.test.cjs` 27 项及 `python3 scripts/test_ui_feedback_matrix.py` 62 项复跑通过。

经授权转 Ready 后锁定送审 HEAD 合并，实际主线为 [`afa17d817cbfcfa3f325652ffc6d2b0f097bd90c`](https://github.com/Develata/RSS-Reader/commit/afa17d817cbfcfa3f325652ffc6d2b0f097bd90c)，双亲和文件树与合并候选一致。上表记录的 60/60 只归属于 `cba544be`。未打标签。后续 Android 打包修复 `885c70c7` 单独通过本地模拟器 11/11。

### 合并后的主线复验

`afa17d817cbfcfa3f325652ffc6d2b0f097bd90c` 的[主线 CI](https://github.com/Develata/RSS-Reader/actions/runs/53141254822) 最终 19/19。首轮 [Windows 发布工具](https://github.com/Develata/RSS-Reader/actions/runs/53141254822/job/164559396078) 超过 10 分钟限制。GitHub 返回超时注解，原任务日志下载返回 404。该轮原生 Windows 界面已通过，汇总任务的重判为 59/59，最终因依赖任务取消而失败。仅重试超时任务及其下游汇总，Windows 用时 158 秒通过。未改代码、超时上限或判分规则。缺少首轮日志，尚不能确定超时原因。

- [Pages](https://github.com/Develata/RSS-Reader/actions/runs/53141254785) 构建和部署通过，[Docker](https://github.com/Develata/RSS-Reader/actions/runs/53141254850) 通过。从线上获取 [index.html](https://develata.me/RSS-Reader/index.html) 和同次部署的 Wasm，均返回 200，SHA-256 分别与构建回执相同。
- 按上文方法重新下载并重判主线原始材料。首轮和重试的 `ci-matrix.json` 均与本地重判逐字节一致。加入同提交的 Pages 后均为 60/60，六端 JSON 的 SHA-256 为 `6434a2d548c7097d7799664fe9d8673104445a6c8f6754d297ac0889f4ba8ce6`。
- Android 远端模拟器空、非空查询各 1 次成功。非空查询回焦后 18.7 ms 移层，再过 663.7 ms 按下，视口已恢复。四个 PID 正常退出。主线证据在原检出 `target/android-window-review-0101/main/`，首轮超时记录在 `attempt1/`。

## 风险与后续事项

- B08 需命中非空搜索、先回焦、再移层、按下时视口仍收缩，核对正文目标、可信点击和工具栏变化。保留命中与未命中的输入轨迹。
- 分开跟踪 RenderThread 的 `libhwui.so destroyFunctor+76`（0x40）和 Thread-6 的 `libwebviewchromium.so`（0x0）。本轮未捕获这两种信号，正常的配置重建退出不能解释历史崩溃。
- 合并候选变化后重验受影响项。后续单独审查 Android 打包改动，保留尚未覆盖的旧 WebView、物理折叠屏和系统分屏边界。

## 给下一位 Agent 的备注

原检出 `target/review-resize-0101/` 下的 `local-replay.json`、`wk-*/result.json`、`pr/`、`remote/` 和 `remote-replay.json` 分别存放本地重判、缩窗对照、下载件、解压材料与远端重判。摘要只用于追溯，完整重判需要原始回执。
