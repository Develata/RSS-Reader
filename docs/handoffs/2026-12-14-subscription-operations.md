# 共享逻辑第 6 项 · 订阅发现、编辑与刷新

- 日期：2026-12-14
- 作者 / Agent：Codex
- 分支：`codex/subscription-operations`
- 当前 HEAD（验收候选）：`4618fd5c1d46dc4b01ce1e3bd02501fc1564902b`
- 相关 commit：`631b5c32` 文稿，`515c302a` 正式 Web 回归，`4618fd5c` 共享规则及现有宿主接入
- 相关 tag / release：无
- 状态：`validated`（本地范围）

## 工作摘要

从[第 5 项](./2026-12-14-reading-input.md)的交接提交 `99669776b258a16214e98df0a1acdb1792602364` 继续，保留前一分支。第 6 项先交付订阅发现、编辑、刷新操作的准入和回执归属。现有 Dioxus 应用和独立 Rust 程序使用同一份规则。删除确认、配置导入确认和 OPML 交互还在页面，待与草稿 #85 的确认流程对齐。

[实测记录](../testing/evidence/2026-12-14-subscription-operations.json)保存代码身份、二进制摘要、基线对照、独立调用、原生读回、正式 Web 和临时组合结果。交接提交只含文档和记录。

## 影响范围

- [共享入口](../../crates/rssr-presentation/src/subscriptions.rs)、[公开接口用例](../../crates/rssr-presentation/tests/subscriptions.rs)、[订阅页](../../crates/rssr-app/src/pages/feeds_page/session.rs)、[命令映射](../../crates/rssr-presentation/src/commands/request_policy.rs)与[订阅独立编译](../../crates/rssr-app/tests/feeds_rules.rs)。适用于正式 Web 和原生宿主。
- [清单第 6 项](../design/native-shared-logic-inventory.md)、[宿主分工](../design/native-ui-preparation.md)、[命令约定](../design/frontend-command-reference.md)与[小视口验收](../../scripts/browser/rssr_small_viewport_assertions.mjs)同步。界面、交互入口、后端契约、依赖、数据库及工作流均未变。

## 关键变更

- `Discovery<C>` 保留原候选类型。提交期间拒绝重复添加，旧发现不能覆盖改写后的地址。选择时取走有效候选及发现页地址，越界不消费候选。已落库但首次刷新失败仍按添加成功处理。
- `FeedEditState` 校验发起来源、编辑代次和详情中的来源 ID。保存中拒绝重复提交、修改和关闭。失败保留草稿，重试沿用编辑代次。空白编辑地址以及删除执行中的同一行，在实际派发时也执行按钮的限制。
- `Request::delivery` 先判定原页面是否仍在，再按需读取快照代次或添加编号。过期批次连同无编号的提示一起丢弃。离页作业交给全局处理器，不能借用新挂载页的计数器。异步任务、工作区写锁、刷新全部的去重、重读和通知仍由宿主执行。
- `RefreshSummary` 分开记录尝试与成功，按钮和卡片共用本地时间文案。`RefreshFeedback` 只清除版本及原文均匹配的消息，普通提示等待 3 秒，错误或未知结果等待 6 秒。
- 每次渲染用 `Rc` 共享只读订阅快照，事件仍发到当前会话。对新旧真实 facade 使用空会话替身，各构造 100 行并同时持有原对象和 400 个克隆。按 `feeds().as_ptr()` 去重，列表由 401 份降至 1 份。未测整页用时或进程内存。

## 验证与验收

### 基线与共享规则

