# 浏览偏好按字段写入与自动同步的文章删除确认

| 项目 | 记录 |
| --- | --- |
| 日期与作者 | 2026-12-05，Codex |
| 分支与基线 | `codex/workspace-field-writes`，远端 `main` 为 `4fdebfca` |
| 提交顺序 | `3299f460` 先改契约，`45e38a6b` 实现偏好字段写入，`5b78f25a` 加入自动下载保护，`bcdcf8f8` 完成双标签页验收脚本 |
| 本地 CI 候选 | `bcdcf8f835909cd53689c4c8f282bd345fd54153` |
| 交付状态 | `validated`，候选已完成本地验收，本记录随本地文档提交交付 |

## 工作摘要与影响范围

此前两个页面分别保存浏览偏好时，较晚保存的页面会用自己的旧快照覆盖另一个页面的选择。订阅改址后，同样的写入还可能把已选来源改回旧地址。现在页面提交用户明确选择的字段，资料库在一个事务内读取、更新并返回实际保存的偏好。

WebDAV 自动下载按 URL 替换订阅集合。待移除订阅只要还有一篇本地文章，接收端就暂停整次替换。设置页沿用「下载配置」和「确认下载并覆盖」两个步骤。远端删去的订阅已经没有文章时，自动同步仍可完成。

这些规则覆盖桌面、Android 与正式 Web 共用的 Rust 用例和 SQLite 仓储。页面沿用原有按钮、手势、搜索、分页和提示文案。配置包仍为 v2，本批无需资料库迁移。

## 关键变更

- `EntriesWorkspacePatch` 定义五个可独立赋值的字段，以及「清除筛选」的三个赋值。不同字段可组合，同一字段按最后一次明确选择保存。页面载入、只读刷新和保存回执都不会发起新的写入。
- `AppStateRepository::update` 在写事务内返回提交结果。正式 Web 的 `PATCH /api/v1/workspace` 和原生 `LocalBackend` 使用同一用例。既有 `PUT` 整份替换接口继续返回是否发生更改。页面收到保存回执时保留仍待提交的本地选择。若回执带来其他页面改过的来源地址，页面重新读取来源与 ID 的对应关系。
- 自动同步用例要求保留文章，已确认的手动下载沿用配置替换。SQLite 在核对配置指纹之后、首次修改之前，检查这次将移除的订阅是否有文章，包含已归档文章。需要确认时记录同步结果，保留当前资料库和原同步基线。

契约见[文章列表命令](../design/frontend-command-reference.md)、[Web 接口](../design/v0.2-phase-c-plan.md)与[自动同步规则](../design/webdav-auto-sync.md)。生产入口见[共享字段规则](../../crates/rssr-domain/src/app_state.rs)、[工作区用例](../../crates/rssr-application/src/entries_workspace_service.rs)与[配置替换事务](../../crates/rssr-infra/src/store/mutations.rs)。

## 重点验收

正式 Web 页面和 `rssr-web` 均包含 `git-bcdcf8f83590`。每个场景使用独立测试资料库，两个标签页共享服务器会话。脚本检查发出的字段、资料库读回值及页面显示。[浏览器场景](../../scripts/browser/rssr_workspace_acceptance.cjs)

| 场景 | 实际观察 |
| --- | --- |
| 两页分别保存 | 一页选择「仅未读」，另一页勾选「显示已归档文章」。先后两个顺序都只发送各自字段，两项都保存成功，重载后仍选中。 |
| 来源改址后旧页面保存 | 一页筛选 Alpha，另一页在订阅编辑器改址。旧页随后只提交归档显示，资料库保留新地址，旧页当场及重载后都显示 Alpha 的 12 篇文章。 |
| 从第二页清除筛选 | 另一页已经保存已读、收藏、来源、分组和归档偏好。旧页搜索 Alpha 后翻到第二页，再点「清除筛选」。该请求一次重置已读、收藏和来源，搜索变空，回到第一页，保留来自另一页的来源分组及归档显示。 |
| WebDAV 自动下载与手动确认 | 正式服务器连到本机 HTTP 测试端点，先建立基线，再模拟远端改址并重启服务器。旧订阅的 12 篇文章全部留在接收库，核对一篇文章的正文、已读、收藏和同步基线均保留。设置页第一次点击未发出下载请求。第二次明确确认后才下载、清理旧文章及正文，建立新基线。 |

