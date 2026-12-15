# 文章分组与目录的独立验证

- 日期　2026-12-03（GitHub 运行的 UTC 日期）
- 作者　Codex
- 分支　`codex/native-rule-priorities`，主检出目录
- 验证基线　`dabeefde`；远端 `main` 为 `ac553f6f`
- 实现提交　`14cf9e3a`。本记录单独提交。
- 状态　`validated`（已有候选的托管检查、分组实现的本地 CI 与 macOS 实机验收）

## 工作摘要

先在同一个已提交的候选上验证已有的多端改动，再把文章列表的生产分组、目录和页码投影加入现有独立 Rust 验收。最初的交付点 `d87043a3` 之后有五个验收工具、CI 与文档提交，送检前分支共领先主线 21 个提交。[PR #78](https://github.com/Develata/RSS-Reader/pull/78)

## 影响范围与关键变更

- `entries_state_rules` 按生产模块层次直接编译实际列表状态、分组、分页和 presenter。完整目录与当前页取自同一个输入，原有跨页顺序、订阅身份和跳转目标测试也在独立环境中执行。[独立入口](../../crates/rssr-app/tests/entries_state_rules.rs)
- 日期标签的函数体原样移入 `datetime/date.rs`，原调用路径继续导出它。正文时间、宿主时区换算、入库时间、卡片和目录仍沿用既有实现。[日期格式](../../crates/rssr-presentation/src/datetime.rs) · [设计约定](../design/native-ui-preparation.md#文章列表的勾选筛选与分页)
- 新回归使用 UTC+08:00 下从二月最后一秒到三月第一秒的相邻文章。两篇在 UTC 中属于同一天。用真实卡片引用解析文章，逐页核对日期文本、目录日期和跳转页码，再核对按来源浏览时的月份与页码。[生产投影及回归](../../crates/rssr-app/src/pages/entries_page/presenter.rs)

## 验证与验收

下列本机证据相对于 `target/entries-grouping-dabeefde/`。macOS 验收由系统辅助功能向实际 Dioxus/WKWebView 窗口派发操作，SQLite 从独立的测试资料库只读核对。

| 对象 | 执行与结果 |
| --- | --- |
| 已有候选 | `dabeefde` 在 PR 的 15 个 CI 作业全部通过，包含 Windows 发布工具。Pages 构建通过，部署按 PR 条件跳过。两次运行的 `headSha` 均经核对。[CI](https://github.com/Develata/RSS-Reader/actions/runs/47156418229) · [Pages](https://github.com/Develata/RSS-Reader/actions/runs/47156418197) |
| 来源筛选与重启 | 用 Dioxus CLI 0.7.9 构建 macOS 应用。在各自全新的资料库中，`dabeefde` 和 `14cf9e3a` 均从 72 篇选出 Alpha 的 12 篇。确认删除后全局列表为 0，Bravo 单订阅为 12，返回全局仍为 0。清除后有 60 篇，正常关窗并从同一应用包重新启动后仍有 60 篇。逐次读取 `app_state_v2` 验证筛选先保留删除来源的 URL，清除后为空。进程号、包内二进制哈希和实际打开的 SQLite 路径见 `macos-before/` 与 `macos-after/`。 |
| macOS 分组与目录 | 另一份隔离资料库有 72 篇、每页 8 篇，两个订阅同名。文章分布在本地月末午夜两侧。用真实窗口从第一页翻到第二页，再用目录定位文章 43 到第四页，第五页同时展示两个日期，切为来源分组后两个同名目录项各含 12 篇。改前与改后两次构建的卡片、目录和标题序列完全相同。每个窗口等待滚动与系统滚动条显示稳定后，五对 2560 × 1864 全窗口截图的解码像素完全相同。见 `group-steady-before/`、`group-steady-after/` 与 `group-steady-images.json`。 |
| 分组独立编译 | `python3 scripts/check_rule_boundary.py entries_state --target-dir <新目录>` 通过 72 项，手工性能测量按标记忽略。70 个依赖中无 Dioxus、web-sys、Wry、Tao 或宿主时区库。显式链接仍为 `rssr_api`、`rssr_domain`、`time`。应用目标内原有相关用例为 23 项通过，加入午夜回归后为 24 项通过。见 `rules/entries_state-rule-boundary.json` 与 `app-grouping.log`。 |
| 三项回归的判别能力 | 在三个独立源码副本分别让目录只读当前页、让同名来源共享身份、让共用日期标签使用 UTC。对应的原有跨页用例、原有来源身份用例和新增午夜用例各自按预期失败。见 `negative/result.json`。 |
| Rust 与构建检查 | `cargo fmt --all --check`、`cargo clippy --workspace --all-targets --locked -- -D warnings`、`cargo test --workspace --locked` 与 `actionlint` 全部通过。Ubuntu 24.04 arm64 跑完七个 crate，四种 Web 构建配置通过 Clippy，14 组 WASM 合约在真实 Chrome 中共通过 115 项。见 `workspace-clippy.log`、`workspace-test.log` 与 `ci/logs/`。 |
| 正式 Web | 默认主题通过 412 项，紫晶主题通过 197 项，主题矩阵与订阅冒烟各通过 3 项。阅读工作区的 10 组脚本全部通过，其中目录页序通过 26 项。服务器验收 `bash scripts/run_server_web_regression.sh --release --suite acceptance --long` 通过 30 个场景、142 项断言，含退避、慢请求离页、后台标签页 3 个长场景。见 `ci/artifacts/reading-confirmed/`、`ci/artifacts/server-acceptance-confirmed/`。 |
| Pages 与打包 | 从空导出目录构建正式 Web 和 Pages，核对正式 Web 的 HTML、JS、WASM 与服务器构建标识。Pages 在仓库子路径使用新快照通过浏览器验收。Android arm64 应用和 CLI 编译通过，实际 Debug APK 通过架构、版本和资源检查。Ubuntu Debian 包与发布工具检查通过。汇总与产物哈希见 `ci/local-results.json`。 |

## 状态与范围

这批使用既有页面、控件、布局、CSS 和事件入口。分组投影在测试模块之前的源码与基线逐字节一致。筛选往返另取五对即时截图，其中四对像素相同，返回空列表的一对有两个像素的蓝色通道相差 1，界面文本、选中状态及 SQLite 值一致。桌面结果来自 macOS arm64，Android 运行打包验收，Windows 运行发布工具验收。用户的本地 SQLite 资料库和 Penpot 均未参与操作。PR 的最终检查与合并状态以 [PR #78 的检查记录](https://github.com/Develata/RSS-Reader/pull/78/checks) 为准。
