# 共享逻辑第 6 项 · 删除确认、配置导入与 OPML

- 日期：2026-12-14
- 作者 / Agent：Codex
- 分支：`codex/subscription-exchange`
- 当前 HEAD（验收候选）：`47f22bf6170a128643430537026b94512483ffdb`
- 相关 commit：`25ea8dbf` 规则文稿，`c0a4c1d1` 正式 Web 回归，`47f22bf6` 共享规则、宿主和 Rust 用例
- 相关 tag / release：无
- 状态：`validated`（本地范围）

## 工作摘要

从[第 6 项首批](./2026-12-14-subscription-operations.md)的交接提交 `ced7c5eaecefb268a416f2adb80195e1d52f3c3d` 继续。删除和整包覆盖确认、JSON 与 OPML 的导入导出准入和回执校验已由现有应用与独立 Rust 程序共用。修正了确认已撤销仍提示再次点击、重复派发请求和迟到导出覆盖新输入三个可复现问题。

[实测记录](../testing/evidence/2026-12-14-subscription-exchange.json)包含固定 SHA、产物摘要、对照结果与测试范围。原始日志、截图和临时验证程序保留在本工作树的 `target/subscription-exchange-20261214/`，下文路径省略此前缀。交接提交只含文档与实测记录。

## 影响范围

- [共享模块](../../crates/rssr-presentation/src/subscriptions/exchange.rs)、[公开接口用例](../../crates/rssr-presentation/tests/subscription_exchange.rs)、[页面 reducer](../../crates/rssr-app/src/pages/feeds_page/reducer.rs)、[会话](../../crates/rssr-app/src/pages/feeds_page/session.rs)、[运行时](../../crates/rssr-presentation/src/commands/runtime/feeds.rs)及[正式 Web 回归](../../scripts/browser/subscription_exchange.cjs)。
- [共享清单](../design/native-shared-logic-inventory.md)、[宿主分工](../design/native-ui-preparation.md)、[命令约定](../design/frontend-command-reference.md)先于代码更新。沿用现有入口、布局和 #85 的导入等待文案。等待中的对应按钮禁用并带有 `aria-busy`。无后端契约、存储、依赖、工作流或发布变更。

## 关键变更

- 每次挂载各有一个 `Exchange`。删除按来源 ID 二次确认，取消也核对 ID。覆盖配置需先载入指纹，与删除共享一个待确认位置。改写输入、切换已受理的操作或显示不同指纹会撤销确认。相同指纹保留确认，撤销时只收回对应提示，保留后来的错误。
- 全部来源共用一个执行中的删除。两种格式分别限制同方向的重复提交。配置提交冻结原文和所示指纹，OPML 直接追加。收到匹配的整批结果才释放请求，包括失败和结果未知。删除或覆盖重试需要再次确认。导出途中编辑目标文本后，即使改回原值，旧正文和同批提示也不再发布。
- `Ticket` 仅在发起页面内有效。异步任务持有发起页的句柄，先检查回执归属再结束对应操作。配置导入由应用继续等待，离页后应用设置、通知并重读。删除、两种导出和 OPML 导入随页面停止等待。已发出的写入仍可能在后端完成。
- 宿主继续持有异步执行、工作区写锁、焦点、绘制及通知。后端继续负责配置指纹校验、解析与事务。运行时特征记录只删除了 4 行无归属的配置清理和 1 行删除清理，原有结果及重读行为保留。

## 验证与验收

### 基线与 Rust

1. 新增测试前先比对上一轮记录和产物摘要，`4618fd5c1d46dc4b01ce1e3bd02501fc1564902b` 到 `ced7c5ea` 产品文件无差异。基线复用固定二进制，本轮重新操作。正式 Web 的入口 Wasm 和服务器在基线和候选上分别核对为 `dev-4618fd5c1d46`、`dev-47f22bf6170a`。
2. `cargo test --locked -p rssr-app --bin rssr-app -- feeds_page runtime::feeds characterization runtime::failure_classes runtime::reread` 基线 56 项，候选 60 项。覆盖删除与导入失败、未知结果、迟到导出整批丢弃、卸载及重开后相同序号的两次配置导入。旧回执应用全局主题，未释放新请求。订阅独立边界 `python3 scripts/check_rule_boundary.py feeds --target-dir target` 从 35 项增至 43 项。
3. `cargo test --locked -p rssr-presentation` 通过 98 项。工作区外客户端仅直接依赖该库，`cargo run --locked --offline --bin subscription-exchange-client` 通过 6 组。普通依赖树无 Dioxus、应用、存储或异步运行时。临时 `client/src/bin/audit.rs` 用每类操作的在途记录、历史请求和文本版本独立对照。固定种子 0x20261214，2,048 组各 256 步，覆盖 55,912 次旧回执重放和 14,959 次编辑后失效的导出，无不一致。有限样本不代表穷举。

