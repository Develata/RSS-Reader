# 原生端可复用的 Rust 逻辑清单

盘点基线为 2026-12-05 的 `main`，提交 `fcbc09d1`。范围为一个共享入口与下表 13 项。基线描述保留当时的七个 crate，表中链接随现有实现更新。第一个使用者就是现有 Dioxus 应用。这样以后做 Kotlin、Swift 或 Rust 原生界面时，团队只需为同一组行为接新视图。

**2026-12-16 复核。** [现有 13 项的共享 Rust 入口](../handoffs/2026-12-15-presentation-finish.md)已接入应用，独立 Cargo 程序可以调用。第 13 项同时补齐目录与窗口投影、订阅请求和离页回执、读取失败提示等遗漏。候选 `309e3cfc` 补齐 [Windows 原生验收](../handoffs/2026-12-15-windows-shared-closeout.md)后，[六端本地自动化重放](../handoffs/2026-12-16-presentation-matrix-replay.md)通过 60/60。H01–H06 人工实机均未执行，跨语言桥接和新渲染器仍须各自验收。

## 盘点基线已经提供什么

| 当前入口 | 已有能力 | 新端怎样使用 |
| --- | --- | --- |
| `rssr-domain`、`rssr-application` | 文章和订阅身份、查询与标记、浏览偏好的字段补丁、订阅改址、设置、配置包、同步冲突和刷新票据 | 延用现有用例和仓储边界。例如自动拉取会删除接收库的文章时，由现有用例保护本地库，直到用户明确确认。 |
| `rssr-api`、`rssr-infra` | 类型化的 `Backend` 和错误、SQLite 事务、订阅发现与解析、OPML、正文净化、图片本地化、WebDAV、进程内与 HTTP 后端 | 原生使用本地后端，正式 Web 经同源服务访问资料库。Pages 演示沿用它自己的能力限制。新视图直接消费同一套结果。备份、旧库导入、后台图片与配置同步继续由现有库负责。 |
| `rssr-app` 内已有普通 Rust 模块 | 列表分组和完整目录、阅读状态和快捷键、订阅与设置的状态更新、虚拟窗口、下拉判断、阅读位置恢复等 | 现有独立测试能直接编译生产源文件。Cargo 只为应用声明了可执行目标，关闭默认特性后仍有 Dioxus 和路由依赖。另一个 Cargo 包目前无法把这些界面规则作为库导入。 |
| 平台与部署代码 | Android 的返回与文件选择，桌面窗口、外链与文件，浏览器认证、焦点、布局、滚动和设备存储 | 继续使用各自的系统接口。基线中没有 Swift 宿主，因此已有测试不能作为 iOS 或 Swift 调用的验收。 |

盘点覆盖七个 crate 的 `src/` 和 Android 应用源码，包含 276 个 Rust、9 个运行时 JavaScript、1 个 Kotlin 文件。核对了六条路由、四个功能工作区和五类命令。逐文件表包含测试模块，文件数衡量扫描覆盖面。构建脚本、主题资产、SQLite 迁移与验收工具分别按其现有契约使用。逐项核对重点为下表中的生产调用路径、对用户可见的分支以及宿主操作。[逐文件归属](../testing/evidence/2026-12-05-native-sharing/source-map.tsv) · [路由](../../crates/rssr-app/src/router.rs) · [命令](../../crates/rssr-presentation/src/commands/mod.rs) · [实测与复跑方法](../handoffs/2026-12-05-native-sharing-inventory.md)

## 一项前提与十三项工作

**共用入口。** 现有应用和独立 Cargo 工程都依赖 [`rssr-presentation`](../../crates/rssr-presentation/src/lib.rs)。默认特性只提供同步规则，用例结果、正文和命令分别按需启用。资料库与任务、路由对象、信号和控件各自保留原有归属。各批次共享接口见[宿主与库的分工](./native-ui-preparation.md)。

