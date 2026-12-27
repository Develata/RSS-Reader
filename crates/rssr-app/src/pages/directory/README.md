# 目录模块维护入口

目录只组织已有文章。列表页传入定位回调，阅读页按已有来源范围传入切篇回调。查询、已读与收藏、订阅均由外层负责。时间路径是“月份 → 日期 → 文章”，来源路径是“来源 → 月份 → 文章”。两者共用文章分支和叶节点。

## 先按职责找到入口

| 修改内容 | 入口 | 保持的边界 |
| --- | --- | --- |
| 展示快照、文章身份、全局页码 | [共享目录模型](../../../../rssr-presentation/src/directory/mod.rs) | 复用当前页、完整目录与最新文章的 Arc |
| 阅读页请求和回执 | [阅读页](../reader_page/directory.rs)和[查询身份](../../../../rssr-presentation/src/article_list/reader_directory.rs) | 只在面板打开时读取。离开列表不保留列表会话。阅读标题直接切篇，列表标题仍定位 |
| 分组树与控件结构 | [view.rs](view.rs) | `article_branch` 共用标签→展开按钮→文章的结构；读取状态，不写控制器 |
| 展开、跟随／手动、上下文失效 | [共享控制器](../../../../rssr-presentation/src/directory/controller.rs) | 纯 Rust 状态转移；不读取 DOM 或执行 I/O |
| Dioxus 生命周期与页面命令 | [../directory.rs](../directory.rs) 的 `DirectoryBridge` | 仅列表页将 `set_page` 送入 session / intent，保留 epoch / revision 提交顺序 |
| 点击／键盘归因、测量、实际滚动 | [adapter.js](adapter.js) | 只提供宿主事实和执行能力；不另存业务状态 |
| 消息解码与通道结束 | [transport.rs](transport.rs) | 区分单条坏消息和传输关闭，不把解码失败当作正常状态 |
| 可变行高与窗口范围 | [共享窗口](../../../../rssr-presentation/src/directory/window.rs) | 独立 Rust 模型；56px 是未测量估计，不是固定行高 |
| 虚拟文章挂载与窗口桥接 | [virtual_articles.rs](virtual_articles.rs)、[window_adapter.js](window_adapter.js) | 复用 `DirectoryModel::resolve_article` 和 `DirectoryArticle`，不复制身份／分页规则 |
| 箭头、缩进和响应式外观 | [reading-workspace.css](../../../../../assets/styles/reading-workspace.css) 的 Directory 块 | 保持稳定 `data-layout` / `data-slot`；共享按钮基础样式，目录几何变量仅作用于 rail |

## 修改时必须守住的关系

- 列表按可读范围定位，不能把完全被浮栏遮住的文章当成当前行。阅读页由当前文章决定路径，正文滚动不重置用户在目录中的手动浏览。两处都等当前渲染版本提交后才对齐。
- 目录和虚拟窗口的 DOM 清理与 Dioxus 通道结束是两件事。节点消失或窗口过期时，立即停止监听、测量和回焦，丢弃在途回执。等 Rust 的 `null` 停止消息后，脚本才可返回。安装时未找到节点也要等这次停止。

