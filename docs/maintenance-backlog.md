# 当前维护待办

2026-12-31 复核了[第一阶段](./handoffs/2026-12-31-phase1-reliability.md)、[刷新及图片处理](./handoffs/2026-12-31-refresh-directory-quality.md)和[全文订阅容量](./handoffs/2026-12-31-feed-response-budget.md)。列表密度兼容状态复核于 2026-12-31。其他条目保留各自核对日期。主线、发布和本地候选见[维护状态](./current-status.md)。

[10 月 28 日核对](./handoffs/2026-10-28-historical-followup-audit.md)扫描了 147 份历史 handoff，优先核对架构、数据迁移、资源边界与发布。以下保留当轮处置结果，不是对所有历史段落、所有用户路径的完整结案。源码支持、历史实测、本轮实测必须分开；缺少当前复现时不把推断升级成新缺陷。

## 10 月的整合记录

- 返回策略 `62113c4f` 及后续验收已通过 PR #46 合入 main `6a75fb83`；[实际宿主回执](./handoffs/2026-10-30-native-back-validation.md)保留其 Windows / Android 场景和包身份，不再列为待合并或缺设备。
- App 设置读取已通过 PR #47 合入 `663ef4ee`，原批普通 Rust、Dioxus、正式 Web 与实际 Windows 结果见[实现交接](./handoffs/2026-10-30-shell-settings-lifecycle.md)。随后完成 Windows / Android 主题选择专项，见[宿主评估](./design/native-theme-selector-assessment.md)；不扩大为所有 Android 生命周期通过。前置提取在此收口，不继续扩大 Shell 重构。
- 检查全部 20 个不同分支名后完成旧引用清理、历史资料保全和 5 个旧工作树 / 3 个分支退役，见[分支审计](./handoffs/2026-10-30-branch-consolidation.md)。当时保留的工作树数量与[当前快照](./current-status.md#分支与工作树快照)分开记录。
- PR #38、#40、#46–#49 已合并，不再作为待实现事项。PR #48 收录列表密度退役、主题选择评估与 `.agents` 清理；其 head / main CI 均为 36/36。
- 本批已完成 Android 主题文件导入和实际系统选择器验收，复用现有 Settings 规则；发现的 CSS 开头 BOM 呈现问题已先在旧包复现，再独立修复，见[接续交接](./handoffs/2026-10-30-android-theme-import.md)。PR #49 已合入 `4cef074c`。独立原生设置面板保留为候选，排序让位于 Reader 规则独立性和宿主边界；当时没有批准整页替换、渲染器或数据库迁移。

## 原生界面前置的当前顺序

[第 1–13 项共享规则](./design/native-shared-logic-inventory.md)已接入应用。先复核现有宿主上的输入、退出和数据保留，再按具体复用需求讨论原生控件。以下是提取前的历史步骤。

### 已完成的前置步骤

Reader 读取恢复后旧错误提示残留已通过 PR #57 合入 `df531fcc`，见[复现与修复](./handoffs/2026-10-31-reader-reread-recovery.md)、[主线交接](./handoffs/2026-10-31-reader-recovery-merge.md)。Settings 的草稿、逐字段保存及异步回填已完成本地有界整理：去除保存策略经组件模块引用校验的依赖，分离回填决定与 Signal 发布，并直接编译同一生产规则。当前未确认新的运行缺陷；实现与验收见[本批交接](./handoffs/2026-10-31-settings-rule-boundary.md)，后续 Web 补验、复审与整合进度见[复审记录](./handoffs/2026-10-31-settings-review-merge.md)。

PR #60 已合入 `2571f56a`。11 月 2 日核对设置主题导入与预览时，文件选择、导入归属和结果映射已有明确边界，详见[宿主入口评估](./handoffs/2026-11-02-settings-theme-host-assessment.md)。12 月 3 日按多端分工提取了主题预览值与所有权、Reader 标记回执去向和列表卡片解析，见[共享规则契约](./design/native-ui-preparation.md#多端分工与三个共享规则2026-12-03)。下一项原生视图候选仍是独立设置面板，设计时须说明预览如何作用于现有界面，以及取消和关窗时如何恢复。

`preferenceOrdering` 的历史 CI 超时已通过后续被动观测捕获完整反例，并单列修正测试的完成门禁；当前进度见下方[偏好保存顺序](#偏好保存顺序的-ci-不稳定点)，早期未复现记录保留原日期语义。

Reader 已完成普通状态/reducer、图片状态与 Dioxus 装配分离，读取准入和回执归属复用同一规则；同一生产源码的无框架编译与现有宿主回归见[本批交接](./handoffs/2026-10-30-reader-rule-boundary.md)。保持唯一状态来源，现有 session/runtime 的任务执行部分仍属于当前装配。

Reader 图片激活、dialog 焦点/滚动、快捷键桥接及卸载入口已集中到所属 `webview/` 适配模块，现有状态、JS 内容与任务作用域保持不变，阅读位置复用共享入口；实际 Windows、Android 真机和正式 Web 的基线/候选已通过，见[本批交接](./handoffs/2026-10-30-reader-host-boundary.md)。这是当前 Dioxus/WebView 的明确替换位置，不能写成全部装配已脱离框架。

Reader 快捷键定义已单独去重：普通 Rust 持有绑定与导航属性，宿主由其生成配置并共用同步过滤，保留捕获/冒泡两阶段的 `defaultPrevented` 差别和原监听作用域。Windows、Android 真机与正式 Web 的基线/候选回执见[本批交接](./handoffs/2026-10-30-reader-shortcut-definition.md)，没有推广为全应用键盘框架。

后续审查进一步修正了模块归属：共享规则与脚本生成归 `ui/reader_shortcuts/`，页面专用 hook 留在 Reader 内部，消除阅读位置对页面的反向依赖和页面经全局 hook 返回自身的依赖。规则、JS 与监听生命周期保持原样，见[归属调整回执](./handoffs/2026-10-30-reader-shortcut-cohesion.md)。

PR #50–#52 已按顺序合入 main `dbbaf390`，合并树与各自已验证 head 相同，见[整合交接](./handoffs/2026-10-30-reader-integration.md)。正文内容、图片地址、锚点有效期、HTML/CSS、复制、IME 和无障碍的[兼容契约](./design/reader-rendering-boundary.md)已按源码核实。

10 月 31 日的正文选择归属已通过 PR #54 合入 main `465fead9`，消除 runtime 对页面 `support.rs` 的引用；独立检查扩至 35 项并调用同一生产函数与真实清洗，结果见[正文选择交接](./handoffs/2026-10-31-reader-body-boundary.md)与[主线回执](./handoffs/2026-10-31-reader-body-merge.md)。后续以实际复用阻碍决定下一步，候选渲染器仍须单独证明兼容性。JS 行数、拆文件数量和测试不开窗口都不能单独作为完成标准；不新增通用 UI 框架、crate 或全局 Host trait。

## 偏好保存顺序的 CI 不稳定点

PR #54 的实现提交 `97d75438` 再次遇到既有 `preferenceOrdering` 超时：两笔 workspace PUT 均收到 HTTP 200，随后浏览器报告 `net::ERR_ABORTED`，最终请求没有 `requestfinished`。失败发生在 Reader 场景前，偏好实现与测试均未被本批修改。Windows Chrome 149 原场景、Chrome 155 加 150 ms 受控延迟的场景均未复现；CI 使用 Linux Chrome 156，不能据此排除平台差异或认定产品已修好。原始失败、重跑结果与证据见[PR #54 交接](./handoffs/2026-10-31-reader-body-boundary.md#pr-54-核验2026-10-31)。

独立 [PR #55](https://github.com/Develata/RSS-Reader/pull/55) 先增加被动观测，随后在 `afb57356` 的 CI 捕获完整反例：原 reader 已读完 `true` 和 EOF，取消时也已完成，但 DevTools 不再报告 `requestfinished`。现已单列修正测试门禁并合入 main `79d8711d`，精确匹配最终 PUT 的 payload 与完整布尔响应；保留真实持久化、重载断言和 15 秒上限，产品保存行为不变。普通工具测试 14 项、Windows 浏览器适配反例 10 项和正式 Web 18 场景通过，最终 PR head 与本地覆盖见[修复交接](./handoffs/2026-10-31-workspace-response-fix.md)，合并后的新检查和下载产物单列于[主线回执](./handoffs/2026-10-31-workspace-response-merge.md)。该签名的测试假阴性已修正，不代表所有偏好保存问题均已排除。

合并后审查在 `c2f8cca3` 另复现了测试假阳性：提前取消 reader 会产生 `done=true`，旧观察器可能把布尔前缀当成完整响应。修正已通过 PR #56 合入 main `b5b072b1`，补充取消事实和 13 项真实浏览器正反例，产品保存实现未改；复现与完整工作区回归见[审查交接](./handoffs/2026-10-31-workspace-response-cancel-review.md)，合并后新检查和产物见[主线回执](./handoffs/2026-10-31-workspace-cancel-merge.md)。这与上面已合并的 DevTools 完成事件假阴性分别留证，均不再是待整合的测试修正。

## 移除旧列表密度参数

界面已统一使用默认间距。原计划在 0.3.x 删除的参数在 v0.5.2 仍保留，见[旧版设置升级复验](./handoffs/2026-12-31-v052-release.md)。配置、存储、API 和 CLI 暂时保留 `list_density`，UI 不提交也不预览该字段。移除涉及旧库与导入兼容，待迁移验证后再确定版本。参见[当时的交接](./handoffs/2026-10-30-density-retirement.md)。

移除前须满足以下条件。


- 删除 `ListDensity`、`UserSettings.list_density`、`SettingsPatch.list_density` 及补丁合并、序列化和导出入口；CLI 删除 `--list-density`。旧 API/CLI 参数不保留永久别名。
- 更新配置包版本 / schema、示例、契约测试与文档，明确旧配置格式的支持范围。`deny_unknown_fields` 仍有效，不通过全局放宽反序列化来掩盖契约变化。
- 旧资料库在升级边界一次性处理 JSON 中的旧键，保留其余偏好与所有订阅、文章；版本化草稿也须消费旧键或明确淘汰。相应备份、导入、回退验证随迁移一并完成。
- 删除固定 `data-density="comfortable"` 属性及为旧字段保留的 UI 草稿过滤 / 兼容测试；主题以 `.app-shell` 与布局选择器为入口。验证更新后的 API、CLI、配置导入导出及 Web/原生宿主。

以上是获批的参数退役范围，不扩大为重做 Settings 或全局存储迁移。

## 持续维护事项

| ID | 顺序 / 类型 | 当前事实与边界 | 下一步与完成标准 |
| --- | --- | --- | --- |
| M01 | 具体慢点已修 / 持续防护 | [本轮实现](./handoffs/2026-10-28-parse-image-performance.md)通过本地 html5ever 小补丁修复大标签属性去重，将 Marker 纳入计量，并提前检查长格式化属性。固定进程基准、6 篇快照、MathML 与输出哈希见[当前实测](./testing/evidence/2026-10-28-parse-image/README.md)。单 token 内部仍不可中断，不构成全链路复杂度证明。 | 继续观察正常正文误拒与未覆盖形状；更强取消必须有独立设计和成本证据。新不可信任意语料用有硬超时的隔离工具；当前固定 probe 不承担 fuzz runner。升级依赖时核对本地补丁，不能扩大超时或关闭消毒。 |
| M02 | 本轮调度与载荷修复 / 规模观察 | [图片模块](../crates/rssr-infra/src/local_backend/image_localization.rs)已从宿主组合中拆出，排队只保存指纹等元数据，执行时逐篇读正文；失败/取消也推进轮转。保留 5 次/180 秒/2 并发，每个任务最多 256 条、256 KiB 元数据，全队列最多 64 个订阅、8 MiB 元数据；本地 HTTP + SQL 测试覆盖前五篇失败、第六篇成功及陈旧写回。[完整边界](./design/reader-processing-budgets.md)。 | 已复核地址改变、正文省略及输出超限后的重试。[144 篇实测](./testing/evidence/2026-12-31-feed-response/README.md)排队计费 48,528 字节。继续观察队列饱和、重启和游标淘汰；304 不产生新候选，本轮没有持久续排。仍为含 HTML 的刷新文章计算紧凑候选，以保留失败重试；若收敛为仅变更条目，须先解决重试语义。保持身份检查，不另建业务状态镜像。 |
| M04 | 专项验收 / 旧库导入 | [v0.5.1 → v0.5.2 正式 APK](./handoffs/2026-12-31-v052-release.md)已在隔离模拟器覆盖升级。已有 Windows 正式旧版本导入及 v0.2.0 升级证据；`67e1c2c2` 真机 debug 测试使用新库，v0.2.1 模拟器使用预置 Windows 单库夹具。正式包真机覆盖升级、真实旧 Android 数据目录搬迁和旧双库导入仍未验证。早期 v0.1.0–v0.1.6 的真实官方库、macOS 数据目录搬迁、超大库资源占用也不能由合成夹具推定。 | 在隔离副本上逐一记录旧包与数据库身份、导入报告、双向数据对照、源文件保留、磁盘占用和中断结果。未发布 schema 0008/0009 不加入支持范围。依据[升级验收](./testing/native-upgrade-verification.md)与[架构决策](./design/v0.2-architecture.md)。 |
| M05 | 读路径已修 / 刷新写入优化已发布 | 2026-11-12 用生产 SQL 在 5 万 / 25 万篇夹具上测了全部筛选组合：未限订阅列表原先全量排序、归档计数与订阅未读数原先逐行读全部文章，已由迁移 0003 的覆盖索引与固定连接顺序修复（全部文章都已归档等无匹配情况下，列表仍要扫完排序索引并逐篇读行，25 万篇约 192 ms），见[测量证据](./testing/evidence/2026-11-12-storage-queries/README.md)。同一测量的全部计划（含候选变体）里 `idx_entries_title` 与 `idx_entries_feed_published` 从未出现，其余历史索引都有计划在用；[v0.5.2 刷新写入](../crates/rssr-infra/src/store/refresh.rs)对未变化的索引跳过 UPSERT，仍独立核对提供的源正文哈希，发布订阅状态。 | [第一阶段实测](./testing/evidence/2026-12-31-refresh-writes/README.md)覆盖 5 万、25 万篇下的刷新、WAL 文件长度与同库收藏耗时。[双轮对照](./testing/evidence/2026-12-31-refresh-unchanged/README.md)显示重复和混合响应少写，[后续对照](./testing/evidence/2026-12-31-refresh-directory/README.md)去除两次全源计数后，同机四源全新增及全改标题耗时均下降。继续关注小正文改写开销与多连接缓存。删索引前仍须逐条复核全部查询计划，不改已发布迁移。 |
| M06 | 持续维护 / 上游与本地补丁 | [url 补丁](../vendor/url/PATCH.md)仍接入；本轮新增 [html5ever 补丁](../vendor/html5ever/RSSR-PATCH.md)。2026-10-28 读取到 rust-url #1163、feed-rs #301、html5ever #796/#801 仍 open，html5ever 0.40.1 发布源仍保留所修热点；这些状态会变化。 | 更新依赖时重新核对修复是否进入发布版；按各补丁说明跑上游与仓库 canary，html5ever 还需 wasm/MathML 回归。feed-rs、quick-xml 或 Rust 升级需重核 [feed_structure](../crates/rssr-infra/src/feed_structure.rs) 的估算前提。不能因“上游 issue 关闭”就直接删本地防护。 |
| M07 | 按变更补验 / 真实交互 | [v0.5.2](./handoffs/2026-12-31-v052-release.md) 六端自动化通过。H01–H06 未执行。 | 按[覆盖矩阵](./testing/release-ui-coverage-matrix.md)逐项记录真实设备上的读屏、边缘操作、实体键盘与中文输入法反馈。 |
| M08 | Android 输入与退出 | [首轮](./handoffs/2026-12-31-phase1-reliability.md)、[追加复验](./handoffs/2026-12-31-refresh-unchanged.md)和[双版本模拟器](./handoffs/2026-12-31-refresh-directory-quality.md)保留原判。[API 37](./handoffs/2026-12-31-v052-preflight.md)按应用 PID 过滤会遗漏输入法进程的隐藏完成记录。[真机复验](./handoffs/2026-12-31-directory-resize-android.md)发现同 PID 的旧 WebView 沙箱记录，已修正采集器。 | 非空查询先回焦，移层后在视口仍收缩时按下并命中原段。按输入法、包名、请求标识与时间核对 IME 日志。分别追踪两类崩溃，按主进程名、PID、UID、任务和延迟日志核验退出。 |
| M09 | 全文源容量与资源占用 | [本地实测](./testing/evidence/2026-12-31-feed-response/README.md)复现了正常全文源超过 8 MiB。添加和刷新共用 32 MiB 解压及转码上限，大响应轮流处理。网页发现保留 8 MiB。 | 在低内存实体机上观察多源刷新、文章打开和超限恢复。跟踪正常全文源的增长与误拒。解析模型、图片队列和下载各有独立预算，不能用响应大小替代进程内存测量。 |
| M10 | 列表缩窗与目录切换 | [正式包对照](./handoffs/2026-12-31-v052-release.md#css-补充检查保留首轮失败)记录了两版共 15 次短暂异常。[三引擎](./handoffs/2026-12-31-directory-resize-android.md)、[系统 WKWebView 与 Android WebView 124](./handoffs/2027-01-01-directory-resize-review.md)已验证窄屏立即释放 208 px。 | 复核不支持容器样式查询的旧版本。另追踪[短边改变引起的 Activity 重建](./handoffs/2027-01-01-android-window-resize.md)，补验系统分屏和折叠屏。 |

## 已关闭或已被当前架构替代

下面的“关闭”针对所列旧问题，不扩大为整个模块无缺陷。原始 handoff 保留当时语义，不回写历史测试结论。

| 旧事项 / 来源 | 当前处置与证据 |
| --- | --- |
| M03：v0.2.1 正式产物身份与发布 | [正式发布记录](./handoffs/2026-10-28-v0.2.1-release.md)固定 tag/source、14 个附件 SHA256、APK/AAB 版本与证书；正式 Windows 单库升级、Android 模拟器正式包覆盖安装及初始化通过。Android 真机签名升级、真实旧库搬迁与更广交互仍留 M04 / M07；不扩大关闭范围。 |
| 大量 `feed_ids` 超过 SQLite 参数上限；[10-01 修补](./handoffs/archive/2026-10/2026-10-01-post-audit-repair.md) | [entries.rs](../crates/rssr-infra/src/store/entries.rs) 用一个 JSON 参数及 `json_each`；[契约测试](../crates/rssr-infra/tests/test_library_contracts.rs)覆盖 40000 个来源 id。旧的逐项 bind 风险已移除。 |
| 刷新乱序、删除后同 URL 重加的 ABA、清理失败遗留正文；同上 | [refresh.rs](../crates/rssr-infra/src/store/refresh.rs) 使用持久票据与 generation；[票据测试](../crates/rssr-infra/tests/test_library_refresh_tickets.rs)、[原子性测试](../crates/rssr-infra/tests/test_library_persistence_atomicity.rs)覆盖多连接、重新激活和陈旧提交。单库删除事务消除了旧双库的孤儿清理窗口。 |
| `FeedRepository` 批量写入有非原子的默认后备；同上 | [repository.rs](../crates/rssr-domain/src/repository.rs) 将批量端口作为必需实现；[配置交换契约](../crates/rssr-infra/tests/test_library_config_exchange_contract_harness.rs)验证批量写入失败整体回滚。 |
| BrowserStore 正文配额、全片写放大、Web Locks、浏览器 WebDAV 副本；[10-09 审计](./engineering-audit-2026-10.md) | 正式 Web 经服务器 `HttpBackend`；Pages 为共享 SQL 的内存 SQLite、每次加载重建。旧 BrowserStore 已删除，不为旧架构继续设计 IndexedDB 迁移；浏览器设备偏好与设置草稿仍有各自职责。见[架构](./design/v0.2-architecture.md)。 |
| `/feed-proxy` 的真实 304 路径；[10-07 整合](./handoffs/archive/2026-10/2026-10-07-feed-proxy-main-integration.md) | 旧代理入口已退役；现行服务端抓取与 API 契约见[阶段 C 实施计划](./design/v0.2-phase-c-plan.md)。不把旧代理的未验收项转成修复已不存在端点的任务。 |
| SQL 校验和依赖 CRLF/LF；[10-09 修复](./handoffs/archive/2026-10/2026-10-09-audit-fixes.md) | [migrate.rs](../crates/rssr-infra/src/store/migrate.rs) 对当前迁移规范化换行；[import.rs](../crates/rssr-infra/src/store/import.rs)核对已发布旧前缀的换行形式。设备和真实旧库覆盖仍列 M04，不混为一个“全部升级通过”。 |
| `url` 根路径点段反扫、JSON Feed 作者与 Media RSS 复制放大；[10-21 防护](./handoffs/archive/2026-10/2026-10-21-untrusted-url-guard.md) | url 已有本地补丁；当前 [feed_structure](../crates/rssr-infra/src/feed_structure.rs) 已覆盖 JSON 作者继承/比较与 rating 传播，[响应边界测试](../crates/rssr-infra/tests/test_feed_response_limits.rs)有相应反例。旧“JSON 不预检”结论已过时；依赖模型仍需维护，见 M06。 |
| `<picture>` 重复写 data URL 导致正文放大；[C4 记录](./handoffs/archive/2026-10/2026-10-19-v0.2-phase-c4.md) | [live_display.rs](../crates/rssr-infra/src/html/live_display.rs)改写前计算 allowance，逐项累计，超限保留原文；`localized_rewrites_cannot_multiply_one_image_without_bound` 已有回归。data URL 的常规存储成本仍存在，不等于此放大缺陷未修。 |
| C4 Ubuntu CI / 独立复审、C6 四平台包、v0.2.0 发布尚未完成；[10-22 整合](./handoffs/archive/2026-10/2026-10-22-branch-integration.md) | 后续[10-23 整合](./handoffs/archive/2026-10/2026-10-23-integration-merge-pages.md)与[v0.2.0 发布](./handoffs/2026-10-23-v0.2.0-release.md)已有对应完成证据。新版本不能沿用旧包身份，见 M03。 |
| 无 Android 真机、目录箭头和间距待同步、Windows wasm-opt 阻断 | 后续[原生与 Penpot 专项](./handoffs/2026-10-28-release-readiness.md)及[wasm-opt 修复](./handoffs/archive/2026-10/2026-10-27-wasm-opt-release-build.md)已补齐所列范围；其余设备与全量设计检查仍按 M07 判断。 |

## 保留的契约与暂缓方向

- 多浏览器 / 多进程并不共享一套 UI 操作序列；返回“结果未知”后重新读取，不自动重放写入。设置补丁、配置指纹、刷新票据各自解决明确的一致性问题，不承诺任意操作全局串行化。现行依据是[架构](./design/v0.2-architecture.md)与[命令契约](./design/frontend-command-reference.md)。
- 旧库导入保留源文件、拒绝未知开发 schema；回退须恢复配套备份。SQLite 单库的写锁争用、创建锁等待上限、强杀后的恢复边界是已记录的设计代价，不作为“待恢复双库”的理由。
- 自写有界 feed 解析器、图片改为内容寻址文件等方案需要独立设计与成本验证；本轮只整理证据，没有批准新增 crate、存储迁移或职责重分配。
- 历史交接里的“未 push / 未发布 / 待评审”先查后续交接和提交，不机械复制到本页；旧绝对路径和旧工具版本不作为当前运行指令。

## 维护方式

新增或关闭事项须补当前源码与可回读证据，注明实际测试平台。优先更新对应长期契约，再更新本页和 handoff。关闭一个已复现输入不代表关闭整个风险类别；暂缓也不等于完成。
