# 列表往返合并与文章写入、偏好队列共享

- **日期** 2026-12-06
- **分支** `codex/shared-article-writes`
- **基线** `d2f8270e`，PR #83 的主线合并提交
- **相关提交** `50d865e2` 记录设计契约，`3266cf1f` 为本地 CI 和实际窗口验收的产品提交
- **状态** `validated`，本批在本地分支交付

## 上一批复审与合并

复审核对了筛选与清除、跨页勾选、读取代次与正文返回时的位置归属。复跑 75 项 Rust 回归和 11 个正式 Web 场景，桌面和窄屏均回到离开时的卡片位置。PR 候选 `3130cc7b` 与此前完整本地 CI 的 `d0540118` 产品代码相同。16 个远端检查成功，Pages 部署按 PR 事件跳过。按候选提交合并后，主线 CI 也已通过。[PR #83](https://github.com/Develata/RSS-Reader/pull/83) · [PR CI](https://github.com/Develata/RSS-Reader/actions/runs/47546015018) · [主线 CI](https://github.com/Develata/RSS-Reader/actions/runs/47546701194)

## 影响范围与关键变更

- `rssr-presentation::article_writes` 持有当前列表正在写入的文章 ID、批量操作的阶段和代次。准入时固定所选 ID，回执依次发布、解除行占用，并按实际标记结果补读。[文章写入](../../crates/rssr-presentation/src/article_writes.rs)
- `browsing_preferences` 管理等待中的显式字段赋值、一笔写入完成后的下一笔，以及事务回执和本页未确认选择的合并。宿主为每个页面创建独立队列，在原有资料库排序锁内排空队列。来源改址和两页写入继续经既有事务处理。[偏好规则](../../crates/rssr-presentation/src/browsing_preferences.rs)
- `write_receipts` 根据原页面是否存活、写入类型和偏好队列是否排空决定回执归属。Dioxus 适配器检查原实例句柄，回到该页面的作用域发布，或按决定通知全局并重读。原生命令、Web API、SQLite schema、模板及文案沿用主线。[共享回执规则](../../crates/rssr-presentation/src/write_receipts.rs) · [宿主适配](../../crates/rssr-app/src/pages/entries_page/session.rs)
- 定向测试发现，页面存活检查用过的状态借用会跨入回执处理，原页面随后的写操作因此失败。适配器现在先释放该借用，再发布回执。离页、重新打开、未知结果和关闭应用的既有回归全部通过。

## 三项重点复验

| 场景 | 实际操作和结果 |
| --- | --- |
| 两个页面分别保存偏好 | 正式 Web 用共享账号的两个标签页分别选“仅未读”和“显示已归档文章”。两种顺序各产生两次单字段 PATCH。重新加载后两项都生效。来源改址后旧页保存、旧页清除筛选以及结果未知后继续处理已受理选择也已通过。 |
| 标记期间翻页 | 真实 Web 延迟文章 72 的写入，在第 2 页勾选文章 64 后放行。第二页的勾选保留，返回第一页可见文章 72 已读。在 macOS 实际窗口以 SQLite 写锁延迟文章 160 的标记。放锁后仍在第 2 页，文章 144 仍被勾选。 |
| 离页回执归属 | 写入仍在等待时离开并重新打开同一列表，随后放行。正式 Web 的新页面保留“共 72 篇文章。”，成功提示只进入全局。macOS 隔离库中对文章 158 重走同一路径，重新打开的列表读到了已读标记。两次 macOS 操作结束后，直接查询 SQLite 确认只有 158 和 160 两篇已读。受控未知结果另在宿主测试中验证每个已受理命令只执行一次。 |

正式 Web 在主线同源构建和本批构建上复用了同一套操作与断言。两种保存次序、翻页、重新打开共四个观察点的文章 ID、标题、勾选、已读状态、相关提示，以及六次写入的顺序和请求体逐项相同。[浏览器用例](../../scripts/browser/rssr_workspace_acceptance.cjs) · [验证摘要](../testing/evidence/2026-12-06-article-write-queues.json)

## 本地 CI 与验收

| 检查 | 结果 |
| --- | --- |
| `cargo fmt --all --check`、workspace Clippy、`cargo test --workspace --locked` | 格式、Clippy 通过，1,390 项测试通过，6 项按标记忽略。Linux 逐个检查 8 个 crate。 |
| 独立 Rust 消费者 | 五组无框架规则检查通过。工作区外 Cargo 工程只直接依赖 `rssr-domain`、`rssr-presentation`，以公开接口通过 6 项写入契约。依赖树未引入 Dioxus、WebView、SQLite、Tokio 或 HTTP 客户端。[公开接口回归](../../crates/rssr-presentation/tests/write_queues.rs) |
| Wasm 与正式 Web | 四种 Wasm 配置通过 Clippy，14 组浏览器契约共 116 项通过。macOS、Ubuntu 各跑完 10 组阅读验收，其中工作区 22 个场景、列表生命周期 11 个场景。两个环境的默认主题各 412 项、紫晶主题各 197 项。服务器长验收 30 个场景、142 项断言通过。 |
| 打包与工具 | Pages 真实 RSS 和浏览器冒烟、Android arm64 编译及 APK、Linux deb、发布工具验收通过。Windows 发布工具在本机完成 MSVC 目标交叉 Clippy。 |
| macOS 实际窗口 | 运行本批打包的应用，核对进程的可执行文件摘要和已打开的隔离 SQLite 路径。验收经窗口辅助功能树操作，全程使用 160 篇测试文章。 |

浏览器用例由 `node scripts/browser/rssr_workspace_acceptance.cjs` 运行，前端、服务器和 SQLite 样本工具绑定同一产品提交。共享接口可用 `cargo test --locked -p rssr-presentation --test write_queues` 复跑。实际窗口由 `dx bundle --platform macos --package rssr-app --locked` 构建。此次原始窗口记录位于本工作树的 `target/write-queues-work/native-confirmed/`，两个 Web 构建逐项比对的记录位于同目录的 `comparison-*/focused.json`。

## 状态与验证边界

本地候选为 `3266cf1f`，后续证据提交仅更新文档。Windows 原生窗口、Android 真机交互、iOS 宿主仍待对应环境复验。下一批在清单第 4 项继续处理正文呈现。[多端共享清单](../design/native-shared-logic-inventory.md)