| 工作项 | 共享范围 | 共享决策与宿主分工 | 行为验收示例 |
| --- | --- | --- | --- |
| 1. 文章目录定位与重置 | 全量目录跨页复用、分组顺序、跟随与手动展开、变高窗口 | 普通行和虚拟行共用目标解析与页码。明确区分卡片查找、目录的严格下标与 ID 校验、分支内按 ID 揭示行。提取“什么变化应重置”和跨页目标是否仍有效。列表布局已提交、目标节点仍在场由适配器在滚动前检查。[目录模型](../../crates/rssr-app/src/pages/entries_page/directory.rs) · [行高与窗口](../../crates/rssr-presentation/src/directory/window.rs) · [虚拟行适配](../../crates/rssr-app/src/pages/entries_page/directory/virtual_articles.rs) | 长目录点末篇到正确页。只换订阅摘要或隐藏再打开能保留手动展开。分组、日期偏移、页大小或顺序改变后更新目录。途经第三页再返回，旧请求不能恢复。 |
| 2. 列表查询、筛选与选择 | 分组、分页、卡片、选择范围、来源草稿、筛选提示与请求代次 | 统一全库和单订阅范围、首次打开与返回的页码、归档分界的采样时机、来源搜索中的批选、全选混合态与清除动作。把卡片标签和动作可用性随结果交给壳。[列表与目录投影](../../crates/rssr-presentation/src/article_list/projection.rs) · [列表入口](../../crates/rssr-app/src/pages/entries_page/mod.rs) · [列表操作](../../crates/rssr-app/src/pages/entries_page/facade.rs) · [来源草稿](../../crates/rssr-presentation/src/article_list/source_draft.rs) | 同名来源按 ID 区分。清除时清理搜索与对应偏好，跨页选择和受筛选的选择范围与现行一致。重复绘制不会重新生成归档分界。 |
| 3. 文章写入与浏览偏好队列 | 单篇与批量标记、等待中的字段赋值、偏好回填和离页回执归属已进入共享 Rust。 | 宿主在原页面存活时发布结果，离开后执行全局通知和重读。资料库保留字段事务，宿主保留与订阅改址共用的排序锁。[文章写入](../../crates/rssr-presentation/src/article_writes.rs) · [浏览偏好](../../crates/rssr-presentation/src/browsing_preferences.rs) · [回执归属](../../crates/rssr-presentation/src/write_receipts.rs) | 两页分别保存都生效。翻页时标记原文章保留新页勾选。重新打开同一路由后，旧回执只进入全局。[本批交接](../handoffs/2026-12-06-article-write-queues.md) |
| 4. 阅读器动作、正文和消息 | 共享库提供文章信息、原文链接、正文与消息、图片查看状态、快捷键映射、同订阅与未读导航、标记写入准入、重读时机和访问归属 | 宿主负责本地时间、外部打开、实际图片源、焦点、导航、首读、重读和资源任务。[阅读会话](../../crates/rssr-app/src/pages/reader_page/session.rs) · [阅读呈现](../../crates/rssr-app/src/pages/reader_page/facade.rs) · [正文契约](./reader-rendering-boundary.md) | 没有下一篇未读时保持该动作的现有行为。退出再开同一篇，旧图片和标记回执不能修改新访问。普通状态仍只向辅助技术播报，错误和未知结果维持原有可见性。 |
| 5. 阅读位置、快捷键与下拉刷新 | 共享库按访问和页码恢复位置，映射阅读快捷键，并按触点历史、嵌套滚动余量和刷新状态判断是否受理下拉。 | 宿主测量视口和触点、识别输入环境，执行滚动、焦点、导航与刷新任务。[位置控制器](../../crates/rssr-presentation/src/reading_position.rs) · [快捷键](../../crates/rssr-presentation/src/reader/actions.rs) · [下拉手势](../../crates/rssr-presentation/src/pull_refresh.rs) | 锚点消失时将原坐标限制到有效范围，用户主动滚动后停止校正。输入法组合不触发快捷键。嵌套区域可消费移动或刷新中再次下拉时不发起刷新。 |
| 6. 订阅发现、编辑、导入与刷新 | [共享订阅规则](../../crates/rssr-presentation/src/subscriptions.rs)管理发现、编辑、刷新、删除与配置覆盖的互斥确认、配置和 OPML 的在途请求与草稿保护。 | [宿主](../../crates/rssr-app/src/pages/feeds_page/session.rs)执行请求、持锁、计时并按原页面派发。配置指纹校验、OPML 解析和事务沿用后端。 | 切换操作、改写输入或配置指纹变化使确认失效。重复提交只执行一次。迟到导出不改写新草稿，离页配置导入只更新全局。过期候选和提示不覆盖新内容，刷新失败保留上次成功时间。 |
| 7. 设置草稿、加载与保存 | [共享设置会话](../../crates/rssr-presentation/src/settings.rs)持有逐字段编辑、数值输入、读写凭据、保存按钮与回执规则。 | [宿主](../../crates/rssr-app/src/pages/settings_page/session.rs)采集输入、发布预览、持有任务并交回原请求的结果。保存与实际下载互斥。设置服务沿用原补丁和存储校验。 | 数值留空不写入空值，保存沿用上次有效编辑。保存期间再编辑同一字段，成功、失败、结果未知、迟到读取都不能抹掉新值。 |
| 8. 主题预览、预设与文件操作 | [主题规则](../../crates/rssr-presentation/src/theme.rs)与[设置会话](../../crates/rssr-presentation/src/settings/theme.rs) | 共享预览归属与撤销、当前和历史主题识别、导入准入与失效、点击时冻结的导出原文和反馈。宿主保留[异步任务](../../crates/rssr-app/src/pages/settings_page/themes/theme_io.rs)、[选择器和字节读写](../../crates/rssr-app/src/pages/settings_page/themes/theme_file_io.rs)、控件及绘制。 | 旧页面不能更新或关闭新预览，迟到文件不能改写新编辑或提示。保留原文和换行，区分首 BOM 的导入与呈现。Android 在读取时拦截超限文件，Web 和桌面沿用显式保存时的大小检查。 |
| 9. WebDAV 设置与同步交互 | [共享设置会话](../../crates/rssr-presentation/src/settings/webdav.rs)管理会话输入、下载确认、保存互斥、档案请求和传输回执。 | [宿主](../../crates/rssr-app/src/pages/settings_page/sync/session.rs)把已选目标交给[现有配置用例](../../crates/rssr-application/src/import_export_service/remote_sync.rs)，执行命令、计时、重读和通知。档案读写与设置保存各有自己的准入规则。 | 换地址必须重新确认下载。后台同步若将清掉本地旧文章，原文与标记保留至明确确认。离页时已受理的传输继续，已保存的密码不会回填到档案摘要，调试输出会遮蔽密码。 |
| 10. 导航、搜索、启动与返回 | [共享导航](../../crates/rssr-presentation/src/navigation.rs)统一六种目的地、启动结果、首页动作、顶栏与搜索词恢复。[返回策略](../../crates/rssr-presentation/src/navigation/back.rs)决定列表浮层优先级、历史与回退、首页退出确认。 | [路由](../../crates/rssr-app/src/router.rs)负责路径映射，[顶栏](../../crates/rssr-app/src/ui/shell.rs)负责设备偏好与焦点适配，[移动宿主](../../crates/rssr-app/src/hooks/use_mobile_back_navigation.rs)执行系统返回、计时与结束任务。 | 全局文章页点首页刷新，单订阅页点首页去全局列表。首次查询就用设备搜索词。返回优先交给页面浮层，只有支持退出确认的宿主在首页处理两次系统返回。 |
| 11. 全局刷新、重读、通知与恢复 | [共享外壳](../../crates/rssr-presentation/src/shell.rs)决定 200 ms 重读合并、手动刷新准入和结果归属、通知寿命、启动同步、设置读取与错误恢复。 | [宿主](../../crates/rssr-app/src/ui/shell.rs)监听事件、执行命令、计时、发布代次并绘制。[错误适配](../../crates/rssr-app/src/ui/recovery.rs)接收后端分类。[草稿](../../crates/rssr-app/src/ui/drafts.rs)负责标签页存储和中止导航。 | 同一窗口合并一次。立即重读覆盖旧等待，旧超时不清新提示。未知结果不重放写入。保存草稿失败时留在原页。 |
| 12. 命令执行与页面结果分派 | [共享命令与回执](../../crates/rssr-presentation/src/commands/mod.rs)提供五类命令、带动作的错误和页面意图。 | [执行入口](../../crates/rssr-presentation/src/commands/runtime/mod.rs)接收后端引用或打开失败的原始错误、命令及宿主的时间转换函数。宿主负责[开库](../../crates/rssr-app/src/ui/runtime/backend.rs)、启动目的地到路由的映射、任务归属及发布。 | [命令轨迹](../../crates/rssr-app/src/ui/runtime/characterization.rs)保留结果次序、失败原因及可见文字。启动失败同时返回错误和全部文章目的地。重读不启动任务、不写入。 |
| 13. 时间、动作标签与结果文案 | [日期和时间](../../crates/rssr-presentation/src/datetime.rs)、卡片与阅读动作、辅助公告、订阅确认、同步报告、[CLI 与 GUI 共用的结果文字](../../crates/rssr-presentation/src/results.rs) | 宿主按文章时刻提供偏移，绘制、播报、处理输入并决定输出流和退出状态。[订阅快照用例](../../crates/rssr-application/src/feeds_snapshot_service.rs)只给调用方选出的失败按 ID 补名。GUI 保留条数和字节上限，[CLI](../../crates/rssr-cli/src/main.rs)保留全量和换行。 | 半小时时区、夏令时和跨午夜的卡片与目录保持同一天。可见文字和辅助名称逐字对照。相同输入下 CLI 列出全部失败，GUI 的省略条数仍正确。 |

