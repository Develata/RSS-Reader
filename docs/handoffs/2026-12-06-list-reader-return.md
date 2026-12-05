# 文章目录合并与列表到正文的共享 Rust 规则

- **日期** 2026-12-06
- **分支** `codex/shared-list-reader-return`
- **基线** `2d5e27d4`，目录 PR #82 的主线合并提交
- **相关提交** `19895761` 先写契约，`d0540118` 为已验收的产品提交
- **状态** `validated`，本批交付在本地分支。无发布或标签。

## 目录批次复审与合并

复审核对了目录上下文重置、目标全局下标和文章 ID 的联校、手动展开的保留，以及跨页后迟到的定位回执。原候选的本地 CI 记录可追溯到产品提交 `dcabbd12`。本轮又运行了共享库测试、独立调用示例、11 项应用目录回归，正式 Web 重跑目录边界 11 项和页序 26 项，全部通过。第三页返回后的旧请求没有移动焦点或滚动旧目标。[目录交接](./2026-12-05-shared-directory-navigation.md)

PR 的头提交为 `039c93d6`。16 项远端检查成功，Pages 部署按 PR 条件跳过，随后合并到 `main`。合并提交的主线 CI、Pages 和 Docker 工作流也通过。[PR #82](https://github.com/Develata/RSS-Reader/pull/82) · [PR CI](https://github.com/Develata/RSS-Reader/actions/runs/47541491970) · [主线 CI](https://github.com/Develata/RSS-Reader/actions/runs/47542480020)

## 本批职责与影响

现有应用和单独的 Cargo 工程现在可以共用同一组列表和阅读位置规则。文章列表以现有 `EntriesWorkspaceState` 持有显示中的偏好。共享库借用这份偏好，负责查询范围、归档时钟的采样条件、来源草稿、筛选摘要、空结果提示和列表位置标识。清除操作同时给出标题搜索的新值和已有的字段补丁。[共享列表模块](../../crates/rssr-presentation/src/article_list/mod.rs) · [行为契约](../design/native-ui-preparation.md#列表到正文再返回)

分页和目录使用同一个下标到页码的计算。勾选按当前页的实际文章 ID 增删。查询代次决定能否接受返回页码，应用在当前查询成功给出文章后应用它。页面继续负责异步任务和命令投递。共享阅读位置控制器按访问、页码与锚点保存或恢复，宿主负责测量、输入、路由和最终的滚动与高亮。[页内勾选](../../crates/rssr-presentation/src/article_list/selection.rs) · [查询代次](../../crates/rssr-presentation/src/article_list/requests.rs) · [阅读位置](../../crates/rssr-presentation/src/reading_position.rs)

## 三项重点验收

| 场景 | 实际结果 |
| --- | --- |
| 筛选与清除 | 正式 Web 以 600 篇文章起步，仅选 Bravo 时显示 300 篇，清除后回到全部 600 篇和第 1 页。独立 Rust 调用验证同名来源按 URL 对应到正确 ID，已选来源全部消失时返回空范围。已读、收藏和来源清空后，归档与分组偏好继续生效。 |
| 翻页勾选 | 第 1 页勾选一篇时全选框显示混合态，翻到第 2 页后勾选数为零。指向同一页时保留勾选，同页更新只保留仍在本页的 ID。共享入口覆盖批量操作忙时的点击和已到末页的翻页请求。 |
| 正文返回 | 正式 Web 上，文章 225 返回第 2 页后被高亮。1440 像素宽时卡片顶部在离开和返回时均为 414.71875 像素，390 像素宽时均为 381.4375 像素。较短列表在页顶返回时维持滚动坐标零，已滚动的列表按文章锚点恢复。macOS 实际窗口用隔离 SQLite 库把 160 篇筛到 80 篇，切页后 16 篇均未选中。文章 103 返回第 2 页后的标题矩形与离开时完全相同，屏幕纵坐标为 585 点。再筛到空结果并清除，回到第 1 页，SQLite 中所选来源为空。 |

正式 Web 的桌面与窄屏各比较筛选、勾选、翻页、正文、返回和清除六个时点。两版都用相同的来源地址、资料库种子、时区和浏览器，各跑三轮。12 个时点的页面文字、文章顺序、勾选、位置标识及请求次数一致。每次往返读取一次正文、四次文章列表，写入两次浏览偏好。11 个时点的截图每次都逐字节相同。桌面返回后的右侧虚拟目录出现两种截图，两版均复现了相同的两种 PNG。活动行都是文章 230，两种画面中该行顶部相差半个像素。主列表卡片的返回位置一致。[浏览器回归](../../scripts/browser/rssr_entries_lifecycle_acceptance.cjs) · [截图摘要、坐标、请求与构建身份](../testing/evidence/2026-12-06-list-reader-return.json)

## 本地 CI

| 入口 | 已核对结果 |
| --- | --- |
| `cargo fmt --all --check`、workspace Clippy、`cargo test --workspace --locked` | 格式和 Clippy 通过，1,381 项测试通过，6 项按标记忽略。Ubuntu 分别检查了 8 个 crate。 |
| `cargo test --locked -p rssr-presentation`、独立 Cargo 调用 | 35 项库内测试、6 项公开接口测试通过。独立工作区重建锁文件，再次通过列表往返的 3 项测试，依赖树未引入 Dioxus、WebView、SQLite、Tokio 或 HTTP 客户端。[外部调用回归](../../crates/rssr-presentation/tests/list_reader_return.rs) |
| `scripts/check_rule_boundary.py entries entries_state feeds settings reader`、Wasm 浏览器契约 | 五组无框架规则测试通过。四种 Wasm 配置通过 Clippy，14 组真实浏览器契约共 116 项通过。 |
| 正式 Web 与服务器长验收 | macOS 和 Ubuntu 各跑完 10 组阅读工作区检查。每端默认主题 412 项、紫晶主题 197 项、主题矩阵与订阅冒烟各 3 项。服务器 `--suite acceptance --long` 覆盖 30 个场景、142 项断言。 |
| 部署与打包检查 | Pages 真实 RSS 快照及浏览器检查、Android arm64 应用与 CLI 编译、APK 打包和资源检查、Linux deb、工作流及发布工具检查通过。Windows 发布工具通过本地 MSVC 目标交叉 Clippy。 |

本地首次并行启动两组 Web 验收时占用了同一个测试端口，工作区套件在启动服务器时退出。对照脚本改用独占端口后，完整阅读工作区套件重跑通过。正式 Web 页面和服务器的构建标识均为 `git-d05401186cc8`。macOS 原生窗口用实际进程的可执行文件 SHA-256 和已打开的 SQLite 路径核对。[验证摘要](../testing/evidence/2026-12-06-list-reader-return.json)

## 验证边界与后续

本地覆盖 macOS 原生窗口、macOS 与 Ubuntu 上的正式 Web，以及 Android 构建。Windows 原生窗口、Windows 发布工具的本机执行、Android 真机手势和 iOS 宿主仍待对应平台验收。清单中的文章写入队列与阅读器正文、快捷键、下拉手势仍可按各自职责推进。[多端共享清单](../design/native-shared-logic-inventory.md#实施顺序和完成条件)