- `DirectoryModel` 的 `page` 与 `entries` 是不同身份：渲染 props 用 Arc 身份比较，交互重置使用较窄的 `DirectoryResetIdentity`，不要把任意 presenter 变化都变成目录重置。
- `resolve_article` 同时校验全局 `(index, id)`，再计算目标页。过期或越界引用返回 `None`；普通和虚拟分支都跳过它，不能按下标误展示另一篇文章。不要使用窗口内下标计算页码。
- 阅读顺序由[共享分组](../../../../rssr-presentation/src/article_list/groups.rs)统一负责：时间树的日期下按（全局页号、来源名称、来源 ID）建立页内来源段，目录仅拍平这些段，不维护自己的排序规则。两种模式都必须满足“分支的完整目录顺序 = 各页对应分支阅读顺序依次拼接”；保留所有全局引用。
- `ArticleBranch` 只是借用两种投影中已有字段的显示描述，不持有状态，不克隆树。分支类型替代语义不明的 `true / false` 参数。
- 月份／日期标签负责定位；右侧 `entry-directory-branch-toggle` 负责展开。DOM 顺序与视觉、Tab 顺序一致。父级 group toggle 与文章 branch toggle 的行为不同，不合并为一个含糊的动作。
- `data-directory-kind`、`data-directory-anchor`、`data-directory-group-anchor`、`data-directory-page` 连接视图与 adapter；`aria-expanded` / `aria-controls` 连接控件与文章容器。调整内部类名时保留这些语义接口。
- `article_branch` 返回键控根节点；分支集合直接迭代这些节点。虚拟文章也必须保持键控行在迭代器根部，不包裹无 key 的逐行片段，否则移动窗口可能丢失焦点。
- `VIRTUAL_ARTICLE_THRESHOLD` 仅决定小分支直接渲染或超过 80 篇后窗口化；不得改变完整查询投影、选择范围或跨页身份。
- 样式中的 `--directory-hit-size` 同时决定分支点击区域、父级箭头居中位置和计数预留；父级／分支箭头分别为 6px / 5px，文章容器缩进为 8px。修改几何后需要运行实际浏览器回归。
- 目录保留原 rail 滚动容器，标题与收起按钮整行内部吸顶。跟随对齐、窗口测量和键盘定位的可见上界必须取标题底边；不要把标题占用的空间算入文章窗口。键盘定位后仅在本轮行高测量稳定前保持目标可见，新的指针或滚轮操作立即取消这项保持。

## 验证入口

1. `cargo fmt --all --check`
2. `cargo test -p rssr-app --locked directory::`
3. `cargo clippy -p rssr-app --all-targets --locked -- -D warnings`
4. 使用与锁文件匹配的 dx 0.7.9：`dx build --platform web --package rssr-app --release --locked --debug-symbols false`。release 保留完整优化，省去会触发本机 Binaryen DWARF 写出异常的调试信息；不要仅凭 dx 退出 0 判断优化成功，见[构建验收说明](../../../../../docs/testing/release-ui-runner.md#web-release-构建约定)。
5. 用 `PUBLIC_DIR=target/dx/rssr-app/release/web/public` 指向刚构建的产物，依次执行已有脚本 `scripts/browser/rssr_directory_offline_regression.cjs` 和 `scripts/browser/rssr_directory_window_acceptance.cjs`。脚本使用隔离无头 Chrome 和离线样例；依赖解析按本机已有 Playwright 安装设置。
6. `scripts/browser/rssr_directory_page_order_acceptance.cjs` 覆盖 5000 篇同日多来源夹具，逐帧检查来源交界处往返滚动、固定标题、手机/平板浮层、浅深色、勾选保留与末篇跨页定位；已接入 CI。

7. `cargo test --locked -p rssr-presentation --test reader_directory` 验证独立消费。`bash scripts/run_ui_workflows.sh workspace` 使用同一提交构建的服务端、夹具和静态页，覆盖列表与阅读页的查询、焦点、锚点、窗口和过期回执。

身份／分页规则修改需覆盖过期 ID、越界引用、页边界；视图／样式修改需覆盖时间与来源分组、手机浮层、鼠标／键盘展开。窗口路径修改还需检查焦点、跨页和收起后恢复；专项入口见下列契约。

现行产品语义见[目录跟随契约](../../../../../docs/design/entries-directory-follow.md)，宿主与控制器约束见[原生界面前置边界](../../../../../docs/design/native-ui-preparation.md)，主题稳定接口见[主题作者参考](../../../../../docs/design/theme-author-selector-reference.md)。历史验收不代替本次修改后的验证。