1. 迁移前用 `cargo test --locked -p rssr-app --bin rssr-app -- feeds_page runtime::feeds characterization` 和 `python3 scripts/check_rule_boundary.py feeds --target-dir target`，分别通过 54、37 项。先提交设计，再用新增的 Web 断言检查旧产品，最后改 Rust。基线应用及同源 Web 复用 `9bb90c5915f13d1e58049ad29dec3a4540cef6a2` 的固定产物，核对了与 `99669776` 的产品路径零差异和留存哈希。下列基线交互均在本轮重跑。
2. 新增用例先暴露空白地址绕过禁用按钮、待删除行仍可派发编辑或刷新。另用错配的详情 ID 复现仅比对外层请求的漏洞。修正后三例通过。会话测试另查过期添加不能发布同批消息，以及原页卸载后同来源、同代次的旧保存只通知全局。
3. 候选用相同过滤条件通过 44 项，另加 `runtime::failure_classes runtime::reread` 共 56 项。原应用筛选范围移出 14 项，新增 4 项。独立订阅边界通过 35 项，`cargo test --locked -p rssr-presentation` 默认特性通过 92 项。原命令轨迹未改，各口径有重叠。
4. 独立 Cargo 根目录只直接依赖 `rssr-presentation`。`cargo run --offline --locked` 通过 7 组，`cargo clippy --offline --locked --all-targets -- -D warnings` 通过。`cargo tree --offline --locked -e normal` 无 Dioxus、应用、infra、SQLite、Tokio。该独立程序的时间样例仅覆盖从未刷新，其余组合另测。
5. 编译两个提交的实际 reducer，分别枚举 11 类发现操作、13 类编辑和刷新操作的长度 1–5 前缀。对照命令、草稿、候选、在途编号、编辑详情、忙态、错误、状态及重载次数，共 177,155 和 402,233 次。另将尝试与成功时间各取缺失或四个时刻，配三种错误值，比较 75 组状态和完整文案。差异均为零。网格不含上面的三种刻意收紧条件，也不模拟异步调度。

### 本地 CI 与正式 Web

- macOS arm64 使用 `cargo fmt --all --check`、`cargo clippy --workspace --all-targets --locked -- -D warnings` 和 `cargo test --workspace --locked --no-fail-fast`。测试临时目录在独立 APFS 卷，1,414 通过，6 忽略，卷已卸载。`python3 scripts/check_rule_boundary.py entries entries_state feeds settings reader --target-dir target` 五组 180 通过，1 忽略。已有 `getrandom` 未使用与 `block 0.1.6` 未来兼容性警告。
- `bash scripts/run_ci_local_container.sh --no-host-network --cmd …` 在 Linux 容器逐包运行 Clippy 和测试，八包及 deb 准备检查通过。Node 24 测试 17 项、actionlint 1.7.12、构建标识、打包及 release-ui 验收 27 项通过。Wasm 四种 Clippy 组合、正式版排除 SQLite、Pages 保留 SQLite、`scripts/run_wasm_contract_harness.sh` 的 14 组 116 项通过。Pages 载入两个源六篇文章，重载复位。
- `dx bundle --platform web --package rssr-app --release --locked` 搭配 release 版 rssr-web。核对了入口实际引用的 Wasm 和服务器内的构建标识。基线为 `dev-9bb90c5915f1`，候选为 `dev-4618fd5c1d46`。`bash scripts/run_server_web_regression.sh --release --suite feed-smoke` 原脚本基线 3 项，新脚本基线及候选各 6 项。挂起发现后改写输入并再次提交，只有首次请求到达，旧候选没有出现。重新发现并选择第二项，独立读取 `/api/v1/feeds`，只有原订阅和选中的 reviews，news 抓取为零。刷新失败时卡片、按钮标题和服务器均保留上次成功时间。
- `node scripts/browser/rssr_workspace_acceptance.cjs` 基线和候选各 23 项，包括编辑、改址和编辑时重开。该脚本记录在 `run.log`，基线外层脚本随后误读不存在的 JSON，已按逐项输出复核。候选共跑 10 组 Playwright 专项。`bash scripts/run_server_web_regression.sh --release` 默认 419 项，Amethyst 198 项，主题矩阵 3 项。`--suite acceptance --long` 通过 30 场景、142 检查，含旧添加结束不解锁新表单、离页后的旧发现只给全局提示。