文件表中的“壳内规则”表示主要职责已有 Rust 实现，“含待抽规则”表示规则和控件或平台操作在同一文件，“库入口待开放”表示已有宿主能力可供使用同一平台的壳复用。目录查找的三种规则也分别保留，普通卡片按 ID 兜底，目录文章拒绝失配的全局下标，虚拟窗口在指定分支内揭示目标行。

一个功能可以分多次交付。第 3 项的偏好队列服务列表和订阅，第 12 项提供已有后端的调用入口，第 13 项随着各功能迁移各自的呈现规则。它们都不需要一份保存所有页面状态的全局对象。

库边界需要核对实际依赖。只使用目录的原生调用者应能编译并运行，依赖树里没有 Dioxus、WebView 或平台路由。目录、阅读动作和消息规则使用 `rssr-presentation` 默认特性。只取刷新与导入结果文字时启用 `results`，只消费命令和页面回执时启用 `command-types`。需要正文选择时启用 `reader-html`，复用 `rssr-infra::html`。执行五类命令用 `commands`，它同时启用前两者。原生构建启用该特性会一并编译 infra 的 SQLite 和 HTTP 依赖，单独使用目录或消息的构建应保持轻量。CLI 对共享呈现库只启用 `results`，不为格式化引入命令执行器。页面的选中状态、导航栈和资料库状态仍分别由现有的功能、宿主与仓储持有。[正文选择](../../crates/rssr-presentation/src/reader/body.rs) · [基础设施特性](../../crates/rssr-infra/Cargo.toml)

