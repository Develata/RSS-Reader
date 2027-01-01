# Agent 交接记录

先读[当前维护状态](../current-status.md)，再按下面的主题查最近实现。handoff 是指定日期、源码与环境的执行记录，不能代替长期契约，也不能把旧的通过结果当作新版本验收。

## 当前入口

| 主题 | 优先阅读 |
| --- | --- |
| v0.5.3 正式发布 | [主线与正式包复验、覆盖升级和缩窗](./2027-01-02-v053-release.md) · [核验数据](../testing/evidence/2027-01-02-v053-release.json) |
| v0.5.3 发布前审阅 | [PR #96 合入与 #97 六端验收](./2027-01-02-v053-release-review.md) · [核验数据](../testing/evidence/2027-01-02-v053-review.json) · [B02 与 B05 输入验收](./2027-01-02-android-acceptance-stability.md) |
| 缩窗送审与 Android 窗口变化 | [PR #95 六端重判与原生对照](./2027-01-01-directory-resize-review.md) · [Android 最小宽度改变与进程连续性](./2027-01-01-android-window-resize.md) |
| 列表缩窗与 Android 取证 | [三引擎布局对照、真机 B08 与退出记录归属](./2026-12-31-directory-resize-android.md) |
| v0.5.2 正式发布 | [主线六端、全文订阅、附件与覆盖升级](./2026-12-31-v052-release.md) · [核验数据](../testing/evidence/2026-12-31-v052-release.json) |
| v0.5.2 发布前审阅 | [macOS、六端 60/60、跨版本读回与 Android 诊断](./2026-12-31-v052-preflight.md) · [核验数据](../testing/evidence/2026-12-31-v052-review.json) |
| 全文订阅与资源限制 | [解压和转码上限、Web 与 Android 对照](./2026-12-31-feed-response-budget.md) · [测量记录](../testing/evidence/2026-12-31-feed-response/README.md) |
| 刷新、目录与阅读图片 | [性能对照、旧地址写回和各端验收](./2026-12-31-refresh-directory-quality.md) |
| 刷新写入与 Android 追加复验 | [对照实验、回归与备份合并讨论](./2026-12-31-refresh-unchanged.md) |
| 筛选、备份、刷新与 Android | [第一阶段复现、回归与设备证据](./2026-12-31-phase1-reliability.md) |
| v0.5.1 正式发布 | [主线六端、附件与覆盖升级](./2026-12-29-v051-release.md) · [核验数据](../testing/evidence/2026-12-29-v051-release.json) |
| Penpot 与文章筛选 | [列表分隔线、手机排版、目录与验收](./2026-12-28-penpot-list-layout.md) · [来源计数、图标按钮及逐页差异](./2026-12-28-penpot-filters.md) |
| v0.5.0 正式发布 | [主线六端验收、附件核对和覆盖升级](./2026-12-28-v050-release.md) · [核验数据](../testing/evidence/2026-12-28-v050-release.json) |
| 文章列表、归档计数与订阅摘要的查询计划 | [迁移 0003 覆盖索引、固定连接顺序与全组合测量](./2026-11-12-storage-linear-queries.md) |
| 内置主题收敛与「外观」 | [默认主题并入 Midnight 深色、Amethyst 补全、三套预设下线](./2026-11-02-two-complete-themes.md) |
| Linux 滚轮失效与滚动卡顿 | [根元素 overscroll、主题光晕与 WebKitGTK 平滑滚动](./2026-11-02-linux-wheel-scroll-lag.md) |
| Settings 主题导入与预览宿主入口 | [只读评估：无实际复用阻碍，未改代码](./2026-11-02-settings-theme-host-assessment.md) |
| 阅读器标记回执与搜索后点按 | [固定真机包与输入跳位](./2026-12-21-android-field-packages.md) · [Android 搜索聚焦跳位与六端复验](./2026-12-21-android-search-position.md) · [真机重开与六端重判](./2026-12-21-android-phone-six.md) · [确认退出后重开白屏的复现与修复](./2026-12-21-android-startup-wake.md) · [手机两栏、来源范围、B05/B07 和重开白屏](./2026-12-21-android-reader-followup.md) · [六端矩阵重判、首启 OCR 与发版条件](./2026-12-20-matrix-preflight.md) · [搜索先回焦命中、真机全新安装及渲染对照](./2026-12-20-android-focus-first.md) · [非空搜索时序、真机严格命中与启动首帧](./2026-12-20-android-nonempty.md) · [输入法收起期间的正文触摸与启动、退出取证](./2026-12-19-android-ime-window.md) · [小米真机退出、启动与 B08 复判](./2026-12-19-android-phone.md) · [真机安装受阻、首次启动与搜索后点按](./2026-12-19-android-startup-touch.md) · [双版本 WebView 退出、B08 与六端 60/60](./2026-12-18-webview-exit-six-hosts.md) · [Android 退出崩溃、回归与搜索时序](./2026-12-17-android-exit-lifecycle.md) · [六端 60/60、搜索回焦与 Android 退出异常](./2026-12-17-six-hosts-b08.md) · [Windows 中英文文件选择与阅读器复验](./2026-12-17-windows-file-picker.md) · [Dioxus 作用域与 Android B08 对照](./2026-12-16-reader-scope-b08.md) |
| 原生共享逻辑 13 项复核 | [六端本地自动化 60/60，人工 0/6](./2026-12-16-presentation-matrix-replay.md) · [Windows 原生实测](./2026-12-15-windows-shared-closeout.md) · [逐项实现与分端证据](./2026-12-15-presentation-finish.md) |
| 共享命令执行与页面结果分派 | [开库错误、启动目的地、只读调用轨迹与跨端对照](./2026-12-15-command-session.md) |
| 全局刷新、重读、通知与恢复 | [共享规则、启动下载去重与跨端实测](./2026-12-15-shell-session.md) |
| 首页、搜索首帧、启动目标与返回 | [共享导航、跨端对照与 Web 历史边界](./2026-12-15-navigation-session.md) |
| WebDAV 下载确认、档案读写与离页反馈 | [共享会话与跨端验收](./2026-12-14-webdav-session.md) |
| Settings 规则边界与 PR #60 | [设置会话与 Android 资源变更](./2026-12-14-activity-settings-session.md)、 [复审、Web 补验与主线核验](./2026-10-31-settings-review-merge.md)、[规则独立编译与装配保持](./2026-10-31-settings-rule-boundary.md) |
| README 当前界面与 PR #59 | [真实 Web 截图、附件、GC 与主线核验](./2026-10-31-readme-media.md) |
| Reader 读取恢复提示修复与 PR #57 | [主线核验与工作区保全](./2026-10-31-reader-recovery-merge.md)、[旧错误残留的复现、修复与故障回归](./2026-10-31-reader-reread-recovery.md) |
| main 补充测试与 Windows 实际宿主 | [1149 项 Rust 回归、Web/Windows 实测及测试输入隔离](./2026-10-31-main-regression.md) |
| PR #56 合并与取消完成判定 | [主线验收与工作区保全](./2026-10-31-workspace-cancel-merge.md)、[提前取消假阳性的复现、修复与回归](./2026-10-31-workspace-response-cancel-review.md) |
| PR #55 合并与偏好测试修正 | [main 验收与工作区保全](./2026-10-31-workspace-response-merge.md)、[完成门禁的复现与修复](./2026-10-31-workspace-response-fix.md)、[前期诊断](./2026-10-31-workspace-response-completion.md) |
| Reader 正文选择模块与 PR #54 | [私有模块归属、行为保持与 PR 核验](./2026-10-31-reader-body-boundary.md) |
| PR #53 合并与 main 核验 | [合并身份、主线 CI 与工作区保全](./2026-10-31-reader-race-merge.md) |
| Reader 并发问题测试与修复 | [旧图片消息、标记写入乱序的复现及三端回归](./2026-10-30-reader-race-fixes.md) |
| Reader 三批整合与正文渲染边界 | [PR #50–#52 合并、主线核验与兼容契约](./2026-10-30-reader-integration.md) |
| Reader 快捷键模块归属 | [共享规则、页面私有装配与依赖方向复核](./2026-10-30-reader-shortcut-cohesion.md) |
| Reader 快捷键定义与同步输入边界 | [单一 Rust 定义、输入过滤、捕获顺序及三端回归](./2026-10-30-reader-shortcut-definition.md) |
| Reader 宿主入口与生命周期 | [图片、dialog、快捷键桥接收敛及三端实际回归](./2026-10-30-reader-host-boundary.md) |
| Reader 规则独立性与 PR #49 整合 | [无 Dioxus 编译、读取归属及宿主回归](./2026-10-30-reader-rule-boundary.md) |
| Android 主题文件导入与 PR #48 整合 | [实现和实际系统选择器验收](./2026-10-30-android-theme-import.md)、[首 BOM 呈现问题的独立复现与修复](./2026-10-30-css-leading-bom-render.md) |
| 列表密度退役、0.3.x 参数删除与 `.agents/` 清理 | [实现、兼容与实际宿主验收](./2026-10-30-density-retirement.md) |
| macOS 本地测试 | [锁探测类型与认证库临时目录的符号链接](./2026-11-12-macos-local-tests.md) |
| CI 算力与时长 | [纯文档跳过、wasm 契约合并、web-ui 重分配与 apt 缓存](./2026-11-12-ci-cost.md) |
| 当前阶段、分支与文档收口 | [13 个已合并本地分支清理](./2026-10-31-local-branch-cleanup.md)、[此前分支与工作树清理](./2026-10-30-branch-consolidation.md)、[前一轮文档整合](./2026-10-29-consolidation.md)、[当前待办](../maintenance-backlog.md) |
| 当前原生控件评估与 PR #47 整合 | [主题选择实际宿主评估](./2026-10-30-native-theme-selector-assessment.md)、[App 设置读取生命周期与 PR #46](./2026-10-30-shell-settings-lifecycle.md) |
| 原生返回策略 | [六端矩阵重判、首启 OCR 与发版条件](./2026-12-20-matrix-preflight.md) · [搜索先回焦命中、真机全新安装及渲染对照](./2026-12-20-android-focus-first.md) · [非空搜索时序、真机严格命中与启动首帧](./2026-12-20-android-nonempty.md) · [输入法收起期间的正文触摸与启动、退出取证](./2026-12-19-android-ime-window.md) · [小米真机退出、启动与 B08 复判](./2026-12-19-android-phone.md) · [真机安装受阻、首次启动与搜索后点按](./2026-12-19-android-startup-touch.md) · [双版本 WebView 退出、B08 与六端 60/60](./2026-12-18-webview-exit-six-hosts.md) · [Android 退出崩溃、回归与搜索时序](./2026-12-17-android-exit-lifecycle.md) · [Windows / Android 实际宿主验收](./2026-10-30-native-back-validation.md)、[返回导航与退出提示提取](./2026-10-29-native-back-policy.md)、[E 盘接续与背景交接](./2026-10-29-pr40-worktree-handoff.md)、[本批范围评估](./2026-10-29-native-preparation-next-batch.md) |
| PR #40 主线整合 | [main CI 与 Docker 核验](./2026-10-29-pr40-main-ci-docker.md)、[最终审查与合并回执](./2026-10-29-pr40-final-review-merge.md)、[逐字段保存、原生适配与验收](./2026-10-29-pr40-main-integration.md)、[最新主线与原生复验](./2026-10-29-pr40-directory-order-integration.md)、[CI 等待边界](./2026-10-29-pr40-ci-wait-boundaries.md) |
| 目录滚动突跳与顺序模型 | [分页与分组一致性修正](./2026-10-29-directory-reading-order.md)、[Windows 原生复测](./2026-10-29-directory-native-verification.md) |
| 主题预览与设计细节 | [共享预览与主题文件验收](./2026-12-14-theme-session.md)、[设计审查改进与验收](./2026-10-29-design-refinements.md)、[原始审查依据](./2026-10-29-design-audit.md) |
| 订阅与设置顶部层级 | [导航与独立主面板统一](./2026-10-29-secondary-page-surfaces.md) |
| 2026-10-29 | [目录入口、固定标题与 Penpot 同步](./2026-10-29-directory-toolbar-sticky-header.md) |
| 正文性能与后台图片调度 | [PR 与 CI 验收](./2026-10-29-parse-image-pr-ci.md)、[实现及证据](./2026-10-28-parse-image-performance.md)、[长期预算契约](../design/reader-processing-budgets.md) |
| 文档维护与归档 | [2026-10-30 分支回执补收](./2026-10-30-branch-consolidation.md)、[2026-10-29 整合](./2026-10-29-consolidation.md)、[历史索引](./archive/README.md) |
| 历史待办核实与 PR 收尾 | [本轮核实](./2026-10-28-historical-followup-audit.md)、[当前待办](../maintenance-backlog.md) |
| 最新发布与验收 | [v0.2.4 发布与附件核对](./2026-11-13-v0.2.4-release.md)；[v0.2.3 发布与 macOS 附件核对](./2026-11-12-v0.2.3-release.md)；[v0.2.2 发布与 Linux 附件核对](./2026-11-02-v0.2.2-release.md)、[Linux 桌面入口名称与 0.2.2-1 打包修订](./2026-11-02-linux-desktop-entry-name.md)、[macOS 包签名不完整与菜单栏名称](./2026-11-12-macos-bundle-signature-name.md)；上一版 [v0.2.1 正式发布](./2026-10-28-v0.2.1-release.md)、[此前原生、设计与升级检查](./2026-10-28-release-readiness.md) |
| 已发布版本 | [v0.2.4](./2026-11-13-v0.2.4-release.md)、[v0.2.3](./2026-11-12-v0.2.3-release.md)、[v0.2.2](./2026-11-02-v0.2.2-release.md)、[v0.2.1](./2026-10-28-v0.2.1-release.md)、[v0.2.0](./2026-10-23-v0.2.0-release.md) |

## 近期记录

这里优先展示当前批次、最终验收与发布记录。10 月 23–28 日的 51 份过程记录已按确认清单归档，与更早的 147 份一起由[历史索引](./archive/README.md)检索。更早的整体背景见[2026-04 总览](../agent-handoff.md)。

| 日期 | 记录 |
| --- | --- |
| 2026-12-28 | [v0.5.0 正式发布与升级复验](./2026-12-28-v050-release.md) · [整合候选、离页回执与导航热区复验](./2026-12-28-v050-integration.md) |
| 2026-12-27 | [阅读输入、页面语义、按需目录和六端 60/60](./2026-12-27-css-shell-implementation.md) · [改造前基线与反例](./2026-12-27-css-complete-shell.md) · [Android 输入反馈](./2026-12-27-android-input-feedback.md) |
| 2026-12-26 | [v0.4.0 正式发布与发布后复验](./2026-12-26-v040-release.md) · [目录与刷新开销](./2026-12-26-directory-refresh-costs.md) · [目录六端验证](./2026-12-26-directory-six-hosts.md) · [Android 严格窗口](./2026-12-26-android-strict-window.md) · [现场证据](./2026-12-26-android-field-evidence.md) |
| 2026-12-21 | [固定真机包与输入跳位](./2026-12-21-android-field-packages.md) · [Android 搜索聚焦跳位与六端复验](./2026-12-21-android-search-position.md) · [真机重开与六端重判](./2026-12-21-android-phone-six.md) · [Android 重开白屏与焦点唤醒](./2026-12-21-android-startup-wake.md) · [Android 离页、输入法与阅读范围](./2026-12-21-android-reader-followup.md) |
| 2026-12-20 | [六端矩阵重判、首启 OCR 与发版条件](./2026-12-20-matrix-preflight.md) · [搜索先回焦命中、真机全新安装及渲染对照](./2026-12-20-android-focus-first.md) · [非空搜索时序、真机严格命中与启动首帧](./2026-12-20-android-nonempty.md) |
| 2026-12-19 | [输入法收起期间的正文触摸与启动、退出取证](./2026-12-19-android-ime-window.md) · [小米真机退出、启动与 B08 复判](./2026-12-19-android-phone.md) · [真机安装受阻、首次启动与搜索后点按](./2026-12-19-android-startup-touch.md) |
| 2026-12-18 | [双版本 WebView 退出、B08 与六端 60/60](./2026-12-18-webview-exit-six-hosts.md) |
| 2026-12-17 | [Android 退出崩溃、回归与搜索时序](./2026-12-17-android-exit-lifecycle.md) · [六端 60/60、搜索回焦与 Android 退出异常](./2026-12-17-six-hosts-b08.md) · [Windows 文件名框识别、中英文路径与原生套件复验](./2026-12-17-windows-file-picker.md) |
| 2026-12-16 | [Windows 阅读器与文件路径](./2026-12-16-windows-reader-input.md) · [阅读器作用域和 Android B08](./2026-12-16-reader-scope-b08.md) · [共享逻辑六端证据回收与 Mac 独立重判](./2026-12-16-presentation-matrix-replay.md) |
| 2026-12-15 | [Windows WebView2 与系统文件面板验收](./2026-12-15-windows-shared-closeout.md) · [第 13 项与全表复核](./2026-12-15-presentation-finish.md) · [共享逻辑第 12 项 · 命令执行与页面结果分派](./2026-12-15-command-session.md) · [共享逻辑第 11 项 · 全局刷新、重读、通知与恢复](./2026-12-15-shell-session.md) · [共享逻辑第 10 项 · 导航、搜索、启动与返回](./2026-12-15-navigation-session.md) |
| 2026-12-14 | [共享逻辑第 9 项 · WebDAV 设置与同步交互](./2026-12-14-webdav-session.md) · [共享逻辑第 8 项 · 主题预览、预设与文件操作](./2026-12-14-theme-session.md) · [共享逻辑第 7 项 · 设置草稿、保存与 Android 资源重建](./2026-12-14-activity-settings-session.md) · [共享逻辑与 #85 本地整合、订阅冲突及 Android 复验](./2026-12-14-shared-ui85-integration.md) · [共享逻辑第 6 项 · 删除确认、配置导入与 OPML](./2026-12-14-subscription-exchange.md) · [共享逻辑第 6 项 · 订阅发现、编辑与刷新](./2026-12-14-subscription-operations.md) · [共享逻辑第 5 项 · 阅读位置、快捷键与下拉刷新](./2026-12-14-reading-input.md) |
| 2026-12-13 | [阅读器第 4 项本地验收 · macOS 实窗与正式 Web 双视口](./2026-12-13-reader-native-verification.md) · [正文和状态消息](./2026-12-13-reader-body-status.md) · [阅读动作与访问归属](./2026-12-13-reader-actions.md) · [文章信息、原文与图片查看](./2026-12-13-reader-metadata.md) |
| 2026-12-06 | [列表往返 PR 合并、共享文章写入与浏览偏好队列、离页回执归属](./2026-12-06-article-write-queues.md) |
| 2026-12-06 | [目录 PR 合并、列表筛选与勾选、正文返回位置的共享 Rust 规则](./2026-12-06-list-reader-return.md) |
| 2026-12-05 | [文章目录定位与重置共享库、第三页返回焦点和 macOS 原生窗口验收](./2026-12-05-shared-directory-navigation.md) |
| 2026-12-05 | [多端原生共享逻辑盘点、可链接性与独立规则实测](./2026-12-05-native-sharing-inventory.md) |
| 2026-12-05 | [PR #81 目录跨页复用复审与下一批共享规则](./2026-12-05-directory-reuse-review.md) |
| 2026-12-05 | [PR #80 复审合并与文章目录翻页测量](./2026-12-05-directory-pagination-timing.md) |
| 2026-12-05 | [PR #79 复审合并、刷新候选与已签发请求拆分](./2026-12-05-refresh-request-tickets.md) |
| 2026-12-05 | [浏览偏好按字段写入与自动同步的文章删除确认](./2026-12-05-workspace-field-writes.md) |
| 2026-12-03 | [文章分组与目录的独立验证、macOS 筛选往返](./2026-12-03-entries-grouped-directory.md) |
| 2026-12-03 | [多端共享规则分支的本地 PR 预检](./2026-12-03-local-pr-ci.md) |
| 2026-12-03 | [文章查询、筛选摘要与空结果提示共用范围](./2026-12-03-entries-filter-feedback.md) |
| 2026-12-03 | [文章卡片与批量操作共用写入条件](./2026-12-03-entries-write-admission.md) |
| 2026-12-03 | [文章列表勾选、筛选与分页的共享 Rust 规则](./2026-12-03-entries-state-boundary.md) |
| 2026-12-03 | [订阅页状态转换独立编译与四组共享规则验证](./2026-12-03-feeds-reducer-boundary.md) |
| 2026-12-03 | [设置页共享数值输入规则与字号溢出修复](./2026-12-03-settings-numeric-input.md) |
| 2026-12-03 | [订阅页任务归属与离页回执](./2026-12-03-feeds-task-ownership.md) |
| 2026-12-03 | [文章列表浏览偏好的共享保存规则](./2026-12-03-workspace-preference-save-rules.md) |
| 2026-12-03 | [多端共用规则的下一批候选](./2026-12-03-next-shared-rules-assessment.md) |
| 2026-12-03 | [多端共享的主题预览、Reader 回执与卡片解析](./2026-12-03-shared-native-rules.md) |
| 2026-11-13 | [v0.2.4 发布与附件核对](./2026-11-13-v0.2.4-release.md) |
| 2026-11-12 | [WebDAV 自动同步](./2026-11-12-webdav-auto-sync.md) |
| 2026-11-12 | [文章列表、归档计数与订阅摘要不再全量读取](./2026-11-12-storage-linear-queries.md) |
| 2026-11-12 | [macOS 桌面端恢复系统编辑快捷键](./2026-11-12-macos-edit-shortcuts.md) |
| 2026-11-12 | [v0.2.3 发布与 macOS 附件核对](./2026-11-12-v0.2.3-release.md) |
| 2026-11-12 | [cargo binstall 支持与 workspace 版本跟随发布](./2026-11-12-binstall-workspace-version.md) |
| 2026-11-12 | [CI 算力与时长优化](./2026-11-12-ci-cost.md) |
| 2026-11-12 | [macOS 包签名不完整与菜单栏名称](./2026-11-12-macos-bundle-signature-name.md) |
| 2026-11-02 | [Linux 桌面入口名称与 0.2.2-1 打包修订](./2026-11-02-linux-desktop-entry-name.md) |
| 2026-11-02 | [v0.2.2 发布与 Linux 附件核对](./2026-11-02-v0.2.2-release.md) |
| 2026-11-02 | [Linux 滚轮失效与滚动卡顿修复](./2026-11-02-linux-wheel-scroll-lag.md) |
| 2026-11-02 | [Settings 主题导入与预览宿主入口评估](./2026-11-02-settings-theme-host-assessment.md) |
| 2026-10-31 | [13 个已合并本地分支清理与保全核对](./2026-10-31-local-branch-cleanup.md) |
| 2026-10-31 | [Settings 规则边界复审与整合](./2026-10-31-settings-review-merge.md) |
| 2026-10-31 | [Settings 草稿与回填规则边界](./2026-10-31-settings-rule-boundary.md) |
| 2026-10-31 | [README 截图、附件核验与 PR #59 合并](./2026-10-31-readme-media.md) |
| 2026-10-31 | [PR #57 合并与 Reader 读取恢复主线验收](./2026-10-31-reader-recovery-merge.md) |
| 2026-10-31 | [Reader 读取恢复提示修复与故障回归](./2026-10-31-reader-reread-recovery.md) |
| 2026-10-31 | [当前 main 补充回归与 Windows 实际宿主检查](./2026-10-31-main-regression.md) |
| 2026-10-31 | [PR #56 合并与取消门禁主线验收](./2026-10-31-workspace-cancel-merge.md) |
| 2026-10-31 | [正文边界复核与响应取消门禁修正](./2026-10-31-workspace-response-cancel-review.md) |
| 2026-10-31 | [PR #55 合并与主线验收](./2026-10-31-workspace-response-merge.md)、[偏好完成门禁修复](./2026-10-31-workspace-response-fix.md)、[前期响应诊断](./2026-10-31-workspace-response-completion.md) |
| 2026-10-31 | [PR #54 合并与主线核验](./2026-10-31-reader-body-merge.md) |
| 2026-10-31 | [Reader 正文选择归属与行为保持验证](./2026-10-31-reader-body-boundary.md) |
| 2026-10-31 | [PR #53 合并、main CI 与交接更新](./2026-10-31-reader-race-merge.md) |
| 2026-10-30 | [Reader 并发问题复现、修复与三端验收](./2026-10-30-reader-race-fixes.md) |
| 2026-10-30 | [Reader 三批整合与正文、资源、锚点边界](./2026-10-30-reader-integration.md) |
| 2026-10-30 | [Reader 快捷键模块归属与依赖方向整理](./2026-10-30-reader-shortcut-cohesion.md) |
| 2026-10-30 | [Reader 快捷键定义去重与同步宿主回归](./2026-10-30-reader-shortcut-definition.md) |
| 2026-10-30 | [Reader 宿主入口、卸载清理与基线/候选验收](./2026-10-30-reader-host-boundary.md) |
| 2026-10-30 | [Reader 规则与装配边界、PR #49 整合](./2026-10-30-reader-rule-boundary.md) |
| 2026-10-30 | [Android 主题文件导入与 PR #48 整合](./2026-10-30-android-theme-import.md)、[首 BOM 呈现修复](./2026-10-30-css-leading-bom-render.md) |
| 2026-10-30 | [列表密度退役与旧 Agent skill 清理](./2026-10-30-density-retirement.md) |
| 2026-10-30 | [PR #47 整合与主题模式选择宿主评估](./2026-10-30-native-theme-selector-assessment.md) |
| 2026-10-30 | [PR #46 整合与 App 设置读取生命周期](./2026-10-30-shell-settings-lifecycle.md) |
| 2026-10-30 | [返回策略复核与 Windows / Android 宿主验收](./2026-10-30-native-back-validation.md) |
| 2026-10-30 | [全部分支审计、历史资料保全与旧工作树退役](./2026-10-30-branch-consolidation.md) |
| 2026-10-29 | [当前阶段、分支核对与文档整合](./2026-10-29-consolidation.md) |
| 2026-10-29 | [返回导航与退出提示策略提取](./2026-10-29-native-back-policy.md) |
| 2026-10-29 | [PR #40 收尾与 E 盘工作树接续](./2026-10-29-pr40-worktree-handoff.md) |
| 2026-10-29 | [PR #40 后的原生前置模块化建议](./2026-10-29-native-preparation-next-batch.md) |
| 2026-10-29 | [PR #40 合并后 main CI 与 Docker 核验](./2026-10-29-pr40-main-ci-docker.md) |
| 2026-10-29 | [PR #40 最终审查与合并回执](./2026-10-29-pr40-final-review-merge.md) |
| 2026-10-29 | [PR #40 接入目录顺序主线与原生复验](./2026-10-29-pr40-directory-order-integration.md) |
| 2026-10-29 | [PR #40 CI 等待边界与诊断](./2026-10-29-pr40-ci-wait-boundaries.md) |
| 2026-10-29 | [PR #40 最新源码 Windows 原生验收重试](./2026-10-29-pr40-native-retry.md) |
| 2026-10-29 | [目录突跳修复的 Windows 原生复测](./2026-10-29-directory-native-verification.md) |
| 2026-10-29 | [解析与图片队列 PR 创建及 CI 验收](./2026-10-29-parse-image-pr-ci.md) |
| 2026-10-28 | [正文解析性能与后台图片队列](./2026-10-28-parse-image-performance.md) |
| 2026-10-28 | [v0.2.1 正式发布与产物核验](./2026-10-28-v0.2.1-release.md) |
| 2026-10-28 | [PR 收尾与历史待办核实](./2026-10-28-historical-followup-audit.md) |
| 2026-10-28 | [原生交互、Penpot 抽查与补丁发布准备](./2026-10-28-release-readiness.md) |
| 2026-10-28 | [文档维护入口、状态校正与历史交接归档](./2026-10-28-docs-maintenance.md) |
| 2026-10-23 | [v0.2.0 发布](./2026-10-23-v0.2.0-release.md) |

## 补收的历史分支记录

- [当时已授权的分支清理](./2026-10-29-branch-cleanup.md)和[当时的剩余分支审计](./2026-10-29-remaining-branch-audit.md)：从旧性能分支补收，保留原始数量、SHA 与证据；当前数量和处置以本轮整合清单为准。

## 写入规则

- 文件名使用 `YYYY-MM-DD-<slug>.md`；同日同主题可以更新已有记录，补充结果时标记更新日期。
- 使用 [TEMPLATE](./TEMPLATE.md)，至少包含元数据、摘要、影响范围、关键变更、验证、风险与后续、下一位 Agent 备注。
- 元数据记录分支、代码 HEAD、相关提交 / tag / release 和状态。未提交时明确写 `commit: pending`；文档提交不冒充产品源码提交。
- 验证逐项写命令、结果、实际平台和未覆盖范围。自动化、模拟器、真机、视觉截图和性能证据分开记录。
- 变更当前契约时同步长期文档；合并或发布结果更新[维护状态](../current-status.md)。
- 发布里程碑之后整理历史记录时，先将仍有效的约束归入长期文档、将未解决问题列入当前状态，再归档并修复仓库内链接。原始证据不因“过时”而删除。
- 归档后的旧命令、路径、状态属于其记录日期，不能直接作为新任务的实施步骤。
