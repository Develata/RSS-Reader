# 维护状态

核对日期：2026-10-31。近期目标是让 WebView 成为可替换的界面实现，让未来 Rust 原生界面复用同一交互规则；JS 行数仅作辅助指标。返回、App 设置读取和 Android 系统主题文件导入已进入 main。Reader 的规则独立性、宿主入口、快捷键定义及模块归属通过 PR #50–#52 合入 main `dbbaf390`，并发修复通过 PR #53 合入 `ed0714d3`；界面仍使用 Dioxus / WebView。正文、资源与锚点的[兼容边界](./design/reader-rendering-boundary.md)已核实，尚未替换渲染器。

列表密度选项和紧凑样式、仓库 `.agents/` 的 9 份旧 skill 已经由 PR #48 合入 main；旧密度参数仅暂留 0.2.x 兼容，0.3.x 破坏性删除已批准但不在本批实施。Android 导入验收发现的开头 BOM 呈现缺陷已在旧包复现后独立修复，见[当前交接](./handoffs/2026-10-30-android-theme-import.md)。

本页只汇总当前事实；具体规则见[设计索引](./design/README.md)，未完成工作见[当前待办](./maintenance-backlog.md)，每次验证的版本和环境见[交接入口](./handoffs/README.md)。

此前在 main `0c5e31a6` 复现的两类 Reader 并发问题已修复并合入：切文后迟到的图片激活打开旧图片，以及同种标记写入的旧响应覆盖新状态。合并树与已验收的 `21f3468a` 完全相同；候选的本地 app 428 项、独立规则 27 项、正式 Web 6 项、Windows WebView2 8 项及 Android 真机 4 项结果见[修复交接](./handoffs/2026-10-30-reader-race-fixes.md)。合并提交的新 main CI 36/36、Reader Web 6/6、Docker 容器 9 项及 Linux 包 6 项、Pages 构建/部署均通过，证据单列于[合并交接](./handoffs/2026-10-31-reader-race-merge.md)；不将合并前真机结果写成重新验收。

