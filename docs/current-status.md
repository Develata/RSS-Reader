# 维护状态

2027-01-02 发布的 [v0.5.3](./releases/v0.5.3.md) 对应 [PR #97](https://github.com/Develata/RSS-Reader/pull/97) 合入主线的提交 [`dc6cc6ed`](https://github.com/Develata/RSS-Reader/commit/dc6cc6ed287814ea121f4694790904e98d50098e)。下表记录该标签的验收范围。

## 版本与验收状态

| 范围 | 当前事实 | 证据与边界 |
| --- | --- | --- |
| 正式发布 | [GitHub Release](https://github.com/Develata/RSS-Reader/releases/tag/v0.5.3) 的 14 个附件均与构建原件一致 | [签名、摘要、镜像与验收数据](./testing/evidence/2027-01-02-v053-release.json) |
| 发布提交 | CI、Pages、Docker 通过，六端自动化 60/60 | [主线与正式包复验](./handoffs/2027-01-02-v053-release.md)，人工 H01–H06 均未执行 |
| 列表缩窗 | 正式 Web 的 19 项布局检查通过。缩至 390 px 时，首次回调和稳定后均无侧栏预留和横向溢出 | 仍需验证不支持容器样式查询的旧引擎 |
| Android 升级 | v0.5.2 覆盖安装 v0.5.3 后，订阅、正文、已读、收藏和刷新间隔保留。打开文章缩窗再放大，任务与进程未变 | [Android 15 ARM64 隔离模拟器](./roadmaps/android-release-roadmap.md)，正式包真机升级待验 |

## 现在还要做什么

- [候选审阅](./handoffs/2027-01-02-v053-release-review.md)中的系统日志访问弹窗和写锁助手警告在主线首轮均未重现。若再次出现，分别保留弹窗请求方和助手 PID、退出记录及日志。
- [列表缩窗](./handoffs/2027-01-01-directory-resize-review.md)和 [Android 最小宽度变化](./handoffs/2027-01-01-android-window-resize.md)的修复已发布，系统分屏与折叠屏仍需补验。
- Android 真机隔离包的 8 次非空搜索均命中原段，按下时视口均已恢复。继续跟进 B08 的严格窗口、两类历史退出崩溃、低内存设备多源刷新和正式签名覆盖升级。人工 H01–H06 保留待验。
- [完整资料库备份、恢复与合并](./design/library-backup-restore-discussion.md)仍在讨论，优先 Android 换机和桌面 CLI 互通。现有 CLI 备份、配置导出与旧库导入的适用范围见[使用指南](./user-guide.md)。旧列表密度字段暂保留兼容，条件见[维护待办](./maintenance-backlog.md#移除旧列表密度参数)。

## v0.5.2 的开发与对照

[上一版发布记录](./handoffs/2026-12-31-v052-release.md)包含订阅解压和转码后各限 32 MiB 的复验，网页发现仍限 8 MiB。

- [第一阶段](./handoffs/2026-12-31-phase1-reliability.md)覆盖大量来源筛选和大库备份测试。[写入对照](./testing/evidence/2026-12-31-refresh-unchanged/README.md)和[后续复测](./testing/evidence/2026-12-31-refresh-directory/README.md)列出跳过未变索引写入、目录与图片处理的开销和限制。
- [全文订阅容量](./handoffs/2026-12-31-feed-response-budget.md)与[实测](./testing/evidence/2026-12-31-feed-response/README.md)记录了不同容量下的资源占用。[发布前审阅](./handoffs/2026-12-31-v052-preflight.md)对应早期候选 `736e143e`，发布提交另行重验。

## 分支与工作树快照

2027-01-02 发布后复核时，`main`、`origin/main` 和 `v0.5.3` 均对应 `dc6cc6ed`。发布机有一个工作树、九个本地分支，远端有六个分支，均含 main。唯一工作树已切换到本地文档分支 `codex/v053-release-docs`。后续整理前用 `git worktree list`、`git branch -vv` 和 `git ls-remote --heads origin` 重新核对，并检查各分支独有的交接记录。

## 已完成的主线整合

当前工作区有八个 crate。[共享 Rust 逻辑第 1–13 项](./design/native-shared-logic-inventory.md)已接入应用，`rssr-presentation` 也可供独立程序调用。界面仍由 Dioxus / WebView 承载。原生设置面板、跨语言桥接和替换正文渲染器需单独评估，见[设计索引](./design/README.md)及[正文兼容边界](./design/reader-rendering-boundary.md)。

### 早期整合记录

- PR #38 已合入正文解析热点修复与后台图片队列约束，合并提交 `6e99706c`；不再是待合并的性能工作。单 token 取消、304 续排及规模观察等边界仍在[当前待办](./maintenance-backlog.md)。
- PR #40 已合入 Entries 初始化、查询、写入与偏好，Reader 访问归属，Feeds 编辑与读取，以及 Settings 编辑、保存、异步回填等规则。当时保留七个 crate、`Backend` / `LocalBackend`、rusqlite 单库、正式 Web 同源服务和 Settings 逐字段保存及 `stored → submitted → pending` 回填。
- PR #39、#41–#45 已完成目录入口、固定标题、二级页面层级、主题预览、目录顺序及相关验收/文档整合。目录的 Windows 原生专项证据绑定 `0692c924`，见[原生复测](./handoffs/2026-10-29-directory-native-verification.md)。
- PR #46 已合入返回导航/退出提示策略及此前授权的文档与维护资料整合；Windows / Android 返回专项仍以[其实际宿主回执](./handoffs/2026-10-30-native-back-validation.md)的包和场景为准。
- PR #47 已合入 App 设置读取生命周期；其原始 Rust/Web/Windows 验证见[实现交接](./handoffs/2026-10-30-shell-settings-lifecycle.md)。本轮另补 Android 主题选择专项，不能扩大为该批全部 Android 生命周期验收。
- PR #50–#52 已按顺序合并：规则独立性 `7edb118d`、宿主入口 `5d51025a`、快捷键定义与模块归属 `dbbaf390`。可按以上合并提交溯源；正文兼容要求见[专门契约](./design/reader-rendering-boundary.md)。
- PR #53 已合入图片访问隔离和同种标记写入门禁，合并提交 `ed0714d3`。没有新增全局浮层状态、跨页写入队列或后台业务语义分叉；复现与新增回归见[修复交接](./handoffs/2026-10-30-reader-race-fixes.md)。
- PR #54 已将正文选择归属整理合入 `465fead9`；PR #55 已将偏好测试完成门禁修正合入 `79d8711d`。前者的运行规则保持不变，后者仅涉及测试和文档；主线验收见[对应合并回执](./handoffs/2026-10-31-workspace-response-merge.md)。
- PR #56 已将提前取消不能充当 EOF 的测试修正合入 `b5b072b1`，没有修改产品保存逻辑；新的 main 检查与具体产物见[合并回执](./handoffs/2026-10-31-workspace-cancel-merge.md)。
- PR #57 已将 Reader 读取恢复提示修复合入 `df531fcc`。成功重读清除当前读取失败/缺失反馈，同时保留当前写入结果与正文，见[复现和修复](./handoffs/2026-10-31-reader-reread-recovery.md)、[主线核验](./handoffs/2026-10-31-reader-recovery-merge.md)。
- 阅读位置、目录控制器与窗口、下拉刷新、快捷键、图片查看器已有 Rust 规则；继续复用这些模块，不建立全局浮层状态副本或通用页面框架。模块边界见[原生界面前置说明](./design/native-ui-preparation.md)。

## 验证结论的边界

- 历史记录仅证明其中指定的源码、包、设备及场景；发布、构建、普通浏览器和真实原生宿主验收分开记录。
- Android 正式签名包真机升级、真实旧数据搬迁，以及 macOS/Linux GUI、系统 IME、辅助技术和更广设备交互仍未全面覆盖。
- Penpot 是设计基准，不模拟网络、持久化、滚动和全部状态组合；已有抽查见[设计基准](./design/penpot-code-baseline.md)。
- App 内的写入排序不提供跨浏览器或跨设备的全局操作序列保证。
