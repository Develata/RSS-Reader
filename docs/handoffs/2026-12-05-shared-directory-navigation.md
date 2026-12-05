# 文章目录定位与重置共享 Rust 库

| 项目 | 记录 |
| --- | --- |
| 日期与作者 | 2026-12-05，Codex |
| 基线 | 远端 `main` 和本地主线均为 `fcbc09d1`。沿用其上的两份盘点文档 `7bb1433d`、`aa007ecf`。 |
| 工作分支 | `codex/shared-directory-navigation` |
| 提交 | 先更新设计契约 `d311c343`，再实现并验收 `dcabbd12`。本记录与验收摘要单独提交。 |
| 状态 | `validated`，本地候选。发布标签不适用。 |

## 工作摘要与影响范围

多端共享清单第 1 项已接入现有应用。独立 Rust 程序可以用同一个目录控制器计算目标文章、目标页和分支内的行号，判断何时重置手动展开，以及一次跳转何时过期。应用提供当前查询、页面和文章快照，WebView 负责读取已提交的布局并执行最后的滚动。[设计契约](../design/entries-directory-follow.md#共享-rust-的定位与重置) · [库入口](../../crates/rssr-presentation/src/directory/mod.rs) · [应用接入](../../crates/rssr-app/src/pages/entries_page/directory.rs)

目录定位同时核对全局下标和文章 ID。重置比较查询、页码、页大小、页范围、活动路径和目录结构的值。相同目录即使重新分配，或者文章的已读、收藏发生变化，也能保留手动展开。页面或查询发生实质切换时，控制器停用旧一轮输入。浏览器直接使用 Rust 规则生成的状态转换表，能在回执抵达前观察到用户已经去过第三页。[控制器](../../crates/rssr-presentation/src/directory/controller.rs) · [跳转有效期](../../crates/rssr-presentation/src/directory/navigation.rs) · [浏览器适配](../../crates/rssr-app/src/pages/entries_page/directory/adapter.js)

## 三项重点验收

| 场景 | 实际结果 |
| --- | --- |
| 长目录跨页定位 | macOS 和 Ubuntu 的正式 Web 都从 5,000 篇的库载入上限 2,000 篇，用 End、Enter 定位到第 40 页的 `entry-card-3006`。macOS 实际应用另用一个 2,000 篇、每页 8 篇的 SQLite 测试库，从第 1 页定位到第 250 页，可访问性树中出现目标文章“原生目录文章 1”。 |
| 手动展开 | 正式 Web 在时间和来源两种分组下，均通过收起、重开、标记已读及收藏的测试。展开状态、勾选和滚动位置符合现有契约。macOS 窗口另手动展开 2026-10-02，关闭再打开目录后，原分支仍展开，末篇仍可点击。 |
| 切到第三页再返回 | 延迟目录跳转回执，等第 2 页提交，再点到第 3 页并返回第 2 页。两个 Web 环境都会丢弃过期跳转。焦点停在原来的“上一页”按钮，释放回执后焦点变化 0 次、旧目标滚动 0 次，地址锚点、主列表和目录滚动位置均保持。 |

焦点回归通过实际的焦点元素身份、`focusin` 事件和旧目标的 `scrollIntoView` 调用计数判定。另在对照浏览器中故意把已取消的跳转改回等待，第三页返回用例立即报出旧目标 `entry-card-545` 被滚动一次。这项实验只在测试浏览器注入。浏览器测试使用本地正式服务器与隔离 SQLite 库。macOS 原生补验通过系统辅助功能操作本次构建的 Dioxus/WKWebView 窗口，核对进程只打开指定的测试文章库，并在验收后关闭该窗口。[跨页顺序](../../scripts/browser/rssr_directory_page_order_acceptance.cjs) · [回执与焦点](../../scripts/browser/rssr_directory_window_boundaries.cjs) · [展开与滚动](../../scripts/browser/directory_contract.mjs)

## 本地 CI 与界面对照

| 入口 | 结果 |
| --- | --- |
| `cargo run --locked -p rssr-presentation --example directory_navigation` | 输出 `Article 101 → 第 3 页`。在独立的 Cargo 工作区只声明 `rssr-presentation` 和文章类型所属的 `rssr-domain` 两个路径依赖，重新生成锁文件也得到相同结果。依赖树中没有 Dioxus、WebView、SQLite、Tokio 或 HTTP 客户端。[示例](../../crates/rssr-presentation/examples/directory_navigation.rs) |
| `cargo fmt --all --check`、workspace Clippy、`cargo test --workspace --locked` | 格式与 Clippy 通过，Rust 测试 1,379 项通过、6 项按标记忽略。新库 15 项单元测试、3 项公开接口回归全部通过。Ubuntu 逐一验证了 8 个 crate，CI 在新库的作业中实际运行示例。[公开接口回归](../../crates/rssr-presentation/tests/directory_navigation.rs) |
| 独立规则与 Wasm | 五组规则的无框架检查通过。历史盘点的 286 条路径仍与基线一致，补充规则在新位置通过 14 + 63 项。四种 Wasm 配置的 Clippy 通过，14 组真实浏览器契约共 116 项通过。 |
| 正式 Web | macOS、Ubuntu 各通过 10 组阅读工作区验收。两端默认主题各 412 项、紫晶主题各 197 项、主题矩阵和订阅冒烟各 3 项。服务器 `--suite acceptance --long` 全部 30 个场景、142 项断言通过。页面和两套服务器的构建标识均核对为 `git-dcabbd129d36`。 |
| Pages、Android 与工具 | Pages 的真实 RSS 快照和浏览器重载检查通过。Android arm64 应用及 CLI 编译、APK 构建和资源检查通过。打包与验收工具检查通过，macOS、Ubuntu 各通过 27 个发布工具验收用例。Windows 发布工具在本地完成 MSVC 目标的交叉 Clippy。 |

界面对照使用主线中已合并的产品提交 `259bbd53` 的正式 Web 产物。与 `fcbc09d1` 比较，产品源码完全相同。固定同一浏览器、资料库种子、语言和时区，在 1440 × 900 与 390 × 900 两种视口分别载入 800、2,000 篇文章，按时间和来源查看第 1、2 页。16 对 PNG 文件以及 16 对页面内容记录逐字节相同，覆盖可见文本、卡片顺序、目录锚点与辅助功能标签。控制台错误为 0。[构建标识、回归结果和逐组摘要](../testing/evidence/2026-12-05-shared-directory-navigation.json)

## 验证边界与后续

第三页迟到回执由两个正式 Web 环境注入。macOS 的原生窗口另行验证实际目录操作。Android 此轮覆盖构建和 APK，iOS、Android 触控、Windows 原生窗口及 Windows 发布工具的本机执行仍待对应宿主验收。清单下一阶段是列表到正文再返回的共享规则。[多端共享清单](../design/native-shared-logic-inventory.md#实施顺序和完成条件)
