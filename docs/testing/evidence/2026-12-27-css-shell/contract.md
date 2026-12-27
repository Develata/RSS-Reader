# CSS 页面契约草案与核对表

> 这是改动前的审阅记录。四项选择已确认，保留当时的提案文字和失败对照。实现后的接口以[主题作者参考](../../../design/theme-author-selector-reference.md)和[命令参考](../../../design/frontend-command-reference.md)为准。

2026-12-27 · [决策正文](../../../design/css-complete-shell.md) · [现有选择器](hooks.tsv) · [壳层分工](rssr-app.tsv)

## 口径与兼容

- **现有**指 `e35ff32c` 上的实现。`hooks.tsv` 逐项给出 4 个页面、73 个布局、51 个槽位、56 个动作、11 个导航、17 个字段的源码和一个采样状态。六类合计 212 个属性值对，含条件渲染及动态枚举。DOM 采样只表示节点存在，不承诺可见、唯一、可点击或各宿主都有。布尔、枚举状态及原生语义另行保留。
- **保留**全部现有公开语义、合法共现条件、主题根与已公布类名。保留 `.app-shell`、`data-density=comfortable` 兼容常量、`data-state/variant/section`、`data-grouping-mode/group-level`、`data-refresh-state`、`data-notice`、`data-theme-preset`、目录的 `data-active/open/open-base` 及原有读写、选择、禁用和 ARIA 状态。操作保留原对象、名称、事件、顺序与焦点。跨父级移动前核对[主题参考](../../../design/theme-author-selector-reference.md)及[命令参考](../../../design/frontend-command-reference.md)的组合选择器。不能兼容时先报告具体冲突，不能静默挪走父级。
- **纠正文档**。主题参考将 `entry-filters-source-unread-count` 列为退役，源码仍用它关联未读说明，六源夹具实见六个，继续保留。目录的 `entry-directory-heading`、`entry-directory-title`、`entry-directory-meta` 已存在。`app-nav-search-input` 现配 `data-field=entry-search`。`data-nav=entries` 是单订阅页回到全部文章的入口。`activate-home` 在全局文章页请求刷新，其他页按现有导航规则执行。
- **保持退役**。旧横向 `entry-top-directory` 及 chip、`entry-filters-toggle/sources/source-grid` 与 `entry-filters-sources-label`、`entry-grouping-mode` 下拉框、`show/hide-entry-controls`、`entry-bulk-read`、`preview/confirm/cancel-mark-filtered-read`、`webdav-remote-path` 不复活。旧文档中的 `search-title`、`read-filter-*`、`starred-filter-*`、`show-archived` 字段、`page-section-row` 在本次源码表中没有对应项，不当成现行保证，不据此添加假控件。
- **范围外**。`rssr-web` 独立登录文档不加载用户样式，旧 `web-auth-*` 条目不能作为应用主题接口。系统选择器、权限框、滚动锁、虚拟行占位、测量回执、图片实际 URL、请求代次及清洗后的文章内部结构均不承诺可模板化。不向属性新增正文、查询串、凭据或同步内容。不向 CSS 提供读取资料库或调用额外命令的接口。

## 拟增标记

以下是实现后的目标，**当前不可作为可用接口引用**。每列的名称对应表头中的属性，空项沿用现有标记。不在同一元素上重复赋值同一属性。已有槽位需要细分时在原节点增补限定属性，或只给实际独立的子内容加标记。