### 正式 Web

采用 release 版 `rssr-web`、独立 SQLite 夹具及 `dx bundle --platform web --package rssr-app --release --locked`。Chrome 158、Node 22、Playwright 1.64.1。拦截只控制真实请求或回执的时机。写入后另读 `/api/v1/feeds` 和 `/api/v1/settings`。

| 操作 | 基线与候选实测 |
| --- | --- |
| 确认后改写文本 | 旧按钮复位但仍提示“再次点击”，新增回归在旧版失败。候选撤销该提示，数据不变。 |
| 延迟 JSON 与 OPML 的导入、导出，再点同一按钮并输入新草稿 | 旧版四个操作各发 2 次请求，两种导出均覆盖输入。候选各 1 次，四份新输入均保留。重复探针用无效导入检查失败解锁，常驻回归另验证有效配置和新增 OPML 来源。 |
| 两个标签页覆盖配置 | B 先将间隔从 1440 改为 1442。A 的旧指纹提交返回 409，保留草稿和 B 的完整快照。A 重新点击一次未写入，第二次才变为 1441。详见 `ci/conflicts2.log`。 |
| 等待 OPML 时开始删除确认 | 释放导入回执，来源 6 → 7，文章仍为 72。新指纹使删除回到初始状态，页面要求重新确认，再点一次没有 DELETE。 |
| 先让服务器完成操作，再离页重开、填入新内容并启动覆盖确认，最后放回旧响应 | 配置导入已从 1440 写到 1441，旧结果只在全局提示。另四项均无全局作业通知，新页的输入和确认保持原样。删除后来源 6 → 5、文章 72 → 60。OPML 另起一库后来源 6 → 7、文章保持 72。详见 `ci/return2.log` 与 `ci/local-return.log`。 |

`node scripts/browser/rssr_workspace_acceptance.cjs` 基线 23、候选 24 条 PASS，均含末尾无页面错误检查。新增场景另在 390 × 880 通过。候选运行 #85 的发现、拒绝、删除、配置等待、JSON 和 OPML 失败恢复共 6 项通过。

### 原生验收与人工边界

- macOS 27.2.1 arm64 启动两版真实 `rssr-app` 调试宿主，分别使用隔离 HOME、回环 RSS 与独立 SQLite。核对进程、二进制摘要和打开的库。按窗口语义操作按钮和读取反馈，以只读 SQLite 交叉检查。
- 取消 Bravo 删除未写入。导出 JSON，第一次点击导入后改做 OPML 导出，覆盖确认失效。删除 Bravo、OPML 恢复、删除 Charlie、JSON 二次确认恢复。两版的活动来源依次为 6、5、6、5、6，文章数为 73、61、61、49、49。删除后对应行 `is_deleted=1`、文章为 0。导入只恢复来源。见 `{baseline,candidate}/active/results.json`。
- Android 完成 aarch64 检查、API 34 打包和 arm64 调试 APK 内容核验，测试包版本 9.87.65。`adb devices -l` 无设备。Windows、Linux 图形宿主、Android 和 iOS 实机交互未测。未用上述自动化替代 #85 的 H01–H06 或触摸复现。

### 本地 CI