12 月 3 日的多端共享规则覆盖主题预览、Reader 标记写入回执和文章列表卡片解析。产品提交 `317cdb6f` 已完成源码复审，正式 Web 在相同构建标识下分两次完成 29 个场景。[设计契约](./design/native-ui-preparation.md#多端分工与三个共享规则2026-12-03)与[复审及验收记录](./handoffs/2026-12-03-shared-native-rules.md#合并前复审与三个-web-长场景)收录了规则和验证范围。

## 三个不同的版本状态

| 范围 | 当前事实 | 证据与边界 |
| --- | --- | --- |
| 已发布版本 | v0.2.4（2026-11-13），tag 固定在 `87ce46c6` | [发布记录](./handoffs/2026-11-13-v0.2.4-release.md)：14 个附件；macOS 应用与 CLI、Linux deb 与 CLI 附件哈希已核对，macOS 整包签名、名称与版本已核对，资料库升级与回退拒绝已用两版 CLI 实测，GHCR `v0.2.4` 与 `latest` 摘要一致；Windows、Android 正式包本版未上手重验，此前平台验收见 [v0.2.1 发布记录](./handoffs/2026-10-28-v0.2.1-release.md) |
| main 的整合基线 | `2571f56a`，已合并 Settings 规则边界 PR #60；含此前 PR #57 修复与 PR #59 媒体更新 | PR 与新 main CI 均 36/36；main 正式 Web 26 个短场景、容器 9 项、Linux 包 6 项及 Pages 均通过，长场景和宿主边界见[整合回执](./handoffs/2026-10-31-settings-review-merge.md) |
| 当前接续工作树 | E 盘既有工作树已切回 main 并快进；后续提交仅更新整合记录 | 普通 Rust、装配与实际 Windows 结果见[实现交接](./handoffs/2026-10-31-settings-rule-boundary.md)，本轮正式 Web 补验与合并核对见[复审记录](./handoffs/2026-10-31-settings-review-merge.md) |

main `4101520c` 的 CI 36/36、Docker 构建和容器验收、容器 9 项及 Linux 包 6 项成功，是上一轮已留存的历史验收；[E 盘交接](./handoffs/2026-10-29-pr40-worktree-handoff.md)记录了报告身份和复制核验。这些结果不作为 `62113c4f` 返回策略通过原生验收的证明。

## 已完成的主线整合

- PR #38 已合入正文解析热点修复与后台图片队列约束，合并提交 `6e99706c`；不再是待合并的性能工作。单 token 取消、304 续排及规模观察等边界仍在[当前待办](./maintenance-backlog.md)。
- PR #40 已合入 Entries 初始化、查询、写入与偏好，Reader 访问归属，Feeds 编辑与读取，以及 Settings 编辑、保存、异步回填等规则。保留七 crate、`Backend` / `LocalBackend`、rusqlite 单库、正式 Web 同源服务和 Settings 逐字段保存及 `stored → submitted → pending` 回填。
- PR #39、#41–#45 已完成目录入口、固定标题、二级页面层级、主题预览、目录顺序及相关验收/文档整合。目录的 Windows 原生专项证据绑定 `0692c924`，见[原生复测](./handoffs/2026-10-29-directory-native-verification.md)。
- PR #46 已合入返回导航/退出提示策略及此前授权的文档与维护资料整合；Windows / Android 返回专项仍以[其实际宿主回执](./handoffs/2026-10-30-native-back-validation.md)的包和场景为准。
- PR #47 已合入 App 设置读取生命周期；其原始 Rust/Web/Windows 验证见[实现交接](./handoffs/2026-10-30-shell-settings-lifecycle.md)。本轮另补 Android 主题选择专项，不能扩大为该批全部 Android 生命周期验收。
- PR #50–#52 已按顺序合并：规则独立性 `7edb118d`、宿主入口 `5d51025a`、快捷键定义与模块归属 `dbbaf390`。分支保留用于溯源，当前无这三批的待合并实现；正文兼容要求见[专门契约](./design/reader-rendering-boundary.md)。
- PR #53 已合入图片访问隔离和同种标记写入门禁，合并提交 `ed0714d3`。没有新增全局浮层状态、跨页写入队列或后台业务语义分叉；复现与新增回归见[修复交接](./handoffs/2026-10-30-reader-race-fixes.md)。
- PR #54 已将正文选择归属整理合入 `465fead9`；PR #55 已将偏好测试完成门禁修正合入 `79d8711d`。前者的运行规则保持不变，后者仅涉及测试和文档；主线验收见[对应合并回执](./handoffs/2026-10-31-workspace-response-merge.md)。
- PR #56 已将提前取消不能充当 EOF 的测试修正合入 `b5b072b1`，没有修改产品保存逻辑；新的 main 检查与具体产物见[合并回执](./handoffs/2026-10-31-workspace-cancel-merge.md)。
- PR #57 已将 Reader 读取恢复提示修复合入 `df531fcc`。成功重读清除当前读取失败/缺失反馈，同时保留当前写入结果与正文，见[复现和修复](./handoffs/2026-10-31-reader-reread-recovery.md)、[主线核验](./handoffs/2026-10-31-reader-recovery-merge.md)。
- 阅读位置、目录控制器与窗口、下拉刷新、快捷键、图片查看器已有 Rust 规则；继续复用这些模块，不建立全局浮层状态副本或通用页面框架。模块边界见[原生界面前置说明](./design/native-ui-preparation.md)。

## 现在还要做什么

1. **保留已收口的规则边界。** App 设置读取已经审查、CI 和合并；不再列为候选。主题选择的现有行为已完成专项，不继续扩大 Shell 提取或重复实现系统弹窗。
2. **维持已完成的分支与资料收口。** 历史验收资料和 Claude 配置已在工作树外备份并校验，5 个旧工作树及 3 个分支已退役，见[清理与恢复记录](./handoffs/2026-10-30-branch-consolidation.md)。保留接续工作树与主 checkout 的既有改动，不向已合并的 PR #40 追加实现。2026-11-02 用户确认发布 v0.2.2，见[发布记录](./handoffs/2026-11-02-v0.2.2-release.md)。
3. **按具体复用阻碍安排下一批。** PR #54–#57 均已整合；Settings 草稿、逐字段保存和异步回填规则已通过 PR #60 合并。主题导入/预览的宿主入口已核对，没有实际复用阻碍，未改代码，见[评估交接](./handoffs/2026-11-02-settings-theme-host-assessment.md)。2026-12-03 在正式 Web 复现了字号溢出后误报保存成功，本地修复与验证见[数值输入交接](./handoffs/2026-12-03-settings-numeric-input.md)。原生正文渲染器仍须验证主题、选择复制、IME 和无障碍，见[后续边界](./design/reader-rendering-boundary.md#下一批建议)。

## 分支与工作树快照

2026-10-31 按用户确认删除 13 个已合并的本地旧分支后：**2 个本地分支、2 个工作树、14 个真实远端分支**。本地仅保留 `main` 与主 checkout 的 `feat/reading-workspace-20261024`；远端仍为 main 和 13 个 codex 分支，不把 `origin/HEAD` 算作分支。删除前每个 tip 都完整包含于 main `95863274`，没有独有提交或工作树占用。

本次仅使用 `git branch -d` 清理上述本地引用；主 checkout 的 HEAD、状态、index 与 41 个文件/缺失路径保持不变，两个工作树、远端引用和历史验收资料均保留。结果及恢复方法见[本地清理回执](./handoffs/2026-10-31-local-branch-cleanup.md)；原始快照位于 `target/local-branch-cleanup-20261031/`。较早的工作树退役与历史备份仍见[10 月 30 日清理记录](./handoffs/2026-10-30-branch-consolidation.md)。清理记录提交为 `09bb4bbf`；用户随后授权将该记录及推送补记同步到 `origin/main`，见交接中的[推送补记](./handoffs/2026-10-31-local-branch-cleanup.md#清理记录推送补记)。

## 验证结论的边界

- 历史记录仅证明其中指定的源码、包、设备及场景；发布、构建、普通浏览器和真实原生宿主验收分开记录。
- Android 正式签名包真机升级、真实旧数据搬迁，以及 macOS/Linux GUI、系统 IME、辅助技术和更广设备交互仍未全面覆盖。
- Penpot 是设计基准，不模拟网络、持久化、滚动和全部状态组合；已有抽查见[设计基准](./design/penpot-code-baseline.md)。
- App 内的写入排序不提供跨浏览器或跨设备的全局操作序列保证。
