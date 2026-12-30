# 前端命令与界面接口清单

## 目的

这份文档记录 RSS-Reader 当前对外公开的前端命令面、导航语义和稳定界面接口。

它回答的是“现在有哪些命令和接口可以长期依赖”，而不是“为什么这样设计”。功能边界与设计原则本身见：

- [功能设计哲学](./functional-design-philosophy.md)
- [Headless Active Interface 设计目标](./headless-active-interface.md)
- [UI Shell / Bus / Page Facade 边界](./ui-shell-bus-page-facade.md)

---

## 命令边界

原生界面之前的交互控制器、当前宿主适配职责及验证入口见[原生界面前置模块边界](./native-ui-preparation.md)。目录重置/回复和阅读快捷键规则已独立为普通 Rust 模块；没有新增业务命令或改变本文件的用户操作语义。

前端命令只覆盖以下四类能力：

- 订阅
- 阅读
- 基本设置
- 基础配置交换

超出这四类的命令，不应进入当前前端命令面。

同时，命令面应持续朝以下目标演进：

- 命令先于视图定义
- UI 只是命令的一个触发器
- CLI、快捷键与未来命令面板复用同一命令语义

---

自定义 CSS 编辑框由系统编辑器保留当前输入、选区和组词。文件导入、预设选择或资料库返回了不同的有效 CSS 时才替换编辑框内容。取消选择或收到迟到的文件结果时保留正在编辑的文本。

Android 的 edge-to-edge 窗口由宿主扣除系统栏与屏幕挖孔占用的区域，再把剩余 Insets 交给 WebView。固定阅读操作与设置保存按钮的视觉位置、无障碍边界和触摸位置共用该可用区域。

## 当前 UI 命令面

当前页面通过 `UiCommand` → `execute_ui_command` → `UiIntent` 连接统一用例；
CLI 直接复用 `AppUseCases`，不依赖 UI 命令类型。实现边界见
[UI Shell / Bus / Page Facade](./ui-shell-bus-page-facade.md)。核对日期：2026-09-30。

### 主题可排布的页面状态