## 渲染与系统操作的分工

| 共享 Rust 输出 | 平台取得的事实与执行的动作 |
| --- | --- |
| 列表与目录的有序分组、稳定文章 ID、页码、活动锚点、可见窗口和操作是否可用 | 原生列表或 WebView 绘制行、测量真实行高、滚动与移动焦点。长目录给宿主当前窗口及稳定身份，避免每帧跨语言复制整棵树。 |
| 阅读内容的选择、净化和回退，资源处理结果、图片与阅读位置的状态 | 现有 HTML/CSS 和自定义主题仍是兼容契约。宿主负责字形与布局、选区、图片解码、实际打开的资源、辅助功能树与系统浏览器。将来复用 Rust 绘制时可接同一份内容，替换正文渲染器须单独验证主题、表格、公式、链接及锚点。 |
| 标准化动作、手势触发条件、按钮与公告内容、执行后如何更新状态 | Android 由 Kotlin 接系统手势、返回与文件提供方，iOS 由 Swift 接对应原生控件和生命周期。macOS 可先用 Rust 宿主，仅在所用系统能力需要时桥接 AppKit 或 Swift。桌面与 Web 各自负责焦点、输入法和同步取消默认行为。 |
| 操作由哪个页面或整个应用持有、过期回执是否丢弃、失败能否重试 | 宿主连接任务与页面或应用的生命周期，负责系统回调、时钟、文件、网络接入和最终使用界面的动作。浏览器的登录、构建版本检查和标签页存储沿用自己的实现。 |