| 范围 | `data-layout` | `data-slot` | 动作、导航或字段 |
| --- | --- | --- | --- |
| 公共与导航 | `app-workspace`、`workspace-navigation` | `notice-message`、`search-label` | 保留 `back`、`activate-home`、`toggle-search`、`toggle-nav`、`feeds`、`settings`，Enter 保留表单提交 |
| 列表与工具栏 | `entries-toolbar`、`entries-toolbar-title`、`entries-toolbar-actions`、`entry-bulk-actions`、`entry-group-toggle`、`entry-view-options`、`entry-view-options-body` | `entry-count`、`entry-visible-count`、`entry-selected-count`、`entry-archive-summary`、`entry-page-number`、`entry-page-count` | `data-action` 增 `toggle-entry-selection`、`toggle-entry-options`。计数只分出已有值 |
| 卡片 | `entry-card-copy` | `entry-select-hit`、`entry-card-source`、`entry-card-date`、`entry-card-separator` | 标题链接补 `data-nav=reader`，保留 `entry-card-title` 与 `entry-card-meta`。`data-starred` 取真实状态 |
| 状态和来源 | `entry-filter-panel`、`entry-status-filters`、`source-choices`、`source-filter-actions` | `source-caption`、`source-title`、`source-selection-count` | `data-action` 增 `toggle-entry-filters`、`filter-read`、`filter-unread`、`filter-starred`、`filter-unstarred`、`toggle-archived`、`toggle-all-sources`、`toggle-source`、`close-source-filter`、`cancel-source-filter`。搜索补 `data-field=source-search`，保留 `entry-source-filter` 及 `apply-source-filter` |
| 目录 | `entry-directory-header`、`entry-directory-branch-heading` | 保留标题和计数，数值与单位区分 | 列表文章按钮补 `data-nav=locate-entry`。阅读目录如获批，文章沿用 `data-nav=reader` 和原范围，`data-directory-host=entries/reader` 区分上下文 |
| 阅读与图片 | 保留 `reader-page`、`reader-shortcut-scope`、`reader-pagination`、`reader-bottom-bar`、`reader-image-viewer` 和 `reader-image-viewport` | `reader-meta` 增 `data-meta=source/author/published`，图片补 `reader-image` | 保留原文、标记、图片、上下未读与同订阅切篇。无作者或无 URL 不造空行或假链接 |
| 订阅与交换 | `feed-edit-form`、`feed-edit-original` | `feed-candidate-title`、`feed-total`、`feed-unread`、`feed-original-title`、`feed-edit-error`、`feed-edit-hint` | `feed-card-meta` 加 `data-meta=counts/refresh/error`。`data-field` 增 `feed-edit-name`、`feed-edit-url`。`data-action` 增 `close-feed-edit`、`reset-feed-title`、`cancel-feed-edit`。保留 `save-feed-edit` 和所有确认动作 |
| 设置与同步 | 沿用 `settings-form-grid`、`theme-advanced`、`theme-lab`、`settings-save-region`，为预览状态加 `data-preview` | 表单项加 `data-for` 对应原字段，保留 `settings-form-grid-item`、`page-intro`、`password-field` 和 `confirm-hint` | `data-action` 增 `toggle-theme-advanced`。保留文件、预设、保存、推拉、清除及密码显隐的现有标记 |
| 共享对话框 | `workspace-dialog`、`dialog-heading`、`dialog-body`、`dialog-actions` | `dialog-title` | `data-dialog=source-filter/feed-edit/directory`，保留 `data-anchored`。图片查看器仍单独管理 |

- 图标、文字、标签、值、单位、快捷键、说明、错误用 `data-part=icon/text/label/value/unit/shortcut/help/error` 区分。图标为装饰，确有图形且有文字切换需求的操作只画一份图标。纯字段、正文链接和原生输入不包第二个按钮。默认用原有可访问名称，aria-hidden 装饰不重复播报。动态计数、提示和历史兼容文本拼接后与原文相同。禁止解析已本地化字符串取数，直接使用现有值。
- 全局通知与页面并列，按 `data-notice` 定位。区分状态条 `data-feedback=live/visible`，普通阅读状态继续使用可访问的常驻 live region，错误和结果未知必须可见。退出提示仍归 Android。启动过渡沿用文章页，并用 `data-startup` 区分。`/feeds/:feed_id/entries` 与 `/entries` 共用列表，阅读两条路由共用正文。
- 控件唯一性按页面、对象和操作位置判定。例如每张卡片一个收藏动作，列表空结果和工具栏可以各自清除筛选，来源关闭叉与取消按钮因位置和名称不同而保留。新布局不再复制任一操作。原生 `details` 仍按 `open` 判断，不能用 CSS 强显关闭的内容。统一面板时归档和清除继续用相同控件，离开关闭的 `details` 才可对外展示。