SQLite 回归还覆盖两个相邻边界。若文章在配置预览后才入库，提交时仍会暂停。若只移除空订阅，其他订阅有文章也允许完成自动同步。[事务用例](../../crates/rssr-infra/tests/test_library_persistence_atomicity.rs) · [双设备同步用例](../../crates/rssr-infra/tests/test_library_remote_sync.rs)

## 本地 CI

按候选相对 `main` 的完整差异执行 `.github/workflows/ci.yml` 与 Pages 的 PR 检查。使用 Rust 1.100.1、Dioxus CLI 0.7.9、wasm-bindgen 0.2.128、Playwright 1.64.1 和 Chrome for Testing 158.0.8127.107。正式 Web 的入口、JavaScript、Wasm、服务器和测试资料库工具的 SHA-256 都记录在本机 `target/field-ci/final/artifacts/build-identity.json`。

| 检查入口 | 候选结果 |
| --- | --- |
| `cargo fmt --all --check`、`cargo clippy --workspace --all-targets --locked -- -D warnings`、`cargo test --workspace --locked` | macOS 通过。工作区测试 1,374 项通过，6 项按原标记忽略，统计排除了时区子进程的重复输出。Ubuntu 24.04 逐个检查七个 crate 的 Clippy、测试及 doc tests，全部通过。 |
| `python3 scripts/check_rule_boundary.py entries entries_state feeds settings reader --target-dir target` | 五组规则独立编译，173 项通过，1 项按原标记忽略。依赖检查确认五组均可脱离 UI 框架运行。 |
| 四组 wasm Clippy、`bash scripts/run_wasm_contract_harness.sh` | 正式 Web、Pages 和两组 infra feature 检查通过。Chrome 中运行全部 14 个共享仓储契约套件，共 116 项通过。 |
| `dx bundle --platform web --package rssr-app --release --locked`、阅读工作区验收 | 核对页面和服务器的候选标识后运行十个阅读套件，全部通过。工作区的 21 个场景还在 Ubuntu Chrome 和本机编译的 Linux 服务器上复跑，两个环境中各标签页均无页面异常。 |
| `bash scripts/run_server_web_regression.sh --suite acceptance --long` | 正式服务器长验收 30 个场景、142 项检查通过。 |
| 正式 Web 外观与订阅回归 | macOS 与 Ubuntu 的 Chrome 各通过默认主题 412 项、紫晶主题 197 项、主题矩阵 3 项和订阅冒烟 3 项，意外控制台错误均为零。 |
| Pages 快照与 `bash scripts/test_pages.sh` | 从两个实际订阅取得 6 篇文章，发布子路径、阅读、深链接、重载重置、网络限制及隐藏文件清单均通过。 |
| Android ARM64 | 执行应用及 CLI 目标检查、Dioxus release bundle、Gradle `assembleDebug`，验证 APK 的架构、名称、图标及测试版本号。APK 的 SHA-256 为 `e411634d2b326022ef246c05654b9a29c1573a82afae50c4fcfdec6234b165a9`。 |
| 验收工具 | Node 24 的 17 项工具测试、actionlint 1.7.12、独立 Rust runner、Linux 与 macOS 安装包适配、Web 包和 build ID 检查均通过。发布验收 CLI 在 Ubuntu 与 macOS 各通过 27 个用例，Windows MSVC 目标完成交叉 Clippy。 |

最初试跑发现脚本使用的浏览器会话只允许一个标签页，并假定搜索框已展开。修正后在候选 `bcdcf8f8` 上重新构建和运行。结果汇总在本机 `target/field-ci/final/local-results.json`。同目录的 `artifacts/` 下，`reading/workspace/run.log`、`ubuntu-workspace/run.log` 和 `sync-confirm/receipt.json` 保存了逐场景结果。WebDAV 测试端点只监听本机回环地址。

## 结果与后续

刷新接口的候选与票据类型拆分留到下一批。跨设备订阅身份继续按 URL 比较，本次选择是在可能删除文章时等待用户决定。

本轮实测覆盖真实 Chrome、正式服务器和隔离 SQLite 资料库。未在 Windows 原生 runner、桌面应用窗口、手机实机或第三方 WebDAV 服务上执行交互验收。全部提交保存在本地工作树，本批无远端 PR 或发布操作。