以系统事件为输入时，Rust 只需要选择下一步所需的事实。例如长目录跳转可以在 Rust 中判定目标文章和目标页，而页面是否已经布局完成、焦点节点是否仍连接，要在实际滚动的那个宿主同步确认。[目录跟随](./entries-directory-follow.md) · [原生控件适配](./native-control-adapter-contracts.md) · [主题接口](./theme-author-selector-reference.md)

第 1 项的定位与重置于 `dcabbd12` 接入。`6cd5b7c6` 补齐[两种分组](../../crates/rssr-presentation/src/article_list/groups.rs)、全量目录缓存和变高窗口。宿主提供页面与行高事实，执行绘制与滚动。[目录共享契约](./entries-directory-follow.md#共享-rust-的定位与重置) · [独立调用示例](../../crates/rssr-presentation/examples/directory_navigation.rs)

## 实施顺序和完成条件

1. **目录定位与重置已验证。** 工作区外的普通 Cargo 工程可直接运行示例。正式 Web 核对了第 40 页定位、手动展开和第三页返回后的迟到回执，macOS 实际窗口在隔离资料库中从第 1 页定位到第 250 页。800 与 2,000 篇文章的两种分组完成了桌面和窄屏对照。[本批交接](../handoffs/2026-12-05-shared-directory-navigation.md) · [已有性能基准](../handoffs/2026-12-05-directory-pagination-timing.md)
2. **打通从列表到正文再返回。** 随第 2–5 项接入这些功能实际使用的第 10、12、13 项。覆盖筛选与清除、订阅改址后旧页保存、标记时切页、打开正文再返回。用已有命令调用轨迹比较写入和重读次数。
   列表查询、来源草稿、分页勾选、查询代次和阅读位置恢复已由现有应用和独立 Cargo 工程调用。筛选与清除、跨页勾选、阅读位置已在正式 Web 与 macOS 实际窗口复验。[本批交接](../handoffs/2026-12-06-list-reader-return.md)
   第 3 项共用文章写入的准入与完成顺序、偏好队列和离页回执归属。现有应用继续管理任务与来源改址的排序锁。[写入与回执契约](./native-ui-preparation.md#文章写入浏览偏好队列与回执归属)
   第 4 项的[正文与消息](../handoffs/2026-12-13-reader-body-status.md)、[动作与访问归属](../handoffs/2026-12-13-reader-actions.md)、[文章信息与图片查看](../handoffs/2026-12-13-reader-metadata.md)已由应用与独立 Rust 程序共用。两种宽度的正式 Web 和 macOS 隔离实窗已对照主线，覆盖同篇重开、旧图与标记回执。macOS 已核对系统播报请求，实际读屏听感、物理键盘和输入法待验。[本地验收](../handoffs/2026-12-13-reader-native-verification.md) · [阅读器契约](./reader-rendering-boundary.md)
3. **接入订阅、设置、主题和同步。** 第 6–9 项复用当前的仓储与同步用例。订阅命令通过 `commands::feed_request` 确定作用域，离页后由 `commands::finish_detached_feed` 按序交还设置和最终消息。设置、主题与同步的共用入口负责下载确认、回填、在途请求及迟到的文件选择结果。
4. **收齐全局壳并验收新端。** 第 10–13 项现由共享库处理启动目的地、前台重读、命令回执和动态反馈。每项由现有宿主实际使用、独立消费者可调用、联调覆盖该项原有的可见和辅助功能行为后标记完成。首个 Kotlin 或 Swift 宿主再核验跨语言的取消、回调顺序、数据拷贝与真实系统交互。

每批先更新对应的产品契约，再接代码。将同一组输入依次送入现有壳和共享入口，比对状态、顺序、内容、已接受的操作和回执。涉及布局、焦点或系统选择器时用实际宿主复验。本清单给出迁移范围，实施状态另随各批验证记录更新。
