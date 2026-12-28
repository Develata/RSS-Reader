# 主题作者 Selector 参考

文章列表返回定位使用 `[data-layout="entry-card"][data-return-highlight="true"]`，短暂显示淡背景；不得把它解释为已读或收藏状态。主题应避免在这里改变尺寸、位置或加入闪烁动画。内部 `data-position-*` 字段用于 DOM 测量，不是主题稳定接口。

来源目录包含来源、月份和文章三级；时间目录包含月份、日期和文章三级。月份 / 日期文字沿用 `entry-directory-link` 定位，右侧独立的 `entry-directory-branch-toggle` 展开文章；文章按钮使用 `entry-directory-link[data-directory-level="article"]`，当前文章带 `aria-current="location"`。默认样式将各级箭头统一放在右侧，文章容器仅保留 8px 左缩进；标签先于展开按钮的 DOM 顺序与视觉、键盘顺序一致。主题应保留展开箭头的点击范围及键盘焦点，允许文章标题两行显示；展开层级不改变主列表的勾选语义。折叠路径的文章节点不常驻 DOM。

这份文档面向自定义主题作者，记录当前 UI 中可长期依赖的稳定样式接口。

目标：

- 优先依赖语义接口，而不是内部 DOM 层级
- 让页面重构不轻易打碎主题
- 给手写主题和 AI 生成主题提供同一份约束

