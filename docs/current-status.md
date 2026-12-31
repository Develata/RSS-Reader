# 维护状态

2026-12-31 核对。远端 `main` 为 [`8d3b18e5`](https://github.com/Develata/RSS-Reader/commit/8d3b18e565360f1317aa4c6d2a154f8a50898ff8)。[PR #92](https://github.com/Develata/RSS-Reader/pull/92) 在 v0.5.1 后同步了发布文档与证据，产品源码未变。下表保留标签对应的验收范围。

## 版本与验收状态

| 范围 | 当前事实 | 证据与边界 |
| --- | --- | --- |
| 已发布版本 | [v0.5.1](./releases/v0.5.1.md)，源码 `43fc2aa1` | [GitHub Release](https://github.com/Develata/RSS-Reader/releases/tag/v0.5.1) 的 14 个附件均与构建原件一致 |
| 发布源码 | [PR #91](https://github.com/Develata/RSS-Reader/pull/91) 的合并提交与标签指向同一提交 | 修复来源计数换行，恢复图标筛选和列表分隔线，调整手机布局 |
| 发布提交验收 | CI、Pages、Docker 通过，六端自动化 60/60 | [主线与正式包复验](./handoffs/2026-12-29-v051-release.md)，人工 H01–H06 均未执行 |
| Android 升级 | 正式 APK 从 v0.5.0 覆盖升级，重开后订阅、正文、标记和刷新间隔保留 | [Android 15 ARM64 模拟器](./roadmaps/android-release-roadmap.md)，真机升级、B08 严格时间窗口和两类历史 SIGSEGV 仍待验证 |

## 现在还要做什么

- [v0.5.2 发布前审阅](./handoffs/2026-12-31-v052-preflight.md)已补验 macOS P03、P04。本地产品候选 `736e143e` 六端自动化 60/60，跨版本 CLI 读回通过。仓库版本仍为 0.5.1，待更新版本、锁文件和发布说明，按最终提交复验并跟进远端检查。
- 此候选将[全文订阅解压和转码上限](./handoffs/2026-12-31-feed-response-budget.md)改为 32 MiB。[实测](./testing/evidence/2026-12-31-feed-response/README.md)覆盖旧上限误拒、重复刷新、超限保留和恢复。未推送或部署，正式版本仍采用旧上限。
- 上述候选包含[刷新、目录与图片处理改进](./handoffs/2026-12-31-refresh-directory-quality.md)。[分项对照](./testing/evidence/2026-12-31-refresh-directory/README.md)列出不同阶段的耗时、分配、回退和 Android 观测。旧候选的验收与新候选分开记录。
- [前一阶段的刷新写入](./handoffs/2026-12-31-refresh-unchanged.md) `6d3a1f29` 跳过重复索引写入，保留正文和订阅发布规则。[写入对照](./testing/evidence/2026-12-31-refresh-unchanged/README.md)包含全新增、全改标题的额外成本。尚未合入主线。
- [第一阶段本地验证](./handoffs/2026-12-31-phase1-reliability.md)覆盖大量来源筛选、大库备份测试准备、刷新写入成本和 Android 复验。记录按构建和设备区分，未计入正式版本的通过数。
- Android 继续分别跟进 B08 的非空查询严格窗口、两类历史退出崩溃和隔离真机上的正式签名覆盖升级。人工 H01–H06 保留待验。
- [完整资料库备份、恢复与合并](./design/library-backup-restore-discussion.md)仍在讨论，优先 Android 换机和桌面 CLI 互通。现有 CLI 备份、配置导出与旧库导入的适用范围见[使用指南](./user-guide.md)。旧列表密度字段暂保留兼容，条件见[维护待办](./maintenance-backlog.md#移除旧列表密度参数)。

## 分支与工作树快照

2026-12-31 开工前本地和远端都只剩 `main`。本轮在同一工作树使用本地分支 `codex/phase1-regression-reliability`。早期分支数量只对应[当时的清理记录](./handoffs/2026-10-31-local-branch-cleanup.md)。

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