### 原生验收与人工边界

- macOS 27.2.1 arm64 使用真实 debug 应用，逐次独立 HOME 和资料库，核对 PID、二进制和打开的唯一 `library.sqlite3`。基线尝试直接设置和输入名称，均未读到新值，未计通过。改用预置别名“来源甲”点击“使用原名”，取消后重开仍保留别名，再恢复并保存，重开显示 Alpha。只读 SQLite 核对别名清空且 URL 不变。
- 本机回环夹具先返回有效 RSS，再返回无法解析的内容。单来源两次手动刷新各发出一次抓取。第二次显示最近尝试、最近成功及失败，独立读回成功时间不变、尝试时间前进。基线、候选和候选重新构建版各在新资料库通过。原生新地址输入、候选选择及真实键盘输入未验。
- Android 通过 `cargo check --locked -p rssr-app -p rssr-cli --target aarch64-linux-android` 和 `dx bundle --platform android`，API 34、NDK 27.3、JDK 21，测试包版本 9.87.65。`adb devices -l` 无设备。Windows、Linux 图形宿主、Android 和 iOS 原生交互未验。#85 人工 H01–H06 未执行，本轮 Android 正文触摸新增尝试为 0，根因仍未知。

## 结果

本地候选通过上述范围。未推送、合并、转 Ready、发布或改动仓库设置。主检出保留原有交接改动和 `.codegraph/`。原 #85 检出仍在 `f346f4f8`，没有用它替代远端 PR HEAD。

## 风险与后续事项

- 远端 `main` 为 `9cb28cc3e192769e950a8b9516ff87fe902bd7ec`。[#85](https://github.com/Develata/RSS-Reader/pull/85) 仍为 Draft，HEAD `e605263ef1a8f17f1ee10b7fb02551263d3d4cc7`，GitHub 合并候选 `7c2dc3498ca41c8043ca9bcf7e69b0529253cd9d`。本批与其重叠 9 个文件。`git merge-tree --write-tree 4618fd5c e605263e` 仅订阅页 `reducer.rs` 发生文本冲突。
- 独立临时索引保留共享发现的准入、选中和取消，沿用 #85 的 `FeedPrompt::Discovery` 显示与定向撤销、配置导入占位及双方测试。临时树 `c363443b368f705dae1751d7649e7ecb28d1cc08` 通过订阅边界 37、应用筛选 46、正式 Web 订阅 6、工作区 23、阅读器 16 项。该树只做本地预览。实际集成要按双方最新提交重验。
- 组合预览曾与候选共用 Cargo 输出目录，随后补跑误用了含 #85 两项导入检查的测试程序。排除该轮 46、58 项及同缓存重试，移开临时归档源码后重新构建，核对编译路径、依赖文件中的 `CARGO_MANIFEST_DIR` 和测试名称，采用 44、56、35 项结果。此前工作区全量测试使用独立测试文件，核对无 #85 专属用例。后续不同源码树分别指定 `CARGO_TARGET_DIR`。
- 编辑代次区分打开次数，保存重试沿用代次。宿主应对每次已受理的提交只交付一次回执。详情 ID 错配会被忽略，若无后续有效回执，可关闭并重新打开。删除和导入确认尚未抽取，建议下一批先固定 #85 的确认提示与配置导入回执，再继续第 6 项。

## 给下一位 Agent 的备注

先看[订阅规则](../../crates/rssr-presentation/src/subscriptions.rs)和[实测记录](../testing/evidence/2026-12-14-subscription-operations.json)。本机原始证据根目录为本工作树的 `target/subscription-operations-20261214/`。对照程序见 `compare-extra.rs` 和 `extra.py`，独立客户端在 `client/`。正式 Web 见 `ci/serial/`、`ci/workspace/`，原生快照与读回见 `{baseline,candidate,rebuild}/exercise/`，组合解法见 `ci/preview-resolution.patch` 和 `ci/preview-reducer.rs`。这些临时文件未提交。