> 顶栏交互更新：`app-nav-shell[data-state]` 使用 `normal` / `search` / `collapsed`。展开时可用 R；收起时仅保留 `data-action="toggle-nav"` / `data-slot="app-nav-toggle"` 窄箭头，触控范围至少 44×44px。R 的 `activate-home` 包含显式用户刷新，不能替换为 `data-nav="entries"`。旧 show/hide-top-nav、brand-name、reader-toolbar 已退役。来源改为 `open-source-filter` 打开的勾选弹层，完整名称在弹层中换行；旧横向来源 chip 已退役，弹层保留 `entry-filters-source-chip` 和 `entry-filters-source-unread-count`。`entry-pagination` 是页面 panel 的同级固定控件，主题应保留底部内容空间。完整行为见 [命令参考](./frontend-command-reference.md#home搜索与阅读交互)。

窄导航中的搜索输入应可换到下一行；默认容器断点为 328px，包含收起按钮的 48px 预留；搜索换行后使用首行箭头下方的完整行宽。主题覆盖导航宽度时应一起保留输入宽度和箭头触控空间，无新增选择器接口。

R 的可访问名称在全局文章页为“Read / 刷新全部订阅”，其他路由为“Read / 首页”；仍使用 `activate-home`。主题和自动化应依赖动作标记，保留与实际动作一致的名称，不将其写死为首页导航。

文章右侧已读／收藏使用 `[data-slot="entry-card-action"]` 图标按钮和 `aria-pressed` 状态。左侧 `select-entry` 是独立选择入口，16px 圆角方框、44px 点击范围。`data-selected="true"` 使用淡背景，不加整行描边；默认／悬停／键盘聚焦／已有选择分别表现。旧 `entry-controls-toggle` 与折叠标签已退役。

默认文章列表按 Penpot 03/01、03/03、03/05 排版。每行保留淡色底线，包括日期或来源分组的末行。未读标题字重 500，已读为 400。手机上正文标题和元信息占中列，右侧已读和收藏上下排列。短行高约 109 CSS px，长标题、来源和放大字体允许自然增高。

文章工具栏的四个状态筛选默认只显示图标，每个按钮保留 44 × 44 CSS px 的点击区域、悬停提示、可访问名称和按下状态。自定义主题仍可显示按钮中的 `[data-part=text]`。来源按钮内的 `[data-slot=source-caption]` 始终单行，计数的标签、数值和单位仍可单独排版。长计数或放大字体时按钮可以随内容加宽，保留下拉箭头；窄屏允许整组控件换行。

生效的搜索、已读、收藏和来源条件放在筛选栏下的 `entry-filter-summary`，文字槽位为 `entry-filter-summary-text`。摘要允许换行，主题应保留它；筛选栏现在常驻。`clear-entry-filters` 同时用于列表选项与有生效筛选时的空结果区域，不能假定它只出现一次，也不要用位置选择器隐藏其中一个入口。无筛选的空库／无订阅提示不显示额外清除按钮。

Reader 元信息的整体留白与分隔线应施加在 `reader-meta-block`，`reader-meta` 表示其中单行，避免每行重复增加块级间距。阅读页用 `data-reader-controls="visible|hidden"` 同时控制顶栏和底栏的绘制与命中。主题以 `--panel-strong` 提供玻璃底色，减少透明度、高对比度或缺少模糊支持时使用实色。显隐须保持正文位置和文末空间。底部四个按钮应适应等宽列，不能用超过列宽的最小宽度覆盖相邻点击区域。Amethyst Glass 已采用上述布局；旧预设保留身份，重新预览对应卡片并显式保存后取得新样式。

Reader 的操作成功信息保留在 `sr-only` live region 中，由按钮状态提供可见反馈；错误状态仍显示。主题不得把这一隐藏状态条改为占用正文空间的面板。

目录名称和计数按行换行，避免极端来源名挤掉计数。

文章列表目录的行为约束见[目录跟随设计](./entries-directory-follow.md)。目录内所有组按钮（含活动组）均可展开/收起，`data-active` 仅表示主列表当前位置，不能据此用 CSS 禁止点击或强制展开。`data-open` / `aria-expanded` 由 Rust 的当前交互状态决定；保留的 `data-open-base` 与实际展开值一致，不再表示旧的“活动覆盖前偏好”。`data-directory-epoch` / `data-directory-revision` 是内部提交同步标记，不是主题 API。

导航的箭头固定在导航容器右上侧，不依赖链接数量。收起时内容由 Rust 移除，主题不得保留不可见的导航占位；自定义侧栏布局需自行适配收起后的列宽。导航无尺寸过渡动画，避免收起时逐帧重排正文。

## 选择布局

在常驻的 `[data-page]` 上设置下列自定义属性，值用小写。可按视口或外层容器变化，避免用正在开合的面板尺寸决定自身形态。应用读取层叠后的值，仅接受表中列举的组合。未知值使用内置选择。样式层不增加请求权限。

| 属性 | 取值及作用 |
| --- | --- |
| `--rssr-directory` | 列表默认宽于 1000px 用 `rail`，其余用 `drawer`。阅读默认 `off`，只有指定 `rail` 或实际打开 `drawer` 才取目录。列表不能用 `off` 禁止目录 |
| `--rssr-navigation` | 默认 `separate`。`joined` 在打开的目录抽屉内合排唯一的导航和目录，宽屏用 CSS 将二者对齐 |
| `--rssr-search` | 默认 `toggle`。`inline` 同时保留标题搜索和导航链接，`data-search-open` 表示会话，`data-search-placement` 表示呈现方式 |
| `--rssr-filters` | 默认 `split` 保留来源弹窗、工具栏状态和列表选项。`inline`、`popover`、`drawer` 合为一个面板。内联可以移出焦点，后两种为模态 |
| `--rssr-quick-filters` | 统一面板默认 `none`。`unread-starred` 将未读和收藏留在工具栏 `[data-layout=entry-quick-filters]`。面板 `[data-layout=entry-status-filters]` 中不重复 |

合用抽屉使用 `[data-layout=workspace-navigation]` 容纳唯一的导航。搜索中短暂无匹配结果时保留输入框，空列表仍不可新开目录。组词期间暂缓会移动该输入框的布局切换。来源草稿与即时筛选分开，取消来源草稿不会撤销未读、收藏和归档筛选。主题应为键盘保留可见的开关和退出入口。

通用弹窗用 `[data-layout=workspace-dialog]` 结合 `[data-dialog=source-filter]`、`[data-dialog=directory]` 或 `[data-dialog=feed-edit]`。用 `data-presentation=inline|popover|drawer|modal` 区分已落实的形态。内置定位样式不使用 ID，兼容原有 ID。对于 `[data-anchored=true]` 的浮层，宿主报告 `--anchor-left`、`--anchor-bottom`、`--available-x`、`--available-y`，CSS 决定留白与限位。图片查看器保留独立 `[data-layout=reader-image-viewer]`。

不要用 `display:none` 关闭打开的模态层。布局切换不提交草稿。读屏与 Tab 按 DOM 顺序，CSS 不能替换控件、重写名称或改变操作顺序。保留可见焦点、命中宽高和输入法所需的空间。

## 文字、图标与数值

同一按钮用 `[data-part=icon]` 和 `[data-part=text]` 区分已有图形和文字。`data-alternative=icon|text` 是默认不绘制的备选内容。阅读底栏的图标钩子在 `reader-bottom-bar-icon` 容器上，快捷键是标签内的 `[data-part=shortcut]`。只隐藏装饰时保留可访问名称，按钮本身可点击的范围不能变小。原生输入、选项和正文链接仍用其原生语义。

计数与字段按实际内容拆为 `data-part=label|value|unit|help|error`。用 `[data-for]` 对应 `[data-field]`，例如 `[data-for=entries-page-size] [data-part=error]`。`[data-layout=status-banner]` 里的 `[data-slot=notice-message]` 受 `data-feedback=live|visible` 限定。live 只做辅助技术通知，visible 保留可见内容。

## 使用原则

订阅与设置页采用与文章工作区相同的两层布局：`app-nav-shell` 与 `page-main` 是 `data-page` 下的同级区域，外层页面不再绘制包住导航的大卡片。`page-main` 承载标题、状态信息和内容，默认使用 `surface-reader`、`radius-panel` 及 16px 内边距（600px 以下 12px）；页面外侧留白和导航的吸顶／收起行为保持共享。主题应通过 `data-page` 与 `page-main` 限定内容区域，不依赖内容是页面直属子节点。

订阅页的 `refresh-all` 位于 `exchange-header[data-section="saved-feeds"]`，新增订阅的 `feed-form` 只包含地址和添加操作。`feed-card-actions[data-state="idle"]` 的编辑、刷新、删除保持同一行和各自 44px 点击区域；`confirm`／`busy` 可扩展或换行。确认删除使用 `.button[data-variant="danger"]`，旁边为 `cancel-remove-feed`；提交后取消消失，删除按钮以原生 `disabled` 和 `aria-busy` 表示正在处理。主题不得把确认态压回只有图标的固定宽度，也不能用样式恢复禁用按钮的点击或悬停反馈。

设置内容采用单列分节，主题选择集中于 `theme-gallery`；CSS 编辑与导入／导出放在 `theme-advanced` 的原生 `details` 中。`settings-save-region` 位于内容之后并在底部吸附，包含统一保存按钮、草稿状态、结果和离页提示。主题应保留不透明底色、安全区留白和末尾内容空间，确保最后一个字段及键盘焦点可滚动到保存区之外；不要在主题内重新强制手机设置为两列。

- 优先使用：
  - `data-page`
  - `data-layout`
  - `data-slot`
  - `data-nav`
  - `data-action`
  - `data-field`
  - `data-state`
  - `data-variant`
  - `data-density`（兼容常量，固定为 `comfortable`）
- 其次使用明确公开的通用壳类：
  - `.app-shell`
  - `.button`
- `.status-banner`
- `.text-input`
- `.text-area`
- `.select-input`
- `.field-label`
- 避免依赖深层后代和匿名位置：
  - `.page > div:nth-child(3) > button`
  - `.entry-card > :first-child > :last-child`
- 如果只想改某个页面，先用 `data-page` 限定作用域

推荐：

```css
[data-page="feeds"] [data-action="remove-feed"] {
  order: 10;
}
```

不推荐：

```css
.page > div:nth-child(4) > ul > li > div > button:last-child {
  order: 10;
}
```

## AI 生成主题的最小约定

如果把这份文档直接喂给 AI 生成主题 CSS，建议约束成：

- 输出一份完整、可直接保存为 `.css` 的样式文件
- 不改行为，只改视觉和布局
- 优先覆写变量，再做少量结构性覆盖
- 不依赖未知 DOM 层级
- 不默认隐藏关键功能入口
- 只依赖本文档列出的稳定接口

推荐输出结构：

```css
:root {
  /* 变量层 */
}

/* 全局壳层 */
.app-shell { ... }

/* 语义布局与槽位 */
[data-layout="app-nav-shell"] { ... }
[data-slot="page-header-actions"] { ... }

/* 页面级布局 */
[data-page="feeds"] { ... }
[data-page="entries"] { ... }
[data-page="reader"] { ... }
[data-page="settings"] { ... }

/* 动作与字段 */
[data-action="add-feed"] { ... }
[data-field="feed-url-input"] { ... }
```

## 可直接复制给 AI 的提示模板

```text
请为 RSS-Reader 生成一份完整的自定义 CSS 主题。

约束：
- 只修改样式和布局，不修改任何行为
- 只依赖这份文档中列出的稳定接口：
  - :root 变量
  - data-page / data-layout / data-slot
  - data-nav / data-action / data-field / data-state
  - 明确公开的通用壳类
- 不依赖未知 DOM 层级
- 不默认隐藏关键功能入口
- 优先覆写变量，再少量重排布局
- 输出必须是一份可直接保存为 .css 文件的完整样式

目标风格：
- {在这里写用户想要的风格}

额外要求：
- {在这里写希望特别改动的点}
```

## 页面结构心智模型

把当前应用理解成 4 个稳定页面和公共壳层会更容易产出主题：

- 公共结构
  - `.app-shell`
  - `[data-layout="app-nav-shell"]`
- 页面
  - 订阅页：管理订阅、导入导出、统计概览
  - 文章页：文章列表、筛选、目录导航
  - 阅读页：正文阅读、元信息、分页导航
  - 设置页：主题与偏好、WebDAV 同步

如果用户要求“整体改版”，推荐优先修改：

- `.app-shell`
- `[data-layout="app-nav-shell"]`
- `[data-layout="settings-grid"]`
- `[data-layout="exchange-grid"]`
- `[data-layout="entries-layout"]`
- `[data-layout="reader-body"]`

如果用户要求“只换皮不改布局”，推荐优先修改：

- `:root`
- `.button`
- `.status-banner`
- `.text-input`
- `.select-input`
- `[data-layout="settings-card"]`
- `[data-layout="feed-card"]`
- `[data-layout="entry-card"]`
- `[data-layout="theme-card"]`

## 页面级接口

- `data-page="feeds"`
- `data-page="entries"`
- `data-page="reader"`
- `data-page="settings"`

这是最安全的页面级作用域入口。

## 导航接口

- `data-nav="feeds"`
- `data-nav="entries"`
- `data-nav="settings"`
- `data-nav="back"`
- `data-nav="feed-entries"`
- `data-nav="reader"`
- `data-nav="locate-entry"`
- `data-nav="previous-feed-entry"`
- `data-nav="next-feed-entry"`
- `data-nav="previous-unread-entry"`
- `data-nav="next-unread-entry"`
- `data-nav="entry-directory-month"`
- `data-nav="entry-directory-date"`

示例：

```css
[data-layout="app-nav-links"] [data-nav="settings"] {
  margin-left: auto;
}
```

## 动作接口

### 订阅页

- `data-action="edit-feed"`
- `data-action="save-feed-edit"`
- `data-action="cancel-feed-edit"`
- `data-action="close-feed-edit"`
- `data-action="reset-feed-title"`
- `data-action="add-feed"`
- `data-action="select-feed-candidate"`
- `data-action="cancel-feed-discovery"`
- `data-action="refresh-all"`
- `data-action="refresh-feed"`
- `data-action="remove-feed"`
- `data-action="cancel-remove-feed"`
- `data-action="export-config"`
- `data-action="import-config"`
- `data-action="export-opml"`
- `data-action="import-opml"`

### 文章与阅读

- `data-action="toggle-entry-selection"`
- `data-action="select-current-page"`
- `data-action="select-entry"`
- `data-action="mark-selected-read"`
- `data-action="archive-selected"`
- `data-action="group-by-time"`
- `data-action="group-by-source"`
- `data-action="open-source-filter"`
- `data-action="toggle-entry-filters"`
- `data-action="filter-read"`
- `data-action="filter-unread"`
- `data-action="filter-starred"`
- `data-action="filter-unstarred"`
- `data-action="toggle-archived"`
- `data-action="toggle-source"`
- `data-action="toggle-all-sources"`
- `data-action="apply-source-filter"`
- `data-action="cancel-source-filter"`
- `data-action="close-source-filter"`
- `data-action="toggle-entry-options"`
- `data-action="open-directory"`
- `data-action="close-directory"`
- `data-action="toggle-directory-branch"`
- `data-action="expand-directory-source"`
- `data-action="collapse-directory-source"`
- `data-action="open-original"`：原文外部打开入口（无 URL 时不渲染）
- `data-action="mark-read"`
- `data-action="toggle-starred"`

### 设置与同步

- `data-action="toggle-theme-advanced"`
- `data-action="save-settings"`
- `data-action="apply-custom-css"`
- `data-action="clear-custom-css"`
- `data-action="import-custom-css-file"`
- `data-action="export-custom-css-file"`
- `data-action="apply-theme-preset"`
- `data-action="push-webdav"`
- `data-action="pull-webdav"`
- `data-action="save-webdav-sync"`：记住当前端点并启用自动同步
- `data-action="clear-webdav-sync"`：停用自动同步并删除保存的凭据
- `data-action="toggle-password-visibility"`：密码框内的显示／隐藏切换；`data-state` 为 `shown` / `hidden`，同时带 `aria-pressed`
- `data-action="open-github-repo"`

### 外壳与恢复

- `data-action="dismiss-job-notice"`
- `data-action="dismiss-startup-failure"`
- `data-action="retry-settings-load"`
- `data-action="retry-settings-reread"`
- `data-action="reload-page"`
- `data-action="reload-anyway"`
- `data-action="sign-in"`
- `data-action="sign-in-anyway"`
- `data-action="activate-home"`
- `data-action="toggle-search"`
- `data-action="toggle-nav"`
- `data-action="show-entry-controls"` / `hide-entry-controls`（2026-10-24 退役）
- `data-action="clear-entry-filters"`
- `preview-mark-filtered-read` / `confirm-mark-filtered-read` / `cancel-mark-filtered-read` 已退役
- `data-action="entry-page-previous"`
- `data-action="entry-page-next"`
- `data-action="open-reader-image"`
- `data-action="close-reader-image"`

说明：

- 输入字段不再伪装成 action
- 结构容器不应使用 `data-action`
- 2026-10-29：`apply-selected-theme`、`remove-theme-preset`、`preset-theme-select`、`theme-preset-selector` 与 `theme-preset-quick-actions` 已退役；预设选择统一使用主题卡片，恢复默认使用 `clear-custom-css`。
- `apply-theme-preset`、`apply-custom-css`、CSS 导入和 `clear-custom-css` 保留动作名，但现在只修改草稿／预览；只有 `save-settings` 显式保存这些编辑。不要从 `apply` 字面推断已持久化。

## 字段接口

- `data-field="entry-search"`
- `data-field="source-search"`
- `data-field="feed-edit-name"`
- `data-field="feed-edit-url"`
- `data-field="entry-source-filter"`
- `data-field="entry-grouping-mode"`（2026-10-24 退役）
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
- `data-field="webdav-password"`：默认 `type="password"`，切换显示时为 `type="text"`
- `[data-slot="settings-form-grid-item"][data-span="full"]`：占满设置表单两列（WebDAV 的 Endpoint）
- `data-field="webdav-remote-path"`（2026-11-13 退役：配置固定为 Endpoint 文件夹里的 `rss-reader.json`）
- `data-field="webdav-saved-endpoint"`：已记住的端点（不含密码）
- `data-field="webdav-sync-status"`：最近一次同步结果；需要处理时 `data-state="invalid"`

## 布局与槽位接口

这些接口是现在主题和 CSS 完全分离最值得依赖的部分：

### 按区域查找

下表每个名称都是对应属性的完整值。阅读底栏、分页、跨页通知是与页面并列的区域。以 `[data-layout=app-workspace]` 限定整套应用，以 `[data-page]` 限定页内内容。对象、操作位置和页面共同决定唯一性。例如每个订阅卡片都有自己的编辑入口，工具栏和空结果区都可以各有一个清除按钮。

| 区域 | `data-layout` | `data-slot` |
| --- | --- | --- |
| 外壳 | `app-workspace`、`workspace-navigation`、`status-banner`、`exit-hint` | `app-notice`、`notice-message`、`pages-demo-notice`、`search-label`、`app-nav-toggle` |
| 对话框 | `workspace-dialog`、`dialog-body`、`dialog-heading`、`dialog-actions` | `dialog-title`、`confirm-hint` |
| 公共内容 | `page-main`、`stat-card` | `card-title`、`settings-card-header`、`stat-card-label`、`stat-card-value` |
| 列表工具栏 | `entries-main`、`entries-toolbar`、`entries-toolbar-title`、`entries-toolbar-actions`、`entry-group-toggle`、`entry-bulk-actions`、`entry-view-options`、`entry-view-options-body` | `entry-count`、`entry-visible-count`、`entry-selected-count`、`entry-archive-summary` |
| 行与分组 | `entry-group`、`entry-date-group`、`entry-source-group`、`entry-group-header`、`entry-list`、`entry-card`、`entry-card-copy`、`entry-card-actions` | `entry-group-title`、`entry-group-meta`、`entry-select-hit`、`entry-card-action`、`entry-card-source`、`entry-card-separator`、`entry-card-date` |
| 选择来源 | `entry-status-filters`、`entry-quick-filters`、`entry-filter-panel`、`source-choices`、`entry-filters-source-chip` | `source-caption`、`source-title`、`source-selection-count`、`source-filter-actions` |
| 翻页 | `entries-page-backlink`、`entries-page-state`、`entry-pagination`、`entry-pagination-summary`、`entry-pagination-actions` | `entry-pagination-status`、`entry-page-number`、`entry-page-count` |
| 目录 | `entry-directory-header`、`entry-directory-branch-heading`、`entry-directory-date-branch`、`entry-directory-month-branch`、`entry-directory-branch-toggle`、`entry-directory-articles` | `directory-scope`、`directory-status` |
| 单篇 | `reader-shortcut-scope` | `reader-body-html`、`reader-body-text`、`reader-bottom-bar-shortcut`、`reader-image` |
| 订阅 | `feed-compose-card`、`feed-discovery-candidates`、`feed-list`、`feed-list-state`、`feed-card-meta-group`、`feed-edit-form`、`feed-edit-original`、`exchange-card`、`exchange-card-actions` | `feed-compose-card-header`、`feed-candidate-title`、`feed-candidate-url`、`feed-card-url`、`feed-total`、`feed-unread`、`feed-original-title`、`feed-edit-hint`、`feed-edit-error` |
| 设置 | `settings-card-actions`、`settings-card-section`、`settings-form-grid`、`theme-presets`、`theme-lab-actions` | `settings-card-section-header`、`settings-card-section-title`、`settings-form-grid-item`、`password-field` |

### 状态与限定词

| 位置 | 稳定属性 | 解释 |
| --- | --- | --- |
| 列表页 | `data-selection-mode`、`data-has-selection` | `true` 或 `false`。可处于选择模式且尚未勾选，退出清空勾选。默认始终显示勾选框，主题隐藏时要连同热区移出 Tab 顺序，并显示 `toggle-entry-selection` |
| 列表页 | `data-filter-placement`、`data-filter-open`、`data-source-open`、`data-options-open` | 前者为 `split / inline / popover / drawer`。后面三者分别表示筛选打开、有来源选择、列表选项打开。默认选项用原生 `details[open]` |
| 分组与卡片 | `data-grouping-mode`、`data-group-level`、`data-variant=reading` | `time / source` 切换时，月份、日期和来源分组的作用不同。组标题可按 `primary / date / source` 选择。`data-read`、`data-starred`、`data-selected` 分别反映已读、收藏和勾选。操作是否选中看 `aria-pressed` |
| 列表与阅读页 | `data-directory-placement`、`data-directory-open`、`data-directory-collapsed`、`data-mobile-directory-open`、`data-navigation` | 形态为 `off / rail / drawer`。当前开启、侧栏收起偏好、抽屉开启分别判断。合排导航为 `joined`，独立为 `separate` |
| 目录 | `data-directory-host`、`data-directory-level` | `entries` 在列表定位，`reader` 按原范围切篇。级别含 `month / date / source / article`。不要改虚拟窗口占位或强制挂载折叠项 |
| 阅读元信息 | `data-meta` | `source / author / published`。无作者时省去对应行。正文状态看 `[data-layout=reader-body][data-state]` |
| 订阅元信息 | `data-meta`、`data-time` | `counts / refresh / error`。刷新时间按 `attempt / success` 区分。没有失败时省去错误行 |
| 设置与跨页反馈 | `data-preview`、`data-notice` | 前者指当前预览与保存外观不同。后者区分 `job / startup-route / settings-load / settings-reread / sign-in / reload`，不从提示文字推断动作 |

独立 Web 登录文档不加载用户样式。旧 `web-auth-*`、`page-section-row` 和早期文章筛选字段不属于当前主题接口。正文内清洗后的任意 HTML、滚动锁、请求代次和虚拟窗口测量属性也不在契约内。

### 应用壳

- `data-layout="app-nav-shell"`
- `data-layout="app-nav-topline"`
- `data-layout="app-nav-links"`
- `data-layout="app-nav-search"`

### 页面通用

- `data-layout="page-header"`
- `data-slot="page-section-header"`
- `data-slot="page-header-actions"`
- `data-slot="page-title"`

### 订阅页与设置页

- `data-layout="stats-grid"`
- `data-layout="feed-workbench-single"`
- `data-layout="feed-form"`
- `data-layout="exchange-header"` 与 `data-section="saved-feeds"`
- `data-layout="feed-card"`
- `data-layout="feed-card-actions"`
- `data-layout="exchange-grid"`
- `data-layout="settings-grid"`
- `data-layout="settings-card"`
- `data-layout="theme-gallery"`
- `data-layout="theme-card"`
- `data-layout="theme-advanced"`
- `data-layout="theme-lab"`
- `data-layout="settings-save-region"`

### 文章页

- `data-layout="entries-layout"`
- `data-layout="entry-groups"`
- `data-layout="entry-directory-rail"`
- `data-layout="entry-directory-nav"`
- `data-layout="entry-directory-section"`
- `data-layout="entry-directory-children"`
- `data-layout="entry-directory-grandchildren"`
- `data-layout="entry-directory-link"`
- `data-layout="entry-directory-toggle"`
- `data-layout="entry-top-directory"`（2026-10-24 退役）
- `data-layout="entry-top-directory-chip"`（2026-10-24 退役）
- `data-layout="entry-filters"`
- `data-layout="entry-filter-summary"`
- `data-layout="entry-filters-toggle"`（2026-10-24 退役）
- `data-layout="entry-filters-sources"`（2026-10-24 退役）
- `data-layout="entry-filters-source-grid"`（2026-10-24 退役）

### 阅读页

- `data-layout="reader-page"`
- `data-layout="reader-header"`
- `data-layout="reader-image-viewer"`
- `data-layout="reader-image-viewport"`
- `data-layout="reader-meta-block"`
- `data-layout="reader-body"`
- `data-layout="reader-pagination"`
- `data-layout="reader-bottom-bar"`

### 常用槽位

- `data-slot="app-nav-brand"`
- `data-slot="app-nav-brand-mark"`
- `data-slot="manual-refresh-status"`
- `data-slot="pull-refresh"`
- `data-slot="app-nav-search-input"`
- `data-slot="entry-directory-heading"`
- `data-slot="entry-directory-title"`
- `data-slot="entry-directory-meta"`
- `data-slot="entry-filters-sources-label"`（2026-10-24 退役）
- `data-slot="entry-filter-summary-text"`
- `data-slot="feed-card-title"`
- `data-slot="feed-card-meta"`
- `data-slot="entry-card-title"`
- `data-slot="entry-filters-source-unread-count"`（来源勾选项的未读说明）
- `data-slot="entry-card-meta"`
- `data-slot="page-intro"`
- `data-slot="reader-title"`
- `data-slot="reader-meta"`
- `data-slot="reader-bottom-bar-icon"`
- `data-slot="reader-bottom-bar-label"`
- `data-slot="theme-card-title"`
- `data-slot="theme-card-swatches"`
- `data-slot="theme-card-swatch"`
- `data-slot="theme-advanced-toggle"`
- `data-slot="settings-save-feedback"`
- `data-slot="settings-save-status"`
- `data-slot="settings-save-hint"`

## 状态与变体接口

### `data-state`

- `expanded | collapsed`
- `info | error | success`
- `pending | idle`
- `confirm | idle`
- 订阅行及操作组：`idle | confirm | busy`；确认前可取消，`busy` 表示删除已提交。
- 设置保存区：`clean | dirty | pending`；结果色调由同区的 `StatusBanner` 表达。
- `active | inactive`
- `available | unavailable`
- `read | unread`
- `starred | unstarred`
- `html | text`
- `empty | populated`
- 阅读页根节点：`pending | loaded | error`；`loaded` 表示当前路由文章内容已就绪，加载期间使用 `pending` 和 `aria-busy="true"`。

### `data-variant`

- `primary`：默认主按钮；不写 `data-variant` 的 `.button` 也使用同一主按钮样式
- `secondary`
- `danger`
- `danger-outline`

### `data-density`（已弃用）

列表密度选择已移除，统一沿用原默认“舒适”间距。根节点暂保留固定的 `data-density="comfortable"`，旧配置中的 `compact` 不再改变呈现，也不再匹配紧凑样式分支。新主题应使用 `.app-shell` 与语义布局选择器，不新增对密度属性的依赖。该属性随旧设置参数一起退役。详见[退役计划](../maintenance-backlog.md#移除旧列表密度参数)。

## 稳定通用类

以下 class 仍然是公开可依赖的通用样式接口：

- `.app-shell`
- `.status-banner`
- `.button`
- `.text-input`
- `.text-area`
- `.select-input`
- `.field-label`
- `[data-slot="reader-body-html"]`

说明：

- `[data-slot="reader-body-html"]` 是内容岛例外，可以继续依赖
- `.page`、`.app-header`、`.app-eyebrow`、`.app-subtitle` 已不由当前页面输出，不能作为新主题的入口

## 可用 CSS 变量

默认样式全部通过变量消费颜色、圆角、阴影与关键布局尺寸，分为两层。

### 第 1 层：基础调色板（长期契约）

- `--bg`
- `--panel`
- `--panel-strong`
- `--ink`
- `--muted`
- `--line`
- `--accent`
- `--accent-strong`
- `--shadow`
- `--font-display`
- `--font-ui`

在支持 `color-mix` 的引擎上，hover / 选中 / 焦点环等强调态会自动从
`--accent` 派生；只覆写 `--accent` / `--accent-strong` 即可让全部交互态跟随。

### 第 2 层：语义 token

应用底色与边线：

- `--app-bg` / `--app-bg-dark`：视口底色（亮 / 暗），默认使用纯暖米色 / 纯深灰；主题仍可覆写为自己的底色或底纹。
- `--control-border` 用于输入框、选择框和文本域的边界，默认继承当前主题的 `--muted`。
- `--line-soft`：组件级细边线（`--line` 用于分隔线与较强边框）

表面：

- `--surface-panel`：页面主面板背景
- `--surface-reader`：阅读页面板背景
- `--surface-card`：卡片背景（stat / feed / entry / settings / exchange）
- `--surface-veil`：半透明浮层（顶部导航壳、筛选区等）
- `--surface-chip` / `--surface-chip-hover`：胶囊、导航项、来源 chip
- `--surface-tint`：冷色点缀面（搜索框、主题实验室等）
- `--input-bg`：输入框背景

`--surface-panel` / `--surface-reader` / `--surface-card` / `--surface-veil` / `--surface-chip(-hover)` 是背景，可以写渐变；默认样式只把它们当底层背景使用。`--surface-tint` 会被叠成渐变色标，必须是颜色。

强调态（可被 `color-mix` 派生覆盖）：

- `--accent-soft`：选中 chip / 激活态背景
- `--accent-line` / `--accent-line-faint`：hover / 激活边框
- `--focus-ring-color` / `--focus-ring-shadow`：焦点环

状态与语义色：

- `--danger`
- `--status-info-bg`
- `--status-error-fg` / `--status-error-bg` / `--status-error-border`
- `--status-success-fg` / `--status-success-bg` / `--status-success-border`

阅读页：

- `--reader-ink`：正文颜色
- `--reader-measure`：正文行宽（默认 `72ch`）
- `--reader-title-size`：标题默认 `clamp(2rem, 3vw, 2.7rem)`，≤720px 为 `1.8rem`，≤480px 为 `1.6rem`。
- `--reader-body-size`：正文基准默认 `1.08rem`，≤720px 为 `1rem`。正文的最终字号始终乘用户设置的倍率。
- `--image-viewer-bg` / `--image-viewer-backdrop`：图片查看器与遮罩背景
- `--image-viewer-control-bg` / `--image-viewer-ink`：查看器关闭控件背景与文字
- `--reader-font-scale`：正文字号倍率（由设置页控制，主题不应覆写）

工作区尺寸在 [tokens.css](../../assets/styles/tokens.css) 定义。请在实际作用域上覆写。字号、间距等值不决定操作是否可用。

| 默认作用域 | 变量与默认值 |
| --- | --- |
| `:root` | `--font-size-page` 为 `1.8rem`，`--font-size-entry` 为 `1rem`。≤600px 时分别为 `1.5rem`、`0.94rem`。`--font-size-meta` 为 `0.8125rem` |
| `:root` | `--space-1`、`--space-2`、`--space-3`、`--space-4` 为 4、8、12、16px。`--entry-row-min-height` 为 72px，`--margin-column` 为 0px，用于预留页边栏 |
| `.app-shell` | `--workspace-panel-gap` 为 8px，`--radius-row` 为 12px，`--radius-selection` 为 3.5px。`--entry-text-indent` 为 56px，≤600px 时列表页覆写为 48px |
| `[data-layout=entry-directory-rail]` | `--directory-hit-size` 为 44px，`--directory-heading-height` 为 64px。触控目标独立于卡片最小行高 |

阴影与圆角：

- `--shadow-soft` / `--shadow-lift` / `--shadow-card` / `--shadow-float` / `--inset-highlight`
- `--radius-panel`（页面面板）/ `--radius-card` / `--radius-card-sm` / `--radius-control` / `--radius-pill`

按钮（所有 `.button` 与变体的完整样式接口；默认层级仿 Apple：
filled 主按钮 / tinted 次按钮 / filled 红色危险 / tinted 红色弱危险）：

- `--button-bg` / `--button-fg` / `--button-shadow`
- `--button-radius` / `--button-min-height` / `--button-padding`
- `--button-secondary-bg` / `--button-secondary-fg` / `--button-secondary-shadow`
- `--button-danger-bg`
- `--button-danger-outline-bg` / `--button-danger-outline-fg` / `--button-danger-outline-border`

默认交互为 hover 轻微变暗、按下轻微缩放；主按钮为纯色填充，
在支持 `color-mix` 的引擎上 `--button-secondary-bg` 会自动从 `--accent` 派生。

布局尺寸：

- `--shell-max-width`：应用内容最大宽度（默认 `1080px`）
- `--rail-width`：文章页目录栏宽度（默认 `200px`）

动效：

- `--transition-quick`：交互过渡（默认 `120ms ease`）

### 覆写建议

- 换肤优先覆写第 1 层；需要精修再动第 2 层。
- 亮色模式在 `:root` 覆写即可生效；如需同时定制暗色模式，在
  `.theme-dark`（以及 `@media (prefers-color-scheme: dark)` 下的
  `.theme-system`）中覆写同名变量。内置主题是「一个主题 = 一份完整 CSS」：
  亮色与暗色各自覆盖默认 `.theme-dark` 里全部随模式翻转的 token，不回落到
  默认配色（`crates/rssr-app/tests/test_builtin_theme_contracts.rs` 校验）。
  Amethyst Glass 是参考实现。只写 `:root` 的自定义主题会在暗色外观下
  混入默认暗色配色；只想要单一配色时，把同一组变量同时写进 `:root`、
  `.theme-dark` 与 `.theme-system`，此时设置页的「外观」不再起作用。
- 暗色的 `--button-secondary-bg` 是中性石板色字面量，不随 `--accent` 派生；
  自定义主题在暗色里想要带强调色的次按钮，需要自行覆写它。
- `body` 在 `.app-shell` 之外，读不到主题类上的变量：想让视口底纹随
  亮暗切换，需要用 `body:has(.theme-dark)`（及 `.theme-system` 的媒体查询
  变体）显式声明，或只覆写 `--app-bg` / `--app-bg-dark`。
- 结构规则里随亮暗翻转的颜色，建议提炼成主题局部变量（如
  `--glass-card-border`），在 `:root` 与 `.theme-dark` 各给一份值，
  结构规则本身保持模式无关。
- 性能约定：不要用 `background-attachment: fixed`（会破坏滚动快速路径，
  改用 `position: fixed` 的 `body::before` 合成层）；`backdrop-filter`
  模糊半径尽量 ≤ 12px 且避免整页大面积叠加；自带位移/过渡动效的主题
  应提供 `@media (prefers-reduced-motion: reduce)` 回退。
- 改按钮和布局尺寸时优先用 `--button-*`、`--radius-*`、`--shell-max-width`、
  `--rail-width`、`--reader-measure`，而不是重写结构选择器。

## 响应式职责与可访问性约束

这些断点解决不同层级的问题，不要求统一为一个数值：

| 范围 | 当前断点 | 职责 |
| --- | --- | --- |
| 基础页面布局 | 视口 ≤ 720px | 缩减页面留白，目录、表单和工具栏适应手机宽度 |
| 极窄页面 | 视口 ≤ 480px | 进一步压缩间距和网格列数，保留动作触达 |
| 导航搜索 | 容器 ≤ 328px | 搜索框换到下一行，预算包含箭头占位，与视口宽度独立 |

主题需要分别验证这些边界的两侧。默认按钮与原生 checkbox 应继承主题颜色；禁用按钮不得保留可点击的 hover/按压反馈。保持原生 `disabled` 语义，不以 CSS 独立推断可操作状态。

基础 `.button:disabled` 降低透明度、移除阴影并显示禁用光标；主题覆写 hover / active 时也需排除 `:disabled`。原生 checkbox 使用 `accent-color: var(--accent)`，继续保留浏览器的键盘操作和系统回退。

页面主标题使用 `h1`，小节依次为 `h2` / `h3`；应按 `data-slot` 定义字号，不依赖标签的浏览器默认尺寸。动态 `data-layout="status-banner"` 空闲时仅保留隐藏的 live region，此时没有 `.status-banner` 视觉 class；不要通过布局选择器重新给空区域添加边框或占位。

键盘用户必须能看到当前焦点，焦点环不能被圆角容器、裁剪或固定底栏遮住；浏览器原生焦点可满足要求，不强制每个链接重复一套自定义 outline。主题不得移除焦点指示而没有替代。Reader 的字符快捷键仅在阅读区焦点内生效；装饰图标的形状不能作为唯一状态表达。

`data-layout="reader-shortcut-scope"` 使用 `--focus-ring-color` 绘制焦点轮廓；收藏按钮同时发布 `aria-pressed` 与既有 `data-state`，主题不能以隐藏装饰图标为由省略状态区分。

可访问性验收目标：普通文本与实际背景至少 **4.5:1**，大文本至少 **3:1**；识别控件和状态所必需的非文本视觉信息与相邻颜色至少 **3:1**。禁用控件有规范例外，但仍应可辨认。数值必须基于透明层、渐变和实际相邻背景合成后的颜色，不能只测 `--muted` / `--bg` 就宣布整个主题通过。检查默认主题与 Amethyst Glass 的浅色、深色、跟随系统模式；原生 checkbox 和系统高对比模式保留浏览器回退。

依据：[WCAG 文本对比度](https://www.w3.org/WAI/WCAG22/Understanding/contrast-minimum.html)、[非文本对比度](https://www.w3.org/WAI/WCAG22/Understanding/non-text-contrast.html)、[焦点可见](https://www.w3.org/WAI/WCAG22/Understanding/focus-visible.html)、[字符快捷键](https://www.w3.org/WAI/WCAG22/Understanding/character-key-shortcuts.html)。这是验收要求，不代表当前所有内置或用户主题已获完整符合性结论。

## 常见定制示例

### 1. 把设置导航挪到最右边

```css
[data-layout="app-nav-links"] [data-nav="settings"] {
  margin-left: auto;
}
```

### 2. 调整订阅页 OPML 文本框高度

```css
[data-page="feeds"] [data-field="opml-text"] {
  min-height: 12rem;
}
```

### 3. 强调确认删除按钮

```css
[data-page="feeds"] [data-action="remove-feed"][data-state="confirm"] {
  min-width: 7rem;
  font-weight: 700;
}
```

常态图标按钮保留 44px 点击区域；确认态与就近取消应允许换行，不能挤占相邻操作。

### 4. 优化阅读页排版

```css
[data-page="reader"] [data-layout="reader-body"] {
  max-width: 72ch;
  margin: 0 auto;
  font-size: 1.12rem;
  line-height: 1.9;
}
```

### 5. 自定义阅读底栏动作样式

```css
[data-page="reader"] [data-action="mark-read"],
[data-page="reader"] [data-action="toggle-starred"] {
  border-radius: 999px;
  padding: 10px 14px;
  min-width: 5.5rem;
  font-weight: 700;
}
```

### 6. 重排筛选区

```css
[data-page="entries"] [data-layout="entry-filters"] {
  display: grid;
  grid-template-columns: 1fr 1fr;
  gap: 12px;
}
```

## 生成后自检清单

- 是否只改了样式，没有假设 Rust 行为会变化
- 是否优先使用了 `data-page / data-layout / data-slot / data-action / data-field / data-nav`
- 是否避免依赖深层 DOM 层级
- 是否没有默认隐藏关键功能入口
- 是否在桌面宽度和窄屏宽度下都没有明显溢出
- 是否没有依赖仓库里不存在的外部资源
- 是否检查键盘焦点、禁用/忙态、真实背景对比度，以及浅色/深色/跟随系统模式

## 将示例主题应用到应用中

- 点击内置主题卡片只预览该主题，`theme-card[data-state="active"]` 和按钮 `aria-pressed` 表示当前草稿的主题身份，不代表已保存。
- 默认主题卡片的“恢复默认”清空草稿 CSS 并预览；同样须点击“保存设置”才保留。
- CSS 文本编辑本身不注入样式；“预览当前 CSS”或 CSS 文件导入校验后更新预览，显式保存才写入配置。普通页内导航离开设置会丢弃未保存草稿与预览；Web 的版本更新／重新登录恢复流程仍按既有规则暂存草稿。
- 预览不连带保存其他设置；“保存设置”统一提交当时已编辑字段，保存期间的新编辑仍为草稿，失败保留草稿及当前预览。
- 已保存 CSS 是版本快照，升级不会自动改写。旧版内置主题仍识别为对应预设；即使卡片显示“当前已选”，重新点击该卡片预览并保存，才会采用仓库中的新版样式。
- Atlas Sidebar、Newsprint、Midnight Ledger 已下线（Midnight 的墨青配色并入默认主题的深色外观）。已保存的这些 CSS 仍原样生效，设置页识别为「已下线的内置主题」并提示更换；冻结副本在 `assets/themes/legacy/`。

### 在设置页中使用

1. 打开对应的主题文件
2. 复制 CSS 内容
3. 展开“设置 → 高级：自定义 CSS”，粘贴到编辑框
4. 点击“预览当前 CSS”检查样式与可操作性
5. 点击底部保存区的“保存设置”保留修改

### 用 CLI 应用

```bash
cargo run --locked -p rssr-cli -- save-settings --custom-css-file assets/themes/amethyst-glass.css
```

## 阅读元信息与来源未读数

`reader-meta-block` 内顺序为订阅名、可选作者、发布时间及独立 `open-original` 链接。
长文本允许换行；原文入口触控高度至少 44px。原生复用 Dioxus 的外部导航处理器，
Web 使用 `_blank` 与 `rel="noopener noreferrer"`，不触发阅读状态重置。
完整时间显示设备本地数值偏移，零偏移或回退显示 UTC；卡片与年月日分组共用加载时转换后的时间。

来源未读数字已移至 Subscribe，来自 `FeedSummary.unread_count`，不受当前文章筛选影响。

## 阅读工作区样式接口（2026-10-24）

默认样式补充于 `assets/styles/reading-workspace.css`，颜色继续消费主题 token。新增 `--selection-line`、`--selection-line-active`、`--selection-hover`、`--selection-row-bg` 从当前 shell 的主题派生；不要把变量固定在根节点造成深色模式失配。

- 列表 `entries-main` 与 `entry-directory-rail` 为独立面板，8px 间距；目录默认在 ≤1000px 时收起，`open-directory` / `close-directory` 控制显示。旧横向 `entry-top-directory` / chip 已退役。
- 工具栏右侧依次为批量已读、批量归档、列表选项、目录，点击区域保持 44px。主面板内部宽度 ≤800px 时筛选和分组移到下行，手机进一步压缩按钮间距；不按主题名称硬编码布局。计数在标题区域内省略，保留完整文本及 title。
- 目录标题及收起按钮整行内部吸顶；条目滚动容器不变。固定标题从 `--panel-strong` 派生不透明背景，主题应保留其遮挡能力及收起按钮的点击区域，不用透明覆盖破坏滚动可读性。
- `open-source-filter` 打开 `#source-filter-dialog`；`.source-choice` 保留完整名称，`apply-source-filter` 应用。来源名称与 URL 的编辑只在 Subscribe 的 `edit-feed` / `#feed-edit-dialog` / `save-feed-edit`。
- `select-entry`、`select-current-page`、`mark-selected-read`、`archive-selected` 是当前多选动作接口；已读／收藏状态按钮原 `mark-read` / `toggle-starred` 保留。旧 `entry-bulk-read` 和 preview/confirm/cancel-mark-filtered-read 已退役。
- 来源／时间使用 `[data-layout=entry-group-toggle]`、`group-by-source` / `group-by-time`、`aria-pressed`，替代 `data-field=entry-grouping-mode` 的 select。
- `entry-pagination` 与页面同级，默认底部居中，两箭头靠近。主题必须保留 safe-area 与内容末尾空间，不能把箭头拉到面板两端。
- `stats-grid` 卡片 `data-stat` 为 `feeds` / `entries` / `unread` / `archived`。文章的来源筛选面板仍为各来源显示未读数。

下方历史选择器清单如包含已退役项，以本节及命令参考中的迁移说明为准；保留其它现有布局／槽位供主题继续使用。

## 网站首页发现候选

`[data-layout=feed-discovery-candidates]` 垂直排列候选；`[data-action=select-feed-candidate]` 是至少44px的选择按钮，`[data-slot=feed-candidate-url]` 显示可换行地址；取消为 `data-action=cancel-feed-discovery`。样式位于 assets/styles/workspaces.css。