界面状态沿用原有命令和读写范围。主题可选布局见[主题参考](theme-author-selector-reference.md#选择布局)。

- `toggle-entry-selection` 只控制本页显式选择模式。进入时可选零篇，退出时清空勾选，批量操作进行中不允许退出。默认勾选入口、点按区域、同页与跨页语义不变。
- 默认由 `open-source-filter` 打开来源弹层，`toggle-entry-options` 展开原生选项。主题选用统一面板时入口为 `toggle-entry-filters`。`filter-read` / `filter-unread` 和 `filter-starred` / `filter-unstarred` 各自切换，`toggle-archived` 即时生效。常驻的未读与收藏按钮和面板内的互斥项作用于同一个筛选。`toggle-source` 与 `toggle-all-sources` 只改草稿，`apply-source-filter` 应用，`cancel-source-filter`、`close-source-filter`、Escape 或系统返回放弃来源草稿。窗口变化不算一次用户选择。
- 列表目录的 `data-nav=locate-entry` 在原列表定位。阅读页按主题打开目录后，`data-nav=reader` 直接在当前来源范围切篇。进入时以实际生成所点卡片的列表快照为准，直达按路由和基础筛选重建并注明范围。关闭目录、切换列表或换库后不接收旧结果。详见[阅读目录边界](css-complete-shell.md)。
- 搜索会话和输入框是否常驻分开。焦点进入常驻输入框才开始输入，关闭搜索回到入口。组词和组合键中的 Escape 不关闭。搜索位于目录抽屉时，Escape、返回按钮、系统返回或点遮罩先结束搜索，再关闭抽屉。显式点击目录项或目录自己的关闭按钮仍执行相应操作。读屏、焦点、系统返回与输入的责任仍在宿主。
- 锚点测量保留默认参考线，排除已被可见浮栏完全盖住的目标。侧边栏只在实际遮挡时参与测量。导航、目录、筛选采用 CSS 计算出的形态，只有实际打开的模态对话框限制焦点。

### Home、搜索与阅读交互

顶部展开态为 `[R] [搜索图标] [RSS 图标] [齿轮图标] [收起箭头]`，Reader 最左侧增加返回图标。R 同时是 brand / Read / Home，没有独立“文章”导航按钮。

R 的可访问名称随实际动作变化：全局文章页为“Read / 刷新全部订阅”，其他路由为“Read / 首页”。`title` 在此基础上附加当前刷新反馈；名称变化不改变导航或刷新命令。

| 稳定接口 | Rust 语义 / 结果 |
| --- | --- |
| `data-action="activate-home"` | `Destination::action(NavCommand::Home)`：只有全局 `EntriesPage` 返回 `ManualRefresh`；其他路由只导航到全局文章页 |
| `data-action="refresh-all"`、首页下拉刷新 | 与 Home 再次点击共用 `AppShellState::manual_refresh` → `ShellCommand::ManualRefresh` → 既有 `RefreshPort` / application 刷新用例 |
| `data-action="toggle-search"` | shell 的 `NavMode::Normal / Search` 切换；与 `Collapsed` 共用单一状态，收起时搜索操作不展开导航 |
| `data-field="entry-search"` | 首帧恢复设备搜索词。输入即时更新标题查询，键入期间控件保留选区与组词。Enter 前往全局文章列表。无修饰且未组词的 Esc 关闭搜索并回焦。显式清除筛选替换输入框并清空查询 |
| `data-nav="feeds"` / `settings` / `back` | 纯导航；返回按钮和 Android 系统返回复用 history / fallback 策略 |
| `data-action="entry-page-previous"` / `entry-page-next` | 既有 Entries reducer 更新并限制页号，保持筛选和分组，滚至新页起点 |
| `data-action="open-reader-image"` / `close-reader-image` | `ImageViewerState::Closed / Open`，复用已渲染图片地址；Esc、背景或 Android back 同样关闭 |

手动刷新在 App scope 中运行，同步取得 in-flight 状态，连续 R、下拉和订阅页“刷新全部”不会重复创建批次。页面卸载不取消该任务。无论成功、失败或结果未知，完成时都立即推进资料库代次，覆盖待处理的[重读窗口](./native-ui-preparation.md#全局刷新通知与恢复2026-12-15)。列表、订阅和设置按原有归属重读。已加载的阅读页复核标记与相邻文章，正文加载失败时才走恢复路径。自动刷新由 `rssr_infra::local_backend` 的循环调度；其中共享的 `RefreshFlight` 让自动与手动的重叠请求等待同一轮结果，不改变阅读页加载语义。进行中任务被取消时，等待者收到错误，下一次请求可以重试；不缓存已完成的刷新结果。

订阅探测与刷新在 infra 共用 32 MiB 的响应限制，解压流及转码后的 UTF-8 文本分别计量。超过 8 MiB 前领取进程内独占名额，持有至本次解析完成。普通响应不申请此名额。HTML 链接发现仍限 8 MiB。超限走既有失败反馈并保留文章。每个订阅仍以一次事务提交，按实际插入行数报告新增。内容相同的成功响应仍发布校验器、票据和订阅刷新时间。文章索引和源正文都未变化时保留 `EntryRecord.updated_at`，只改源正文时同步更新文章时间。`EntryContent.updated_at` 只在正文记录（含来源哈希、本地化结果）变化时更新。详见[刷新存储规则](./v0.2-architecture.md#存储)。

默认样式在 Reader 中只通过 R 的进行中动画与成功、错误或结果未知的小标记显示刷新反馈，避免提示浮层盖住标题或正文；反馈期间 `manual-refresh-status` 的 live region 与 R 的完整 `title` 提示保留，其他页面显示文字结果。成功结果约 3 秒、错误或结果未知约 6 秒后由 App 级状态清除，避免页面切换后重现旧提示；旧计时器不能清除新一轮刷新。此呈现差异不改变刷新命令或任务生命周期。

文章列表的 `LoadEntries` 查询保持页面生命周期，并以页面内 generation 校验结果：只有最新发起的查询可发布列表、归档计数和状态，旧查询晚到的成功或失败都被丢弃，避免刷新与筛选切换交错时显示错误结果。该校验不改变写入命令或全局刷新任务的生命周期。

归档截止时间在查询范围、归档设置或刷新代次改变时计算，普通重绘沿用同一时间参数；勾选、目录展开／收起和同一结果集内翻页不触发列表重查。查询期间若已读、收藏或批量写入成功，查询结果视为可能过期：丢弃旧成功／失败并确保按当前范围重新查询，不能覆盖已保存的标记或重新插入已不匹配的文章。没有并发查询时，单条标记仍直接更新当前列表。

首次列表查询还需等待设置、工作区偏好和来源映射全部就绪，避免先按默认分页或筛选显示，再跳到保存的设置。页面内 `Pending / Loaded / Unavailable` 区分等待、成功和读取失败：失败后允许读取文章并保留错误提示，但不保存回退偏好覆盖原值；后续刷新可重试。Bootstrap 不订阅自身的完成状态，避免成功后重复查询来源；独立的 bootstrap generation 丢弃其旧成功和旧失败结果，不与列表查询互相失效。

文章列表只在用户明确操作时提交偏好字段。同库多个页面分别修改已读筛选、归档显示等不同字段时，两次选择均保留。相同字段采用最后受理的赋值，等待期间按字段组合，包括改回原值。「清除筛选」一次提交已读与收藏的“全部”和空来源集合；搜索、页码在页面处理，分组与归档显示沿用。来源换址与偏好写入都在资料库事务内完成，其他字段的保存不会写回旧地址。正式 Web 使用 `PATCH /api/v1/workspace` 并接收该事务实际保存的偏好，整份替换的既有 PUT 继续返回是否更改。载入、重读、回执和页面重绘都不产生写入。

单篇已读和批量操作后的补充读取走完整的 `Reread`：保留偏好读取失败期间用户选择的筛选，也不丢掉被其替换的在途设置读取。恢复读取本身不保存这些筛选。记住刚打开的订阅属于 App 写入，快速返回不会取消；迟到失败沿用全局提示。

下拉刷新仅在全局文章页启用。被动 DOM bridge 传递当前触点、剩余触点数、页面是否到顶、控件与选区事实，以及各层嵌套滚动区域合计是否还能向上或向下滚。`rssr-presentation::pull_refresh` 按 CSS px 判断手势，其他宿主先把坐标转换到同一逻辑单位。

- 页面在顶部单指起手。相对起点向下超过 8 px 显示“继续下拉刷新”，达到 80 px 显示“松开刷新”。相对起点向上超过 8 px，或横移超过 12 px 与向下距离中的较大者时取消。
- 相邻触点的纵向位移达到 0.5 px 时，按这一步的方向检查嵌套滚动。任一祖先还能消费这一步就取消，回拉也要重新判断。
- 松手时须无剩余触点，并用最终坐标重验上述条件。最终向下距离至少 80 px 才请求刷新。多指、离开页顶、控件操作、文本选择、刷新中、取消事件、缺失或非有限坐标均清除跟踪，直到下一次起手。

界面只订阅 idle / pulling / armed 阶段，刷新反馈复用 shell 的 refreshing / finished / error。没有字母 R 快捷键，也没有全局 `touch preventDefault`。

图片 bridge 仅对已消毒正文中的图片增加点击/键盘入口，不改变 sanitizer。Rust 持有 viewer 状态，原生 modal dialog 承担焦点约束和背景隔离；DOM 适配锁定并恢复滚动。正文、标题、metadata 的选择和复制沿用原生行为，带 modifier 的阅读快捷键继续放行；原生端 release WebView 允许系统右键菜单，不接管剪贴板。

Reader session 以 `entry_id + load_generation` 校验异步 UI 结果，切换文章再返回同一篇也不会接纳上次访问的迟到结果。图片本地化只更新缓存，不触发当前正文重载；下次打开文章使用新的本地引用，避免正文替换打断滚动、选区或图片查看器。

Reader 根节点的 `data-state` 由 Rust 中的当前文章身份、内容完成状态与错误共同决定：加载中为 `pending`，当前内容就绪后为 `loaded`，当前文章失败为 `error`。`aria-busy` 与 pending 同步；阅读位置的就绪判断复用同一状态，不能把“没有错误”直接当作“加载完成”。

位置记忆由 UI runtime 的 `reading_position` 管理，仅保留本次运行内的分页和坐标/锚点；没有 domain/application、数据库或 CLI 契约变化。列表只在初次加载成功后恢复分页，等待 presenter 与页码一致后才进行 DOM 恢复；主动筛选或翻页不会套用旧位置。以文章 ID 和视口偏移定位，找不到时回退到有效滚动范围内的原坐标。Reader 使用正文块锚点与偏移，顶部不因元信息高度变化而离开顶部。DOM bridge 提供测量、导航代次、时钟与用户输入事实，Rust 决定恢复、回退与停止，最多校正 2 秒；用户主动输入或导航会终止校正。图片 dialog 锁定滚动期间不记录临时坐标。

`rssr-presentation::reading_position` 独立承载保存集合与恢复规则，不依赖 Dioxus。只有保存集合在本次运行中共享；恢复状态和访问代次随每次适配器连接重建，避免重挂载后拒绝新消息。外层负责异步桥接、清理与 Android 返回前捕获。事件使用明确的 Rust 类型；字段完整的未知事件不打断接收，也不触发保存或实际滚动，只有布局事实可产生目标坐标。

返回列表的文章可有 `data-return-highlight="true"`，约 2 秒后移除；这是定位提示，不代表已读。`data-position-key` / `data-position-page` / `data-position-ready` / `data-position-entry` 是内部桥接字段，不作为用户主题接口。Web 页面刷新或应用结束清除位置，位置不参与配置交换。

位置采集发生在操作边界：DOM 捕获阶段的控件点击、阅读页上无修饰键的 J / K 与左右方向键切文（输入框与可编辑区域内、图片查看器打开时除外）、表单提交与浏览器 `popstate`。搜索框光标移动、带修饰键及输入法组词期间的按键不采集位置，阅读快捷键同样放行组词输入。Web host 在 Dioxus 启动前安装 `popstate` 转发，通过内部 `rssr-history-leave` 事件在旧正文卸载前采集。连续滚动不监听位置、不扫描正文；每次进入页面的首次滚轮／触摸／滚动按键输入只发送轻量取消事实。Rust 只保存 `capture`，不会以取消或布局探测覆盖已存锚点。桥接消息带序号，旧响应不能覆盖更新的输入或导航事实。Android 系统返回通过内部 `rssr-capture-position` 事件先取得快照，最多等待 500ms，失败仍继续返回；等待期间合并重复返回并在路由已变化时放弃旧返回请求。这些事件与消息序号均为内部 host bridge 协议，不是主题或 application/domain 契约。

`data-nav="entries"` 仍用于纯导航的“返回全部文章”链接；R 使用 `data-action="activate-home"`，不能把它当作纯导航选择器。旧 `show-top-nav` / `hide-top-nav`、`app-nav-brand-name`、`reader-toolbar` 已移除。旧 `nav_hidden` / `rssr-nav-hidden` 偏好仍被忽略，搜索词仍持久化；文章筛选折叠偏好已退役，筛选栏常驻。`app-nav-shell` 的 `data-state` 为 `normal` / `search` / `collapsed`。

`data-action="toggle-nav"` / `data-slot="app-nav-toggle"` 是顶栏最右侧的收起/展开按钮，`aria-expanded` 表示导航展开状态，`aria-controls="app-nav-content"` 指向内容区域。收起时只有箭头按钮可交互，刷新 live region 仍可向辅助技术报告结果。状态由 App shell 在本次运行内共享，跨页保留但不写入配置；收起关闭搜索模式但保留搜索词。Rust 负责显隐与状态，CSS 控制向左收拢后的 44px 占位和窄箭头外观。`AppNav` 实现集中于 `components/app_nav.rs`，原 `app::AppNav` 导出保持兼容。

单篇阅读中展开搜索时，输入框取得焦点。聚焦、编辑文字、清空和关闭搜索都应保持正文位置，关闭后焦点回到搜索按钮。键盘可以缩小可视视口，输入框自身的光标滚动不应移动文章。离开搜索框后，正文定位仍要避开顶部工具栏。

搜索输入框保持 shell 级状态；窄屏或持久化的旧版侧栏 CSS 把导航压窄时，导航行允许换行，输入框占满下一行。换行预算包含收起按钮预留的 48px，避免新增箭头把输入框挤窄。

文章列表在筛选栏下显示 `entry-filter-summary`，其中 `entry-filter-summary-text` 概括当前搜索、已读、收藏与来源条件；单订阅页不显示未参与查询的来源偏好。`clear-entry-filters` 清空 shell 搜索和上述状态条件，重置第一页，沿既有查询、偏好保存和清空选择路径生效；分组、归档显示偏好与路由订阅范围保留。列表选项保留清除入口；有生效筛选且无匹配结果时，`entries-page-state[data-state="empty"]` 内另有同一动作的“清除筛选”按钮，操作后焦点回到可用的搜索框或列表选项。自动化应限定所在区域，不能假定该动作只有一个节点。空结果继续区分没有订阅、订阅尚无文章、文章已归档及当前筛选无匹配；没有生效筛选时不添加这个清除按钮。首次文章查询成功后才显示空结果说明；加载中或首次读取失败时只显示相应状态，不推断文章库为空。

来源选择使用 `open-source-filter` 打开原生 dialog，Rust 管理草稿；全部／部分入口分别显示“全部来源”／“已选 N 个”。完整名称在可搜索、可滚动的勾选列表内显示。旧 `entry-filters-source-chip` 与来源未读数槽位已退役；统计移至订阅页。分页只渲染一份 `entry-pagination`，位于页面 panel 的同级，固定于视口下方并预留 safe-area / 内容末尾空间。

### 阅读工作区（2026-10-24）

- `select-entry`、`select-current-page`：Rust reducer 只接受当前页 ID。`data-selected` 与 `data-read` 分别表示勾选和阅读状态；master 的 `aria-checked` 可为 `mixed`。16px 方框配 44px 点击区域，键盘焦点单独可见。
- `mark-selected-read`、`archive-selected` → `EntriesCommand::ApplySelection` → `EntriesListService::apply_entry_batch`；在点击时冻结显式 ID，存储层原子更新。没有选择时禁用，执行中禁止修改勾选。旧 UI 筛选全量预览按钮已退役；CLI 和旧 host 预览接口仍保留。
- 单篇已读或收藏写入期间，该行两种标记按钮都禁用，操作组的 `aria-busy` 为真。其他行仍可标记，勾选也可修改。批量写入需至少勾选一篇、当前列表会话没有待完成的单篇写入且没有批量操作在途。批量操作期间锁定勾选和所有行的标记按钮，忙碌状态标在批量操作组。
- 按钮根据渲染快照显示可用状态。点击时，会话用同一套 Rust 规则同步复核最新状态，通过后才冻结所选 ID 或登记单篇写入。先前已经排队的点击同样受此检查。单篇成功或失败都释放该行。
- 已接受的单篇／批量文章写入由 App 持有，切页不取消。回执只更新发起操作的页面；该页已卸载时由全局提示报告结果，并重新读取当前页面。结果未知不自动重试。写入后的补充查询仍属于原页面，离页即取消；关闭整个 App 结束客户端等待。
- `group-by-source` / `group-by-time` 是单选按钮组；状态筛选四个 icon button 以 `aria-pressed` 表达选择，再次点击取消该条件。
- 工作区偏好在捕获选择时和受理时都已读取成功，页面才同步登记保存。恢复读取时保留用户先前选择的筛选，回填本身不触发保存。已有保存进行时，只登记最后一次等待的选择，即使它等于写入前的存储值。
- 一笔保存得到确认后，用确认值比较等待中的选择。明确失败沿用上次已知值，结果未知则将存储值标为未知。只有已有的后续选择仍需保存时才发出下一笔。离开文章页后，App 仍完成已受理的写入，结果未知本身不会重发请求。
- 偏好保存与来源 URL 编辑共享 App 内的写入顺序；新文章页的初始读取／重新读取先等待此前写入完成，再读取偏好基线，避免将编辑前的来源地址再次保存。读取期间不占用写入锁，已有请求代次机制仍负责丢弃迟到结果。
- 来源分组按 `feed_id` 区分身份，自定义名称仅用于显示。目录来源锚点、列表分组标识不依赖名称，同名来源和名称含不同标点的来源不会被合并或产生锚点冲突。目录继续使用完整查询结果的分组投影；全选仍只作用于当前页。
- `open-source-filter` / `apply-source-filter`：取消、Esc、点外侧只关闭草稿；应用后清空文章选择，空来源集合不允许提交。页面里的“全部”偏好仍用空 URL 列表表达。
- 来源弹窗的全选框同时提供未选／部分／全选状态；Rust 计算 `aria-checked`，DOM 仅同步原生复选框的 `indeterminate` 属性。部分选中时点击或空格选中全部，再次操作取消全部。
- 来源弹窗在高度不足时优先缩短来源列表，列表内部滚动；标题、搜索、全选和底部取消／应用按钮保留可用空间，避免为了操作底部按钮再滚动整个弹窗。
- `open-directory` / `close-directory`：目录可以收起，≤1000px 默认收起为入口。目录浏览和同页定位保留选择；换页、筛选、搜索或切换视图清空选择。原有目录 Rust 状态与分组 memo 分离，选择不重建分组树。
- 目录隐藏时卸载导航树，关闭的来源／月份只保留父级控制；完整目录投影、当前路径与手动展开状态仍由 Rust 保存。重新显示时，手动浏览恢复原目录滚动位置，跟随模式对齐当前位置。DOM adapter 只测量实际可见性与滚动位置，沿用 epoch／revision 提交确认后执行恢复；隐藏状态的尺寸变化不能清除手动浏览位置。目录显隐与展开不派发文章查询、不改变勾选。
- 大文章分支按视口挂载可变高度行，完整目录引用仍保留；未挂载文章的定位、目标页和键盘访问均使用原身份。窗口移动不更改展开/跟随或勾选规则，焦点行保持稳定；隐藏后恢复手动目录位置。实现边界与测量限制见 `native-ui-preparation.md`。
- `edit-feed` / `save-feed-edit` 仅在 Subscribe；`FeedsCommand` 经 runtime 调用 `Backend` / `FeedEditService`，Rust 管理加载、草稿、校验和忙碌状态。native dialog 只负责焦点／模态，DOM 测量负责定位。
- 来源编辑的异步结果由 `feed_id + edit_generation` 校验，关闭后重新打开同一来源也不会接纳上次访问的迟到结果。打开编辑取消旧的删除／覆盖导入确认；加载中可以关闭，保存中阻止重复提交以及关闭按钮／Esc／Android 返回的弹窗关闭操作。
- 编辑身份、草稿和 gate 由页面内 `FeedEditState` 统一管理，原来的状态与校验语义不变。原生 dialog 的 `cancel` 与键盘 Esc 都经 Rust 关闭入口，覆盖保存按钮禁用后焦点移到 body 的情形，避免仅关闭原生弹窗而保存仍在进行。
- 来源筛选和来源编辑中，输入法组词期间的 Esc 不关闭弹窗、不丢弃草稿；同时阻止 native dialog 的默认关闭，避免 Rust 状态仍打开而原生弹窗已关闭。组词结束后的 Esc 沿用取消逻辑，名称／URL 与来源勾选草稿都不自动保存。
- 目录在 ≤1000px 通过具名原生 `dialog` 打开，初始焦点是收起按钮，Tab 循环，关闭回到触发按钮。打开期间跨到宽屏时焦点落在侧栏控件，虚拟目录保留已测行高和手动位置。
- Android 系统返回沿用现有的 dismiss 优先路径：先关闭来源筛选、目录浮层或来源编辑，之后才返回上一页；来源编辑保存中消耗返回操作并等待结果。Web 的 Esc／取消行为保持不变。实机覆盖范围见本轮交接，编译与状态测试不替代系统返回验收。

Android 外壳通过 `OnBackPressedDispatcher` 将系统返回及其单调时间戳经 JNI 交给当前 Rust 页面。首页的有界队列可保留两次按键，其他页面在等待导航时合并重复输入。页面卸载只注销自己的监听代次。尚无页面接收返回键时，Android 将任务移到后台。

返回选择与首页提示由[共享导航规则](./native-ui-preparation.md#导航搜索与启动2026-12-15)管理。首页首次系统返回显示“再按一次返回键退出”。在第一次按键的 5 秒期限内再次返回，宿主结束根 Activity 并将任务移出最近任务列表；到期后的按键开始新一轮。系统 Home 键保留任务，恢复前台清除退出提示。旧计时器按提示代次失效。工具栏使用同步导航，浮层与编辑保存继续优先消费系统返回。
- `stats-grid` 中 `data-stat=feeds|entries|unread|archived` 是全局统计；归档计数为手动与自动归档的并集，不重复计数。

`library.sqlite3` 的增量迁移 `0002_manual_archive.sql` 增加 `entries.is_archived`；`custom_title` 使用 v0.2 基线既有字段。已发布基线与根目录 v0.1 历史迁移保持原样。原生、正式 Web 与 Pages 共用 SQL 事务；批量写入仅处理已验证的显式 ID，单次提交失败整批回滚。来源编辑保持 feed ID，地址变化时清除旧缓存验证器并提升 generation，迟到的旧刷新不能覆盖新地址；工作区已选 URL 同步迁移。配置格式未增字段：JSON `title` 和 OPML 显示名导入时作为自定义名，刷新不会覆盖；导入不覆盖已有的远端原名，新导入来源在抓取前不伪造远端原名。重新导入后仍可用“使用原名”恢复已有远端名称。

阅读快照 `GET /api/v1/entries/{entry_id}` 接受可选的 JSON 数组查询参数 `feeds`，只限定上下未读。省略 `feeds` 时按全部来源读取，即使请求带有其他参数。显式空数组表示没有未读目标。空值、重复的 `feeds` 或无效数组会报错。整个查询串仍受 4 KiB 上限约束。

新增同版本 HTTP 路由 `POST /api/v1/entries/batch`、`GET /api/v1/feeds/{feed_id}`、`PATCH /api/v1/feeds/{feed_id}`，沿用认证、CSRF、build ID、请求体上限与统一错误处理。`LocalBackend` 和 `HttpBackend` 实现同一接口；未新增 crate 或扩大配置同步范围。

### 订阅相关

- 添加订阅
- 删除订阅
- 取消尚未提交的删除确认
- 刷新单个订阅
- 刷新全部订阅

`feed-form` 使用原生 submit；地址输入 Enter 与 `data-action="add-feed"` 调用同一添加命令。`refresh-all` 位于 `exchange-header[data-section="saved-feeds"]` 的“已保存订阅”标题旁，不属于新增订阅表单，也不提交地址输入。

订阅页“刷新全部”直接读取 shell 的共享刷新状态；任一入口启动刷新后，该按钮同步显示“正在刷新…”、原生 `disabled` 与 `aria-busy="true"`，结束后恢复。页面不另建刷新中的局部状态。

`remove-feed` 第一次点击只进入该来源的确认态，显示来源名称、删除本地文章的后果、危险色“确认删除”和就近“取消”。`cancel-remove-feed` 经 facade/session 取消匹配来源的未提交确认，并把焦点还给该行删除按钮；再次删除需要重新确认。确认提交后进入 `busy`，显示“正在删除…”并移除取消入口；同页所有删除入口暂时禁用，该行编辑／刷新也禁用，reducer 拒绝排队的重复删除。原命令的成功或失败回执释放忙碌状态，失败后的重试仍需重新确认。取消不撤回已提交的删除，也不新增恢复或撤销能力；原有其他操作及快照变化清除待确认状态的规则保留。

订阅页的列表与编辑详情都返回该来源的 `revision`，从同一读事务的来源 ID、存储地址、代次、自定义名称和分组计算。刷新带来的源标题、文章、错误和时间变化不会使它失效。第一次删除固定列表版本，编辑器打开时固定详情版本。编辑器的本地访问代次仍只处理页面回执。

同版本 Web 的 `PATCH /api/v1/feeds/{id}` 与 `DELETE /api/v1/feeds/{id}` 请求体必须携带 `expected`。删除只提交此字段。服务器与原生宿主共用写事务内的核对，拒绝已移除、已改址、已重新订阅或配置已变的来源。冲突返回 409，不清理文章和收藏，不改工作区。删除冲突重读列表，编辑冲突保留草稿。不得在后台换用最新版本重放过期写入。CLI 立即按 ID 删除的原命令契约保持不变。

删除与覆盖导入共用一个待确认位置。改写订阅地址、配置或 OPML 文本，切换到其他已受理的操作，或显示不同指纹的快照，都会撤销确认和它的提示，保留后来的错误。相同快照不会使确认失效。

配置导入需先载入快照。第一次点击显示覆盖范围，第二次提交所示指纹和原始 JSON。按钮进入 `data-state="pending"` 并显示“正在导入…”，状态栏显示“正在导入配置包…”。若另一页先修改了配置，服务器拒绝旧指纹，页面重新载入并保留文本。失败或结果未知后重试也需要重新确认。OPML 仍直接追加。

`rssr_presentation::subscriptions::exchange::Exchange` 在发起页分别记录两种格式的导入和导出。相应按钮禁用并设置 `aria-busy`，输入仍可编辑。重复派发只受理一次。输入和快照变化不会释放在途操作，只有原请求的回执可以释放。导入后保留下一份草稿。导出期间编辑了目标文本，即使改回原值，也丢弃旧导出和同批提示。

订阅页通过 `rssr_presentation::subscriptions::Discovery` 同步登记提交地址和操作编号并去重，按钮以 disabled / `aria-busy` 提示；输入仍可编辑，成功仅清空未变化的已提交地址，失败释放 pending 并保留输入。`LoadSnapshot` 以页面内 query generation 丢弃旧查询的成功和错误，避免刷新、添加与删除交错时旧统计覆盖新结果。两者均属于共享 Rust 页面交互，不改变 application 用例或增加平台分支。

订阅页的 Rust 请求规则为每条命令确定任务归属。快照、来源编辑详情、删除订阅、导出配置及 OPML 导入导出由发起页等待。添加订阅、单来源刷新、导入配置和保存来源由 App 等待，每次完成都触发一次全局重读。保存来源还与文章列表的工作区读写共用排序锁。“刷新全部”直接交给 Shell 已有的手动刷新入口。

App 任务的回执只交给发起它的页面实例。若该实例已卸载，仍按回执顺序应用每份导入设置，并在整批处理后发布最后一条可用的全局提示。来源保存沿用成功、失败或结果未知的提示，订阅发现返回多个地址时提示用户回到订阅页重新添加。重新打开的页面拥有自己的输入、忙碌状态和候选列表。

快照身份在命令构造前同步更新，过期结果整批丢弃，包括状态提示和重载请求。编辑及写入回执独立于快照代次。单来源刷新在整批结果发布后捕获当前提示，普通提示约 3 秒、错误或结果未知提示约 6 秒后清除。只有提示 revision 和正文都仍匹配时才清除，后来出现的删除确认仍可操作。

发现候选只在操作编号和原提交地址均匹配时展示。选择有效候选后以它的订阅地址发起新的添加，保留最初网页作为站点回退地址。无效序号不消耗候选。结果未知保留草稿。来源编辑和单来源刷新在派发前再次核对该行是否正在删除。保存前也复核按钮的非空地址条件，不改写原始值。

刷新卡片有错误时标为 failed，最近一次尝试晚于上次成功时同时显示两个时间。成功时间相同或较新时只显示成功时间。只有尝试时显示尝试，无记录时显示“尚未刷新”。卡片和刷新按钮标题使用同一份时间文案。

### 阅读相关

四个主要页面的主标题为 `h1`，应用自身的小节标题按层级递进；Reader 正文中的来源 HTML 保留内容标题语义，不作为应用导航层级改写。字号由稳定的 `data-slot` 样式控制。

`data-layout="reader-shortcut-scope"` 是可用 Tab 进入的具名 `region`，提供 M / F / J / K / 左右方向键说明和可见焦点。快捷键监听整个阅读页，不要求焦点在阅读区（`pages/reader_page/webview/reader_shortcuts.js`）；输入框与可编辑区域内、带修饰键、输入法组合中、自动重复以及图片查看器打开时的事件放行。四项快捷操作渲染在阅读页面板之外。各屏宽均采用四列流内吸底工具栏，桌面居中，手机贴底并预留安全区。已读开关同时提供当前状态、`aria-pressed` 和下一步操作的提示。收藏按钮的固定名称与 `aria-pressed` 搭配，底栏四个装饰图标均为 `aria-hidden="true"`。

进入文章时上下栏可见。轻点正文或阅读区空白切换两栏，滚动约一行收起，到达页首或页尾重新显示。短文停在原地时仍可点按切换。展开搜索、在工具栏内用键盘操作、选字、激活链接和图片时保留原交互。Tab 先显示两栏再移动焦点。几何占位与文末预留始终相同，进入下一篇时重新显示。Reader WebView 适配器持有本次访问的显隐和手势监听，正文位置、图片查看器、业务命令各自沿用原有责任边界。

按键与动作统一定义在共享 Rust `rssr_presentation::reader` 的 `SHORTCUTS`，当前 WebView 由 `ui/reader_shortcuts/webview.rs`生成静态配置并共用 `shortcut_input.js`。页面专用 hook 归 `pages/reader_page/shortcuts.rs`，共享阅读位置不引用页面模块。切文位置仍在捕获阶段测量，保留对已被阻止事件的原采集行为；冒泡阶段才检查 `defaultPrevented` 并同步阻止默认动作。此区别、作用域及受控输入验收见[快捷键适配边界](./native-ui-preparation.md#reader-快捷键定义与同步边界2026-10-30)。

动态操作结果使用持续挂载的 `StatusBanner` live region：`role="status"`、`aria-live="polite"`、`aria-atomic="true"`。空消息区域保留在可访问树中但不占布局空间；加载/成功/错误更新文本时不抢焦点。静态空列表或归档说明不参与播报。颜色状态继续使用 `data-state="info|success|error"`，不把错误色自动映射成打断式通知。

Reader 的收藏 / 已读成功反馈通过按钮状态和 `sr-only` live region 呈现，正文不因成功提示重排；错误仍为可见状态条。标记命令携带目标值（`SetRead` / `SetStarred`），结果区分已改变、本来就是与文章不存在；文章不存在时以错误色调的可见状态条提示。上一 / 下一未读按钮及方向快捷键按进入阅读时的来源范围选择未读目标。单源限定本源，多选取并集，未指定来源时为全部。切篇与标记回读沿用范围，搜索词、收藏等不额外限定未读导航，无目标时按钮禁用并提供 title 说明；同订阅文章导航沿用独立按钮，不作为未读操作的回退。

用户触发的已读／收藏写入由 App 持有，返回列表不会取消。回执仍校验原来的 `entry_id + load_generation`；原访问结束后仅显示全局结果并触发当前页面重新读取，不把旧结果写入新访问。关闭 App 结束客户端等待，未知结果不自动重试。正文读取与自动图片本地化仍随阅读页结束。

Reader 的同种标记写入未完成时，该按钮禁用并显示 `aria-busy="true"`；同步 session 门禁同时拒绝该种快捷键和排队的重复点击，另一种标记继续可用。成功或失败后才能再次明确切换，不排队执行被忽略的输入。门禁随访问归属释放，旧访问结果不能解锁新访问的操作；不提供跨客户端写入的全局排序。

- 标记已读 / 未读
- 切换收藏
- 按标题搜索
- 按来源浏览 / 分组
- 按时间浏览 / 分组
- 查看归档文章
- 仅未读筛选
- 仅收藏筛选
- 返回上一页
- 上一篇未读 / 下一篇未读
- 上一篇同订阅文章 / 下一篇同订阅文章

### 设置与主题相关

- 保存设置
- 预览当前 CSS
- 导入主题文件并预览
- 导出当前 CSS
- 从主题卡片选择并预览内置主题
- 恢复默认主题的预览
- 上传 WebDAV 配置
- 下载 WebDAV 配置
- 记住 WebDAV 端点并启用自动同步；停用自动同步（删除保存的凭据）
- 显示／隐藏 WebDAV 密码

列表密度选择已移除：界面使用原默认间距，旧 `list_density` 仅为 API/配置兼容字段，UI 不编辑、不预览、不提交该字段。旧标签页草稿恢复时丢弃该项，保留其他逐字段编辑。移除条件见[退役计划](../maintenance-backlog.md#移除旧列表密度参数)。

设置页采用“本页预览 → 显式保存”的统一模型。主题卡片 `apply-theme-preset`、`apply-custom-css`、导入 CSS 和 `clear-custom-css` 都只修改草稿及本页预览，不写入资料库，也不顺带保存其他字段。浅色／深色与阅读字号的草稿修改可即时预览；CSS 文本输入本身不注入样式，须点击“预览当前 CSS”或显式保存。预览前校验 CSS，失败保留当前预览。

内置主题入口为默认主题与 Amethyst Glass 两张卡片（2026-11-02 收敛为两套完整主题）；`aria-pressed` 与 `theme-card[data-state="active|inactive"]` 表示草稿选择，可访问名称包含可见按钮文字及主题名。CSS 编辑和文件操作位于可展开的 `theme-advanced`。旧 `apply-selected-theme`、`remove-theme-preset`、`preset-theme-select`、`theme-preset-selector` 与 `theme-preset-quick-actions` 已退役；恢复默认统一使用 `clear-custom-css`，不再为每个预设提供移除按钮。

`save-settings` 是上述草稿的统一保存入口，位于 `settings-save-region`，与未保存／保存中状态、结果 live region 和离页提示相邻。该区域的 `data-state` 为 `clean | dirty | pending`；结果的成功／失败色调仍由 `StatusBanner` 表达。保存共用同步 pending gate，一次只提交点击时已编辑字段的补丁；期间的新编辑继续留在草稿中，完成提示明确其尚未保存。失败保留草稿及当前预览。WebDAV 的端点、用户名和密码不由这个按钮写入配置；上传／下载、记住／停用自动同步都是独立命令。

WebDAV 卡片只接受一种填法：Endpoint 只填文件夹地址（带凭据即拒绝，提示改填两栏），用户名、密码分开填写且不需转义；配置固定为该文件夹里的 `rss-reader.json`，不再有远端路径字段。未记住时这三项只在本页会话中；`save-webdav-sync` 把它们交给后端保存为本机档案（Web 为服务器），之后卡片改为只读的“已记住 端点”、最近一次同步结果（需要处理时 `data-state="invalid"`）和 `clear-webdav-sync`，上传／下载改用保存的端点，并携带页面看到的端点与路径，后端发现档案已换成别的端点时以冲突拒绝。档案无法读取时卡片说明原因并只提供停用。档案只采纳本次挂载最新请求的一次回执，保存／停用一次只处理一个；读到同步进行中（`syncing`）时每 2 秒再读一次，保存设置后也读一次。`toggle-password-visibility` 只切换本页显示（`type` 在 `password` / `text` 间切换，`aria-pressed` 同步），不保存。自动同步的规则与触发见 [WebDAV 自动同步](./webdav-auto-sync.md)；原生 GUI 启动同步下载了配置或需要处理时由外壳提示一次，正式 Web 的启动属于服务器，页面加载不提示。

预览与实际已存设置分离，不增加资料库写入版本。普通页内导航离开设置时丢弃该页草稿及预览，恢复实际已存外观；旧页面的迟到预览或清理不能覆盖新页面。正式 Web 的版本更新／重新登录恢复流程仍按既有规则暂存草稿，返回设置后待用户保存，不把该恢复流程改成普通导航丢弃。

已保存的内置主题 CSS 是当时的文本快照，升级保留原样并继续识别旧版本身份。要采用新版样式，重新点击对应卡片预览，再点“保存设置”；旧版本显示“当前已选”不代表已替换成最新 CSS。以上变更属于页面呈现与 session，不改变 settings application 用例或配置格式。

保存沿用 SettingsPatch 逐字段提交。`rssr_presentation::settings::SettingsSession` 按 stored → submitted → pending 投影，提供保存区状态、按钮文案和禁用状态。只有编辑过的 CSS 参与界面语法校验。正在保存时再次提交不发命令。成功只移除已确认字段，失败和结果未知都恢复原补丁，后续编辑优先。状态文字本身不能确认存储。

初次加载和下载只更新 stored，不覆盖尚未保存的逐字段编辑。读取受最新代次与成功写入版本约束；写入期间的读取回执暂存，成功写入丢弃，失败且没有更新读取时再应用。共享规则在实际投影时检查 App 的设置版本；若已变化，session 仅用当前设置回填，不重新存入旧读取结果。跨刷新/登录的草稿恢复沿用主线。

保存与实际下载共用同步 gate；下载确认及目标捕获保持主线规则，保存中被拒绝的下载保留确认。上传和下载属于 App，离页仍完成回执并触发重新读取，更新实际存储主题。数值解析提示按字段投影代次退休，未被存储结果供应的编辑字段保留提示。

主题文件导入先检查 UTF-8，再校验 CSS，仅更新草稿和本页预览；需要点击“保存设置”才提交。读取失败、编码错误和无效 CSS 不覆盖草稿或已有预览，显式保存失败则保留导入草稿供重试。导出使用点击时输入框中的原文，即使格式无效也可导出。纯空白不打开选择器，导出不提交设置。Web 取消选择保持现有提示，桌面取消显示取消提示；离页取消页面等待，Web 同时中止未完成的文件读取。系统选择器的结束与已发生的写入仍由宿主负责。

[主题会话](./native-ui-preparation.md#主题预览与文件归属2026-12-14)在打开导入选择器时取得页面身份，后来的导入、设置草稿编辑、预设选择、预览/清空、显式保存或已获准的配置下载会使旧读取失效，取消新选择器也不会恢复旧请求。失效结果不改草稿、不提交设置、不覆盖提示。加载/保存回填实际改变 CSS 时也会使旧导入失效，完全相同的回填和单纯状态提示不会。已开始的保存仍按公共 pending gate 完成；期间导入的新草稿保留，需再次明确保存。

### 配置交换相关

- 导出配置包
- 导入配置包
- 导出 OPML
- 导入 OPML

---

## 当前 CLI 命令面

当前 `rssr-cli` 与 UI 共用同一套应用服务语义。

长期目标不是删除 CLI，而是让 CLI 变成同一命令面的命令行外壳。

### 订阅相关

- `rssr-cli list-feeds`
- `rssr-cli add-feed <url>`
- `rssr-cli remove-feed <feed-id> [--keep-entries]`
- `rssr-cli refresh --all`
- `rssr-cli refresh --feed-id <id>`

`refresh` 必须且只能指定其中一个目标；参数无效时在打开本地数据库前退出。

`remove-feed` 默认连同该订阅的文章一起删除；`--keep-entries` 只删订阅、保留已抓取的文章。

### 配置交换相关

- `rssr-cli export-config [--output <path>]`
- 文章页的来源筛选：没有所选来源表示全部订阅；所选来源都已删除时结果为空并提示，批量已读不会扩大到全部订阅。按订阅打开文章页时单独记住“上次打开的订阅”。
- `rssr-cli import-config <file>`（读取当前配置指纹后立即替换；界面的导入则携带订阅页快照的指纹，配置在载入后被改过时拒绝并重新载入）
- `rssr-cli export-opml [--output <path>]`
- `rssr-cli import-opml <file>`
- `rssr-cli push-webdav <endpoint> [remote-path]`（`remote-path` 默认 `rss-reader.json`，与界面相同）
- `rssr-cli pull-webdav <endpoint> [remote-path]`

### 设置相关

- `rssr-cli show-settings`
- `rssr-cli save-settings ...`

结构化导出与 `show-settings` 的 stdout 只含结果数据；诊断日志写入 stderr。导出可直接重定向后再导入；失败返回非零退出码。

---

### 批量已读与订阅发现

- `rssr-cli mark-read --all [筛选参数]` 或 `--feed-id <id>`（可重复）；默认只预览，加 `--yes` 执行。
- 筛选参数为 `--search`、`--read-filter all|unread|read`、`--starred-filter all|starred|unstarred`、`--archive-filter active|all|archived`。
- `add-feed <url>` 同样接受网站首页；多个候选列出 URL 后非零退出。`--skip-refresh` 仍验证订阅，只跳过文章入库。
- `save-settings` 的参数以 `--help` 为准；当前 CLI 没有设置文章每页数量的参数。只提交给出的参数（设置补丁），未给出的字段保持资料库中的值；合并、校验与保存在同一次写入中完成。自定义 CSS 的三个参数同时给出时，文件优先于 `--custom-css`，再优先于 `--clear-custom-css`。
- 当前参数定义与执行入口均在 `crates/rssr-cli/src/main.rs`，不存在独立 `args.rs`。

## 页面级接口

路由为 `/`（启动路由）、`/entries`、`/feeds`、`/feeds/:feed_id/entries`、`/entries/:entry_id`（全部来源阅读）、`/entries/:entry_id/from/:sources`（限定来源，使用点分隔的正整数 ID，保留历史记录与重载范围）、`/settings`；不存在 `/reader/:id` 路由。

卡片的阅读范围跟随实际显示的查询结果。修改筛选后，旧卡片在等待或读取失败时仍保留原范围，只有当前查询成功返回才能同时替换文章和范围。直接跳转浏览器历史也要按目标记录的范围读取。即使文章 ID 不变，切换来源也会开始新的阅读会话，旧会话的回读、图片和标记结果不得写进新会话。

正式 Web 在按来源读取文章时发送 `feeds`，成功响应须回传本次使用的来源 ID 列表。客户端核对后才使用导航结果。缺失或不符时提示配套更新和重载，不自动扩大范围。显式空数组表示没有可选来源。未限定来源的旧链接继续使用普通读取。

页面级作用域应长期保持稳定：

- `data-page="feeds"`
- `data-page="entries"`
- `data-page="reader"`
- `data-page="settings"`

用途：

- 限定样式作用域
- 让用户 CSS 和 AI 生成 CSS 避免跨页污染
- 允许视图壳在不改行为逻辑的情况下自由重排

---

## 导航接口

导航语义标记应长期保持稳定：

- `data-nav="feeds"`
- `data-nav="entries"`
- `data-nav="settings"`
- `data-nav="back"`
- `data-nav="feed-entries"`
- `data-nav="reader"`
- `data-nav="locate-entry"`
- `data-nav="entry-directory-month"`
- `data-nav="entry-directory-date"`
- `data-nav="previous-feed-entry"`
- `data-nav="next-feed-entry"`
- `data-nav="previous-unread-entry"`
- `data-nav="next-unread-entry"`

这些标记只表达导航语义，不承载业务副作用。

长期要求：

- 导航必须可被视图壳、命令面板和未来快捷键系统复用
- 导航语义不应依赖某个具体按钮位置

---

## 命令接口

命令按钮应暴露稳定的 `data-action`：

- `data-action="edit-feed"`
- `data-action="save-feed-edit"`
- `data-action="cancel-feed-edit"`
- `data-action="close-feed-edit"`
- `data-action="reset-feed-title"`
- `data-action="add-feed"`
- `data-action="select-feed-candidate"`
- `data-action="cancel-feed-discovery"`
- `data-action="remove-feed"`
- `data-action="cancel-remove-feed"`
- `data-action="refresh-feed"`
- `data-action="refresh-all"`
- `data-action="export-config"`
- `data-action="import-config"`
- `data-action="export-opml"`
- `data-action="import-opml"`
- `data-action="toggle-theme-advanced"`
- `data-action="save-settings"`
- `data-action="push-webdav"`
- `data-action="pull-webdav"`
- `data-action="save-webdav-sync"`
- `data-action="clear-webdav-sync"`
- `data-action="toggle-password-visibility"`
- `data-action="open-original"`：原文外部打开入口，仅在文章有 HTTP(S) 地址时渲染
- `data-action="mark-read"`
- `data-action="toggle-starred"`
- `data-action="apply-custom-css"`
- `data-action="export-custom-css-file"`
- `data-action="import-custom-css-file"`
- `data-action="apply-theme-preset"`
- `data-action="clear-custom-css"`
- `data-action="open-github-repo"`
- `data-action="activate-home"`
- `data-action="toggle-search"`
- `data-action="toggle-nav"`
- `data-action="show-entry-controls"` / `hide-entry-controls`（已退役）
- `data-action="clear-entry-filters"`
- 分组、目录、筛选、选择与恢复的完整动作表见[主题动作接口](theme-author-selector-reference.md#动作接口)。
- `data-action="select-entry"` / `select-current-page` / `mark-selected-read` / `archive-selected`（替代旧的按筛选全量预览操作）
- `data-action="entry-page-previous"`
- `data-action="entry-page-next"`
- `data-action="open-reader-image"`
- `data-action="close-reader-image"`

如果未来需要新增命令，应优先保持这个命名风格：

- 使用短语义英文
- 使用 kebab-case
- 一个动作只表达一个清晰业务语义

## Headless 命令面迁移要求

后续重构中，`data-action` 的职责应逐步收敛为：

- 公开语义标记
- CSS / AI / 自动化可依赖的稳定选择器
- 映射到 Rust 动作语义；多个 UI 入口可派发同一命令

而不是：

- 业务逻辑本体
- 页面私有临时点击逻辑
- DOM 结构的替代命名
- 容器或展示位本身的标签

当前 UI 命令族为 `Shell / Entries / Reader / Feeds / Settings`；配置交换属于设置命令。

这组命令族的目标，是让同一语义能够被：

- GUI
- CLI
- 快捷键
- 命令面板
- 未来的表格 / 工作台视图

共同复用。

---

## 稳定界面接口

当前应优先依赖的不是 page 私有 class，而是：

- `data-page`
- `data-layout`
- `data-slot`
- `data-nav`
- `data-action`
- `data-field`
- `data-state`
- `data-variant`
- `data-density`（兼容常量，固定为 `comfortable`）

通用 class 仍然保留为公开界面接口，但范围应收敛在真正通用的壳和组件上：

- `.app-shell`
- `.status-banner`
- `.button`
- `.text-input`
- `.text-area`
- `.select-input`
- `.field-label`
- `[data-slot="reader-body-html"]`

不再建议把以下 page-specific class 当作长期契约：

- `.app-nav*`
- `.reader-page*`
- `.entry-filters*`
- `.entry-directory-*`
- `.web-auth-*`

这些区域现在都应优先通过语义接口消费。

---

## 字段接口

设置页中的输入字段不应伪装成命令。它们应暴露稳定的 `data-field`，而把真正触发副作用的
按钮继续保留为 `data-action`。

当前已经稳定公开的字段接口包括：

- `data-field="entry-search"`
- `data-field="source-search"`
- `data-field="feed-edit-name"`
- `data-field="feed-edit-url"`
- `data-field="entry-source-filter"`
- `data-field="feed-url-input"`
- `data-field="config-text"`
- `data-field="opml-text"`
- `data-field="theme-mode"`
- `data-field="entries-page-size"`
- `data-field="startup-view"`
- `data-field="refresh-interval"`
- `data-field="archive-after-months"`
- `data-field="reader-font-scale"`
- `data-field="custom-css"`
- `data-field="webdav-endpoint"`
- `data-field="webdav-username"`
- `data-field="webdav-password"`
- `data-field="webdav-saved-endpoint"`、`data-field="webdav-sync-status"`（已记住时）
- `data-field="webdav-remote-path"`（2026-11-13 退役）

---

## 状态接口

当某个节点需要暴露稳定的默认状态，而这个状态不应依赖 class 名、按钮文案或 DOM 层级时，
应优先使用 `data-state`。

当前已经开始使用的状态语义包括：

- `data-state="expanded" | "collapsed"`
- `data-state="info" | "error" | "success"`
- `data-state="pending" | "idle"`
- `data-state="confirm" | "idle"`
- 订阅行与其操作组：`data-state="idle" | "confirm" | "busy"`
- 设置保存区：`data-state="clean" | "dirty" | "pending"`
- `data-state="active" | "inactive"`
- `data-state="available" | "unavailable"`
- `data-state="read" | "unread"`
- `data-state="starred" | "unstarred"`
- `data-state="html" | "text"`
- `data-state="empty" | "populated"`

`data-state` 的职责应保持为：

- 默认状态语义
- CSS / 自动化可依赖的稳定状态面
- facade 或 shell 已经明确投影出来的可读状态

而不是：

- 替代 class 的视觉命名
- 临时 DOM hack
- 页面私有且不可复用的内部标记

---

## 布局与槽位接口

容器、画廊、卡片壳、列表包裹层等展示位不应再使用 `data-action`。

它们应优先使用：

- `data-layout`
- `data-slot`
- `data-page`
- `data-theme-preset`
- 其它明确描述载荷的属性

常用的布局与槽位如下。[完整接口与作用域](theme-author-selector-reference.md#按区域查找)由主题参考统一维护。

- `data-layout="app-nav-shell"`
- `data-layout="app-nav-links"`
- `data-layout="app-nav-search"`
- `data-layout="page-header"`
- `data-slot="page-section-header"`
- `data-layout="stats-grid"`
- `data-layout="feed-workbench-single"`
- `data-layout="exchange-grid"`
- `data-layout="settings-grid"`
- `data-layout="entries-layout"`
- `data-layout="entry-groups"`
- `data-layout="entry-directory-rail"`
- `data-layout="entry-directory-nav"`
- `data-layout="entry-filters"`
- `data-layout="entry-filter-summary"`
- `data-slot="entry-filter-summary-text"`
- `data-layout="reader-page"`
- `data-layout="reader-header"`
- `data-layout="reader-image-viewer"`
- `data-layout="reader-image-viewport"`
- `data-layout="reader-body"`
- `data-layout="reader-bottom-bar"`
- `data-slot="page-header-actions"`
- `data-slot="page-title"`
- `data-slot="page-intro"`
- `data-slot="feed-card-title"`
- `data-slot="feed-card-meta"`
- `data-slot="entry-card-title"`
- `data-slot="entry-filters-source-unread-count"`：来源全部未读数，含 0，弱化行内数字
- `data-slot="entry-card-meta"`
- `data-slot="entry-directory-title"`
- `data-slot="entry-directory-meta"`
- `data-slot="reader-title"`
- `data-slot="reader-meta"`
- `data-slot="reader-bottom-bar-label"`
- `data-slot="theme-card-title"`
- `data-slot="theme-card-swatches"`
- `data-slot="theme-card-swatch"`

它们的职责是：

- 暴露稳定结构语义
- 给 CSS / AI / 自动化提供不依赖 DOM 层级的锚点
- 让 page facade 和 UI shell 能继续退化成默认语义壳

---

## 使用建议

如果你要做这些事，建议这样选文档：

- 想判断某个功能该不该加：
  - 先看 [功能设计哲学](./functional-design-philosophy.md)
- 想确认某个按钮、页面或导航接口是否可长期依赖：
  - 看这份清单
- 想理解这些接口以后如何被提升为真正的 headless 命令面：
  - 看 [Headless Active Interface 设计目标](./headless-active-interface.md)
- 想写主题或让 AI 生成 CSS：
  - 再看 [主题作者选择器参考](./theme-author-selector-reference.md)

## 阅读元信息与来源未读数

`reader-meta-block` 内顺序为订阅名、可选作者、发布时间及独立 `open-original` 链接。
长文本允许换行；原文入口触控高度至少 44px。原生复用 Dioxus 的外部导航处理器，
Web 使用 `_blank` 与 `rel="noopener noreferrer"`，不触发阅读状态重置。
完整时间显示设备本地数值偏移，零偏移或回退显示 UTC；卡片与年月日分组共用加载时转换后的时间。

`data-layout="entry-filters-source-chip"` 继续保留。数字槽位
`data-slot="entry-filters-source-unread-count"` 使用弱化行内文本；控件可访问名称仍为来源名，
通过 `aria-describedby` 关联“未读 N 篇”，可见数字不重复朗读。
计数来自 `FeedSummary.unread_count`，不由当前文章集合计算；成功标记后重查订阅汇总，失败不预减计数。

## 批量操作边界

文章 UI 使用显式 ID 的 `ApplySelection`，只操作当前页勾选项，规则见上文“阅读工作区”。旧 `EntriesCommand::PreviewMarkRead` / `ConfirmMarkRead` 和对应 UI selector 已退役。

CLI 保留按筛选全范围的预览／确认用例，存储锁或事务内重新比较完整未读集合；匹配变化则重新预览。`active` 排除手动及按时间归档项，`archived` 包含二者并集。该 CLI 行为不得移作文章 UI 的默认批量范围。

## 订阅自动发现

`FeedsCommand::AddFeed` 增加可选 `fallback_site_url`；RefreshPort 同步透传。host 调用 SubscriptionWorkflow.prepare_subscription，Ready 进入 add_prepared_subscription，NeedsSelection 返回订阅页候选。UI 不抓取或解析 HTML。候选到达时核对当前草稿；改输入取消候选，添加期间仍由 adding_feed_url 去重，成功只清除对应草稿。候选标题 / URL 作为文本渲染。

新增 `data-layout=feed-discovery-candidates`、`data-action=select-feed-candidate|cancel-feed-discovery`、`data-slot=feed-candidate-url`。既有 feed-form 原生 submit、add-feed 稳定接口保留。

## 刷新实际新增计数

`RefreshStorePort.commit` 接收已签发的刷新请求及其结果，返回实际新增计数。共享用例负责将待刷新订阅转换为请求，界面继续消费每个订阅的刷新报告。刷新响应的校验、文章索引、正文和抓取诊断在共用 SQL 事务中提交；失败回滚，迟到响应按 generation 和刷新票据判定。正式 Web 使用服务器资料库，Pages 使用同一 SQL 的私有内存库；浏览器不保存文章分片或跨标签页提交记录。网络请求不占用数据库事务。当前边界以 `v0.2-architecture.md` 与 `crates/rssr-infra/src/store/AGENTS.md` 为准。
