# v0.5.0 整合与阅读目录回执复验

- 日期：2026-12-28
- 作者 / Agent：Codex
- 分支：`codex/integration-v0.5.0`
- 当前 HEAD：`493d1cea4a3d387a0566aa38fa8538c19603ce16`（文档提交前），本机产品构建 `2883fcc43bd95a0985e7b56995c243258b8ea537`
- 相关 commit：`d830a262`、`f9349703`、`2883fcc4`、`37efbcb7`、`493d1cea`
- 相关 tag / release：`v0.4.0` 保持原位，`v0.5.0` 仅为候选
- 状态：`draft`（记录推送前的本机结果，合并结论以 GitHub 上对应提交的检查为准）

## 工作摘要

以 `main@e35ff32c953e11bbbbb95047bb2255306e14a5a1` 为基线，在单独工作树保留三条支线的提交关系。按需阅读目录、列表与刷新优化和 Android 诊断首次组合验收。旧工作树的结果没有计入本轮。

## 影响范围与关键变更

- `8fdfedd7` 的输入保护、页面语义及按需目录与 `706978ae` 的虚拟行查找、刷新失败名称和测试初始化合入 `d830a262`。沿用默认布局。阅读目录只在显式启用时加载。
- `36091849`（含 `9369937d`）合入 `f9349703`。合并冲突限定在两份测试。保留关闭早期点按和延迟 click 验证，以及模拟器准备、退出和恢复用例。
- `2883fcc4` 同步工作区版本、锁文件和[候选说明](../releases/v0.5.0.md)。该提交的树是 `1324a7429a91cdbd5e2f3f4264aa2622154b8497`。后续只改测试、判分和文稿，未改应用或平台构建输入。
- Web 首轮失败均保留在本机原始回执中。首次目录响应被拦截时，筛选保存可能刚好在离页后完成。独立复跑第 7 次出现，控制 PATCH 顺序后复现了同一读取序列。应用按资料库版本重读，第二次响应可先显示。`lateDirectory` 现在先等待保存与筛选结果，再拦截旧目录，核对 72 → 70 → 72 后不再有第 71 篇。`latePreference` 另行扣住真实 PATCH 回执，确认阅读目录已显示后再放行，要求恰好一次同范围重读。R02 同时检查两条轨迹。
- Amethyst Glass 在 1280 px 收起导航时曾读到 43.999992 px。逐帧复现了悬停位移期间的浮点变化，CSS 高度和稳定后实测均为 44 px。仅等待按钮的 transform 过渡结束，沿用 44 px 下限和原交互。

## 验证与验收

### 自动化验证

- Rust 1.101.0，Dioxus CLI 0.7.9。`cargo fmt --all --check`、`cargo clippy --workspace --all-targets --locked -- -D warnings` 通过。`cargo test --workspace --locked` 首轮在 `test_backup_process` 构造大库时有三例 `padding: Interrupted`。隔离串行复跑 4/4，默认并发 `cargo test --locked -p rssr-cli` 通过，`RUST_TEST_THREADS=1 cargo test --workspace --locked` 重跑 1485 通过、8 忽略，未更改存储时限。
- 八个 crate 分别执行 Clippy 和测试通过。命令特性、Wasm 编译与 Clippy、14 组 Chrome Wasm 测试、Android arm64 check 和 Clippy、`scripts/check_rule_boundary.py`、actionlint、Linux deb 与发布验收工具自测通过。
- `python3 scripts/check_ui_feedback_matrix.py` 校验 66 条工作流。`python3 scripts/test_ui_feedback_matrix.py` 62 项、`python3 scripts/test_ui_matrix_summary.py` 7 项通过。输入时序与生命周期 Node 测试 46 项、Android 捕获与任务 Node 测试 40 项、Android Python 测试 15 项通过。
- `bash scripts/run_ui_workflows.sh web` 使用同一 release 页面、服务端和夹具。修订后两种目录顺序各连续通过 6 次，`node scripts/browser/rssr_css_shell_acceptance.cjs` 17/17。用 `bash scripts/run_server_web_regression.sh --suite regression` 重跑默认和 `--preset amethyst-glass` 两组。同一构建下其余未变场景沿用本轮回执，`scripts/check_ui_feedback_matrix.py --profile web` 按更新后的 R02 重判通过 40/40。
- `bash scripts/test_pages.sh` 检查前缀、深链、阅读、重载和禁用操作，P01 通过。`python3 scripts/test_macos_ui_workflows.py` 使用隔离 WKWebView 资料库，P03/P04 通过。Debian arm64 容器内 `xvfb-run -a dbus-run-session -- bash scripts/native_ui/run_linux.sh /tmp/acceptance`，G01/G02 通过。
- Android 15 空白 arm64 模拟器，WebView 124.0.6367.219。`scripts/native_ui/prepare_android_emulator.py` 与 `scripts/native_ui/host.py android` 完成 B01–B11 共 11/11，包含 B07 文件面板、B08 搜索后点按、退出重开与R8 构建的退出路径。隔离测试包和 R8 包的 `libmain.so` SHA-256 同为 `028104f6444a18a4e2ca89303164409e25e2eeafc3722dca464c6a2680536a26`。
- `python3 scripts/summarize_ui_matrix.py --commit 2883fcc43bd95a0985e7b56995c243258b8ea537 --evidence <evidence> --pages <evidence>/pages --output <local-five.json>` 独立重判 56 通过、4 缺失。该 SHA 标识本机产品输入，复测使用上述两条测试提交，远端须对最终树重新执行全部六端。

### 手工验收

H01–H06 均未执行。模拟器、辅助功能接口及自动按键不能替代实体设备和人工听读。B08 的真机严格时间窗与两种 SIGSEGV 继续独立跟踪，未据自动化通过判定问题消失。

## 结果、风险与后续事项

这是本机提交前的记录。Windows W01–W04 等待远端原生作业。需按同一测试提交复核 CI 和 Pages，合并后再核对主线，不能用旧 SHA 拼成 60/60。此轮不打 tag，不创建 Release。

## 给下一位 Agent 的备注

本机证据位于整合工作树 `target/integration/2883fcc4/`。`evidence/ci-web` 保留首轮，`web-corrected` 保存修订后的复跑。退役工作树时独立保存回执、交接资料和 Git bundle。仅对分支端点未移动且为合并后主线祖先的引用执行回收，保留原始检出和独有提交。
