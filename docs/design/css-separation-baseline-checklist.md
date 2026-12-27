# CSS 完全分离基线清单

## 目标

这份清单用于维护当前 UI 的 CSS 分离基线，避免后续主题、页面和组件继续回退到以下旧模式：

- 依赖深 DOM 层级和匿名子节点
- 依赖位置选择器驱动业务语义
- 把页面结构 class 误当成对外稳定接口
- 把主题覆写写死在具体组件实现细节上

当前判断口径是：

- 页面和主题优先依赖稳定的 `data-*` 语义接口
- class 只保留给设计系统 primitive、utility 或组件内部实现
- 共享 Rust 负责规则与标签，页面给出真实语义，宿主处理输入、焦点和测量。样式只使用已公开的展示选项

## 当前基线

### 已稳定的公开接口

- 状态接口：
  - `data-state`
  - `data-variant`
  - `data-density` 仍保留兼容常量 `comfortable`，不再是偏好项
- 结构接口：
  - `data-layout`
  - `data-slot`
  - `data-page`
  - `data-nav`
  - `data-action`
  - `data-field`
  - `data-context`
  - `data-list-edge`
  - `data-part`、`data-alternative`、`data-meta`、`data-for`、`data-dialog`

字段和枚举的作用域以[主题作者参考](theme-author-selector-reference.md)为准。[选择布局](theme-author-selector-reference.md#选择布局)说明可改变实际面板形态的五个 CSS 属性，具体约束见[页面与宿主界面](css-complete-shell.md)。

### 已完成的主要迁移

- 状态语义已从旧 modifier class 迁到数据属性：
  - `status-banner.*` -> `data-state`
  - `button.*` -> `data-variant`
  - `app-shell.density-*` 曾迁到 `data-density`；列表密度功能现已退役，属性只暂留兼容常量
  - 主题卡、来源筛选 chip、阅读底栏按钮 -> `data-state`
- 页面结构和阅读壳已补齐稳定布局语义：
  - 导航壳、阅读页、顶部目录、侧边目录、筛选区、Web 门禁壳均已迁到 `data-layout` / `data-slot`
- 阅读列表边界语义已收口：
  - 原先依赖 `:first-child` / `:last-child` / 邻接选择器的边界判断改为 `data-list-edge`
- 内置主题首轮旧 selector 已清掉：
  - `.app-nav*`
  - `.reader-page*`
  - `.entry-filters*`
  - `.button.secondary/.danger/.danger-outline`
  - `.theme-card.is-active`

## 允许保留的 class 边界

### 设计系统 / 全局 primitive

- `app-shell`
  - 作为应用壳根类保留。
  - 列表密度不再是运行时状态；不恢复 `density-*` 类或紧凑样式分支。
- `theme-light` / `theme-dark` / `theme-system`
  - 当前仍可作为主题根状态类保留。
  - 如果后续统一成 `data-theme`，应单独立项，不混在页面槽位收口里推进。
- `button`
- `text-input`
- `text-area`
- `select-input`
- `field-label`
- `icon-link-button`
- `inline-actions`
- `inline-actions__item`
  - 这些属于 design-system primitive，不需要为了“完全分离”强行公开成页面语义接口。

### Utility / a11y

- `sr-only`
- `sr-only-file-input`

这类 class 必须保留为 utility，不做语义化改造。

### 组件内部实现

- `reader-bottom-bar__button`
  - 当前状态语义已通过 `data-state` 暴露。
  - 按钮本体 class 可以继续作为阅读底栏内部实现。

## 允许存在的例外

### `reader-body-html`

- 这是正文内容岛，不属于稳定页面壳语义。
- 其中标签级样式允许继续使用元素选择器和内容容器限定。
- 后续如需收口，只能按“内容渲染策略”处理，不能机械替换成大批 `data-slot`。

### 主题内的直接子布局规则

- 仅当某主题确实需要控制壳层直系布局时，允许保留有限的直接子选择器。
- 前提是页面入口已经先暴露 `data-layout` / `data-slot`，主题只在这些稳定入口上做补充，而不是反过来猜结构。

## 审查命令

### 审查 CSS 中剩余 class selector

```bash
rg --pcre2 -o '(^|[,\\s])\\.[A-Za-z][A-Za-z0-9_-]*(?=[\\s:{.#\\[,>+~)]|$)' assets/styles assets/themes -S
```

### 审查 Rust DOM 中直接输出的 class

```bash
rg -o 'class: "[^"]+"' crates/rssr-app/src -S
```

### 审查深选择器

```bash
rg -n "(^|[,{])[^{}]*(>|\\+|~)[^{}]*\\{" assets/styles assets/themes -S
```

### 审查标签选择器是否越过稳定语义边界

```bash
rg -n "\\.[A-Za-z][A-Za-z0-9_-]+\\s+(h[1-6]|p|ul|ol|li|img|figure|button|span|div|input|textarea|select)\\b|\\]\\s+(h[1-6]|p|ul|ol|li|img|figure|button|span|div|input|textarea|select)\\b" assets/styles assets/themes -S
```

## 下一轮判断规则

遇到一个 class 或 selector 时，按下面顺序判断：

1. 它是否表达页面公开语义？
2. 它是否已经有现成的 `data-layout` / `data-slot` / `data-state` 可替代？
3. 它是否只是 design-system primitive 或 utility？
4. 它是否只是组件内部实现，不应暴露给主题作者？

只有第 1 类缺失语义接口时，才继续迁移到 `data-*`。

不要再做这些事：

- 为了“看起来更纯”把所有 class 一次性改成 `data-*`
- 在没有页面语义需求时额外制造新公开接口
- 让主题继续依赖匿名节点顺序或深层嵌套

## 每次变更必须复核的场景

1. 对照[基线标记](../testing/evidence/2026-12-27-css-shell/hooks.tsv)。按页面、对象和操作位置断言数量，尤其是每张卡片和每个字段。合法重复的两处清除筛选分别核对。删除首行的标题标记或复制收藏按钮都应触发失败。
2. 标签、值和单位可分别选中。切换图文后仍有原可访问名称、可见焦点和触控热区。未展开的 `details`、已关闭的弹窗和隐藏的输入框不接管输入。选择模式与非空勾选分开，取消来源草稿不能撤销已生效的状态筛选。
3. 同一份搜索、筛选和目录控件在预览、撤销、缩放、模态切换时保留输入和焦点。默认阅读页没有目录请求和隐藏目录。空来源、过期响应、完全被顶栏盖住的条目都不能指向错误文章。
4. 统一尺寸只改 [tokens.css](../../assets/styles/tokens.css) 中有复用意义的变量。保留系统字号、断点覆盖、对比度、减弱动效和安全区。用默认主题与 Amethyst Glass 分别对照明暗色、1200 / 760 / 390 三档相同数据，记录原图、元素几何和所有差异。
5. [一条轴线](../../tests/fixtures/themes/one-axis.css)仅供回归。通过真实设置页粘贴、预览、撤销、保存、重载和服务器读回。不能依赖私有类、DOM 序号或额外预设。

## 自动化入口

按 [Web CI](../../.github/workflows/ci.yml) 构建同一提交的 `rssr-web`、夹具和正式 Web 静态文件。使用新的证据目录。

```bash
cargo test --locked -p rssr-app --test test_default_style_token_contract --test test_builtin_theme_contracts
node --test scripts/browser/reader_tap_timing.test.cjs scripts/browser/webview_listener_lifetime.test.cjs
bash scripts/run_ui_workflows.sh web
```

[主题巡检](../../scripts/browser/rssr_css_shell_acceptance.cjs)写出 `workspace/css_shell/acceptance.json`。图片与离页标记见 `reader_host`，归档与订阅编辑见 `workspace`，WebDAV 见 `native_preparation`，启动和会话错误见 `web/acceptance`。静态演示通知和 Android 退出提示分别由 Pages 与 Android 脚本验证。CSS 场景作为[发布矩阵](../testing/release-ui-coverage-matrix.md)中既有流程的必需见证，不增加流程编号。

## 完成标准

满足以下条件即可认为当前 CSS 分离基线稳定：

- 页面和主题不再依赖深 DOM 层级表达主语义
- 主题覆写优先使用稳定 `data-*` 接口
- 保留 class 的用途能清楚归类到 primitive、utility 或内部实现
- 新增页面改动可以通过 selector 审查，不再反复回退旧模式