- `cargo fmt --all --check`、`cargo clippy --workspace --all-targets --locked -- -D warnings` 通过。macOS 临时 APFS 上运行 `cargo test --workspace --locked --no-fail-fast` 通过 1,431 项，忽略 6 项，已卸载测试卷。五组独立规则检查通过 188 项，忽略 1 项。保留已有的未使用工作区依赖 getrandom 与 block 0.1.6 未来兼容提示。
- Linux 隔离容器运行八包 Clippy、测试与 deb 准备检查通过。Node 24 工具测试 17 项、actionlint 1.7.12、包和构建标识检查、release-ui 验收 27 项通过。Wasm 四组 Clippy 与 SQLite 依赖边界通过。浏览器执行 `scripts/run_wasm_contract_harness.sh` 共 14 组 116 项通过。Pages 测试载入 2 个源 6 篇文章，重载复位通过。
- `bash scripts/run_server_web_regression.sh --release` 默认、Amethyst Glass、主题矩阵、feed-smoke 分别 419、198、3、6 项通过，`--suite acceptance --long` 30 路径 142 项检查通过。10 组浏览器回归均有通过记录，含候选阅读器宿主 8 项。

### #85 组合与重试

- 主线 `9cb28cc3e192769e950a8b9516ff87fe902bd7ec`，草稿 [#85](https://github.com/Develata/RSS-Reader/pull/85) 仍开放，远端头 `e605263ef1a8f17f1ee10b7fb02551263d3d4cc7`，GitHub 合并候选 `7c2dc3498ca41c8043ca9bcf7e69b0529253cd9d`。本批与草稿重叠 13 个文件，整条本地分支与草稿试合有 11 处文件冲突。用临时索引和归档保留共享实现、草稿等待反馈与两边的验收用例。没有合并或改写任一分支。
- 组合树 `c0eca79bfbed30c8ae56d057b50a57f0f6846c5b` 的 Web 构建 `preview-c0eca79bfbed` 通过草稿订阅场景 6 项、feed-smoke 6 项、工作区 24 条 PASS 与阅读器宿主 16 项。首次临时适配将旧错误断言放到再次提交后，此时状态已为“正在导入配置包…”，应用用例 59 过 1 失败。仅在原生测试模块 `failure_classes.rs` 将该断言移回重试之前，测试树 `ce18a3e62fc382f116b309efbb23d7f5e0d2160c` 通过独立边界 43 项、应用 60 项。可核对 `ci/preview-resolution-fixed.patch`。两次试合只在本地临时目录进行。
- 首次目录边界运行在导航期间保存页面时报错，未能确定原始触发条件。保留失败日志并从该组原样续跑，11 项通过。早期探针端口并用及一次重新装库超时，后来分配独立端口或错峰并延长临时探针导航等待。配置夹具的归档月数为 0 时收到 400，按正式测试使用 120 个月后复测。双页检查最初错误地与 B 写入之前的指纹比较，改为核对 B 写入后的全部快照。原生首轮误按物理删行检查超时，改查活动来源和删除标记。未把这些初次失败计为通过。
- 目录翻页夹具刷新超时，保留 `ci/workspace-tail/` 日志及前面已过项目。从翻页开始原样重跑，翻页、原生准备和传输三组通过，见 `ci/workspace-rest/`。迁移过程中编辑成功多增了一次状态版本，互斥确认测试也误把切换后的状态断言为空。恢复原版本语义并按互斥枚举修正断言后，应用和独立边界全部通过。

## 结果

本地候选可交接。去重按同一挂载页和在途操作生效，未引入跨标签页、跨进程或服务端幂等协议。证据提交不改产品。没有推送、发版、合并或调整 PR 状态。

## 风险与后续事项

- #85 后续整合应按当时两个头重新处理冲突，避免重新引入无归属的布尔清理。临时组合的结果不能替代真实合并候选和对应 CI。
- 新宿主务必按原页面分发，不能把旧凭据交给新建的 `Exchange`。离页后不可把停止等待当作写入回滚。若需跨设备排重，要另行讨论后端契约。

## 给下一位 Agent 的备注

先读[清单第 6 项](../design/native-shared-logic-inventory.md)和[公开接口测试](../../crates/rssr-presentation/tests/subscription_exchange.rs)，再检查 `session.rs` 的挂载判断与整批交付。主检出保留原有交接修改和 `.codegraph/`。#85 本地工作树仍指向 `f346f4f8`，核对和试合使用远端头。#85 工作树和上一分支 `codex/subscription-operations` 均保留。当前工作树为 `/Users/develata/.codex/worktrees/reader-body-status/RSS-Reader`。
