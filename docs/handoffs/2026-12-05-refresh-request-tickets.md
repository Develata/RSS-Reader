# 浏览偏好与自动同步保护合并、刷新候选与已签发请求拆分

- 日期：2026-12-05（Asia/Singapore）
- 作者：Codex
- 分支：`codex/refresh-request-tickets`
- 基线：`e3aa82db`，PR #79 合并后的远端 `main`
- 相关提交：设计契约 `668905cd`，实现与回归 `6444e04e`
- 相关 tag / release：无
- 状态：`validated`，刷新批次已完成本地 CI

## 工作摘要

浏览偏好与自动同步保护已合并。其后的本地刷新改动把“这一轮需要考虑哪些订阅”和“这次响应用哪张票据提交”分成两个共享 Rust 类型，省去枚举时对每个订阅重复读取文章缓存的开销。

## PR #79 复审与合并

- 复核字段补丁的合并顺序、等待保存时的新操作、来源改址后的旧页面，以及自动配置下载在删除文章前的事务边界。定向重跑 162 项测试，包含页面会话 33 项、Web 服务 104 项、SQLite 原子性 15 项和双设备同步 10 项。
- 在正式 Web 的隔离资料库重新执行两个标签页分别保存、来源改址后旧页保存、旧页清除筛选。单独用本地 WebDAV 端点重启接收服务器，12 篇文章及抽查的正文、已读、收藏和同步基线均保留。第一次点击「下载配置」保留资料库，第二次明确确认后才执行替换。
- 远端候选 `afc4a4f8` 的 CI 和 Pages 构建通过，随后合并到 `e3aa82db`。合并提交的 CI、Pages 和 Docker 工作流也全部通过。[PR #79](https://github.com/Develata/RSS-Reader/pull/79) · [PR CI](https://github.com/Develata/RSS-Reader/actions/runs/47394197253) · [PR Pages](https://github.com/Develata/RSS-Reader/actions/runs/47394197316) · [main CI](https://github.com/Develata/RSS-Reader/actions/runs/47395784696) · [main Pages](https://github.com/Develata/RSS-Reader/actions/runs/47395784805) · [main Docker](https://github.com/Develata/RSS-Reader/actions/runs/47395784654)

## 刷新改动与影响范围

- `RefreshStorePort::list_candidates` 按原有显示名称顺序读取活跃订阅。每个候选包含 ID、代次和报告用 URL。单订阅和全量刷新都在轮到该订阅时调用 `begin_refresh`。仓储在同一写事务内核对代次、签发票据、检查本地缓存并选择校验器。[共享刷新用例](../../crates/rssr-application/src/refresh_service.rs) · [SQLite 刷新实现](../../crates/rssr-infra/src/store/refresh.rs)
- 网络适配器和响应提交只接收 `RefreshRequest`。预抓取首刷使用激活事务签发的票据，直接提交已经抓到的内容。正文发布与失败诊断各自比较序号，304 使用该请求实际发送的校验器补全响应。[订阅激活结果](../../crates/rssr-application/src/persistence_mutation.rs) · [设计契约](../design/v0.2-architecture.md)
- 原生桌面、Android、CLI 和正式 Web 服务共享文件 SQLite 实现。Pages 在私有内存 SQLite 上走同一接口。页面布局、交互、文案、HTTP 协议和资料库结构的差异均为空。Pages 演示载入器同步迁移到 `begin_refresh`。[界面命令契约](../design/frontend-command-reference.md)

## SQLite 实测

在相同的 8 个活跃订阅上，用 SQLite 语句跟踪统计 `SELECT EXISTS(SELECT 1 FROM entries WHERE feed_id = ?1)`。先测单次枚举，再清零计数并运行串行 `RefreshService::refresh_all`。使用真实内存 SQLite 和禁用网络的共享用例组合。

| 测量范围 | 合并前候选 `afc4a4f8` | 刷新实现 `6444e04e` |
| --- | ---: | ---: |
| 单次枚举 | 8 | 0 |
| 完整一轮，含该轮自己的枚举 | 16 | 8 |

前一候选与合并提交的源码树相同。测量只统计这条查询的执行次数。在两个导出的源码快照中，使用同一份探针执行 `cargo test --locked -p rssr-infra --features rusqlite/trace --test test_refresh_round_trace -- --nocapture`，分别使用对应版本的枚举入口。探针与两份原始输出均在本机 `target/batch-review/`。

## 验证与验收

- `cargo test --locked -p rssr-application --lib`、该 crate 的文档测试和 6 个 infra 刷新及订阅测试目标共 111 项通过，1 项手工计时按标记跳过。编译失败用例核对候选不能提交。真实 SQL 回归限制枚举只能读取订阅身份、活跃状态和排序列，核对失效代次不领号、跨连接的迟到发布和失败诊断、304、激活首刷以及重复提交。[刷新仓储契约](../../crates/rssr-infra/tests/test_library_refresh_contract_harness.rs) · [票据回归](../../crates/rssr-infra/tests/test_library_refresh_tickets.rs)
- macOS 执行 `cargo fmt --all --check`、`cargo clippy --workspace --all-targets --locked -- -D warnings`、`cargo test --workspace --locked` 和 5 组独立规则检查。工作区 1,376 项通过，6 项按标记忽略。Ubuntu 在本机容器内按 CI 的逐 crate 命令对 7 个模块执行 Clippy、测试和附加检查，全部通过。
- Wasm 的正式 Web、Pages 和 infra 各特性组合通过 Clippy。用锁定版本的 wasm-bindgen 在 Chrome 中执行 `scripts/run_wasm_contract_harness.sh` 的 14 组契约，共 116 项通过。正式 Web 的入口 HTML、JS、Wasm 和服务器已核对构建标识 `git-6444e04e25dc`；浏览器和服务器实际使用这套产物。
- macOS Chrome 的 `bash scripts/run_server_web_regression.sh --suite acceptance --long` 在隔离服务器上通过全部 30 个场景、142 项检查。macOS 和 Ubuntu Chrome 均完成工作区、长目录、跨页定位、Reader 和传输等 10 组回归；其中工作区再次覆盖两个页面分别保存、改址后旧页保存与清除筛选。
- 两个系统各自通过默认主题的 412 项断言、Amethyst Glass 的 197 项断言、主题矩阵的 3 项和订阅冒烟的 3 项。Ubuntu 容器首次运行 Reader 时，脚本要求的产物目录在工作区 `target/` 之下；调整本地挂载后补跑了 Reader 和传输。主题外层脚本也在固定后独立重跑了四套回归，核对了退出状态和每套的断言文件。
- Pages 按工作流重新抓取两个真实 RSS 源，并用 `scripts/test_pages.sh` 验证 6 篇文章、阅读、子路径、404 回退与重载重置。Android arm64 检查、Dioxus bundle、Gradle APK 组装和包内元数据检查通过。CI 的辅助工具、打包测试和 release-ui 命令行验收也已执行。

### 界面与文章内容对照

macOS 的默认与 Amethyst Glass 两套主题共 51 张截图，同机上一批与本批有 41 张逐像素相同。其余 10 张的尺寸一致，差异区域记录在本地 `artifacts/screenshots-comparison.json`，包括真实订阅页展示的测试端口、抓取时间和目录侧边的窄条。

有一份截图配套 HTML 的第一页显示了另一篇同发布时间的文章。夹具的两个订阅并发返回，相关列表遇到相同发布时间时按文章 ID 降序排列。用前后两套正式构建分别固定两条响应的入库顺序，在每套构建中实际点击两次刷新，逐行比较 15 篇文章的 ID、标题、正文、已读和收藏，再比较第一页卡片、页码和提示。先回来源 1 时，两个版本的第二张卡片都属于来源 2；先回来源 2 时则都属于来源 1。两轮均显示「新增 2 篇文章。」，页码均为「1 / 8」。逐次结果位于 `artifacts/controlled-refresh/`。

## 结果与验证边界

刷新代码保存在本地分支 `codex/refresh-request-tickets`。GitHub 上的 PR #79 对应浏览偏好和同步保护。测试使用隔离资料库、真实 Chrome 与正式服务器。此次没有在桌面原生窗口或手机实机上操作；本地 Windows 覆盖为 release-ui 的 `x86_64-pc-windows-msvc` 交叉 Clippy，Windows 原生运行未执行。

本地 CI 对应代码提交 `6444e04e25dcb935b784cf4ca0d00f7b457328d3`。汇总为 `target/refresh-ci-6444e04e/local-results.json`，上述 `artifacts/` 路径均相对于其所在目录。本交接与索引在验收后单独提交。