## 状态与布局的验收边界

| 位置与拟增状态 | 约束和应失败的例子 |
| --- | --- |
| 导航 `data-search-open` | `--rssr-search: toggle` 保持默认关闭卸载和提交行为，`inline` 才允许常驻输入与导航并排。显式开启或聚焦才是活动会话，常驻不自动聚焦。搜索关闭后，隐藏同名表单不能阻断正文触摸。组词、选字、链接、图、快捷键、Tab 唤回两栏均单测 |
| 列表 `data-selection-mode` | 进入时允许零选择。已有 `data-has-selection` 和 `data-selected` 仍指实际勾选。默认始终显示原有勾选框和热区，新增模式按钮默认隐藏，主题可以改用显式进入按钮。选中即处于选择模式，显式退出清除本页勾选，在途批量时禁止用模式按钮清空勾选。离页仍由现有写入与离页回执规则处理。保留原清除、失效和同页保留规则，不把隐藏热区留在 Tab 序列 |
| 列表 `data-filter-open`、`data-source-open`、`data-options-open` | 统一面板可以在外保留未读和收藏快捷项，其余控件各一份。改读与收藏条件当即更新。来源全选、混选、清空、取消、应用均沿用原有草稿规则，不能将应用变成对所有筛选的提交。切形态不能清草稿、重发请求或用两个表单接同一输入 |
| 目录 `data-directory-open`、`data-directory-placement` | 取实际可用状态，沿用 `data-directory-collapsed` 和 `data-mobile-directory-open` 的兼容语义。`rail` 可收起，`drawer` 收起不启动阅读页请求。目录开关、会话、当前文章和测量分别判定。窄屏回宽屏只还原原先的侧栏状态 |
| 面板 `data-presentation` | 表示宿主已落实的 `inline / rail / popover / drawer / modal`。打开意图不等于已锁焦。编辑和图片必须模态。展示关停后要释放真实 dialog 与锁，原入口消失时选同页可见的合理后备目标。禁止用 `display:none` 隐藏已开启模态或以 `dialog[open]` 代替模态判定 |

`--rssr-navigation: separate / joined` 决定导航是否与已启用的目录合排，后者在抽屉中只有一个模态和一个返回处理者。读写布局值的顺序是读取常驻根的计算值、校验有限枚举、按意图落实、再回报实际状态。主题加载、保存、预览回滚、明暗或媒体条件变化以及稳定外框 ResizeObserver 都能触发重读。不根据 CSS 文本执行脚本，不利用选择器或属性触发写入。

**默认规则兜底。** 保留内置样式中的独立默认值，非法覆盖时回退到它们，JS 不复制断点。`--rssr-directory` 的 `off` 只用于阅读页，不能让列表丢失目录。主题不启用时不构建另一套隐藏面板。若必须改变父级，按确定布局一次挂载到一个位置，保留 Dioxus 对节点的所有权，禁止脚本搬动受管节点。宽窄切换、复杂输入法和预览回滚时检验焦点与光标。

**位置只传事实。** 当前弹窗在脚本里直接写 `margin/left/top`。建议报告锚点边界、可用视口、安全区与面板尺寸，CSS 使用原 12px 安全距离和 8px 间距计算默认位置。图片选择、打开方式、滚动锁、对齐测量、文件选择器与系统返回留宿主。页面上移除元素时清理监听与捕获。`reading_position.js`、`pull_refresh.js`、`shortcut_input.js`、`reading_controls.js` 一起检查真实交互范围，避免目录滚动变成正文手势。

## 改变导航位置时如何保持阅读位置

基线的[目录跟随](https://github.com/Develata/RSS-Reader/blob/e35ff32c953e11bbbbb95047bb2255306e14a5a1/crates/rssr-app/src/pages/entries_page/directory/adapter.js#L48) 用元素顶部不超过 96px 选当前条目，[位置保存](https://github.com/Develata/RSS-Reader/blob/e35ff32c953e11bbbbb95047bb2255306e14a5a1/crates/rssr-app/src/ui/reading_position.js#L13) 用底部超过 120px 选锚点。两种判据用途不同。在 1200×936 的正式 Web 上，用自定义 CSS 把顶栏固定为 184px 高，列表第 69 篇和正文第 11 段的底部都放在约 145px。两处仍被选作锚点，实际已被顶栏完全遮住。此例用了测试主题，默认布局没有这一遮挡。

- 宿主测量实际可读区域。只计与目标水平相交、当前可见且盖住内容的固定栏，分别处理上下边缘。沿用 96px 与 120px 的默认选取规则，在目标被完全遮住时排除它。侧栏即使等高于视口，也不能按全高顶栏处理。控件沉浸隐藏时不能仅凭保留的布局框扣除高度。
- 目录滚动仍避开真实目录标题。两处适配器共同改用已标记的标题行，保留原类名。设置数字错误的避让也要检验导航、保存栏与输入区的水平交集。对照默认、加高顶栏、侧栏和沉浸隐藏，复验同页锚点、切篇、返回与手动中断，保持原 2 秒恢复上限。
- 8px 移动容差、450ms 点按上限、280ms 等待选字是已有行为。只把可独立测试的判定和失效顺序放进共享规则。宿主测量行高、执行同步取消与计时，可以像现有 `JumpProgress` 一样投影离散转移。CSS 不能改变手势准入。

## 两份画板如何用同一结构

| 结构 | “一条轴线”测试样式 | 另一份设计提案 |
| --- | --- | --- |
| 桌面导航 | 1200px 导航、搜索和目录同栏，阅读页启用只读目录 | `app-nav-shell` 显示文字，右侧 `entry-directory-rail`，数字列不折行 |
| 列表 | 分组键放页边，按时间看来源、按来源看日期。勾选入口由触摸按钮进入 | 标题与元信息两行，未读强调条、常驻区与焦点态共用卡片和行内操作 |
| 筛选与窄屏 | 单面板，760px 与 390px 使用单一抽屉，手机阅读保留上下工具栏 | 平板收起目录，手机用底部抽屉，来源草稿仍有取消与应用 |
| 阅读与其他页 | 页边放现有阅读动作，订阅和设置标题共用页边列 | `--reader-measure` 调正文宽，保留吸底操作、来源编辑与设置反馈 |

42px 列表、30px 目录视觉样例不能用来缩小触控目标。未提供的独立刷新命令、阅读进度数据、跨页常驻列表、改配色及字体不属于本轮承诺。测试样式只检验结构，不能以新产品按钮、重复 DOM、伪元素文字、绝对坐标覆盖或修改共享规则来吻合画板。

## 证明契约的方法

- 由固定夹具枚举页面、状态、对象、预期次数和条件，用正式应用的渲染结果逐项检查。缺值对照应允许无作者、无日期、无上一条或无来源。对一张卡片删除一个标题标记或复制一个动作，检查须能报出状态和对象。仅扫描源码、只查整页“至少一个”或从同一份渲染结果生成期望值均不合格。
- 复查原有主题覆盖区域和已保存用户 CSS，含预览、取消、保存、重载。长中英标题、RTL 片段、缩放、明暗、减少动效、键盘及触控下不可遮挡主要动作。视觉重排仅限不改变阅读与操作顺序的区域。改变任务顺序需调整语义结构并复核焦点。
- 默认样式对比除像素外核对几何、可见文本、名称、可达性、焦点和后台请求。主题样式不能使无障碍名称丢失或把可见错误降为仅播报。原生真机、读屏与输入法人工证据独立记录。
