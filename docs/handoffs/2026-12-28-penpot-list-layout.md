# 文章列表和手机工具栏对齐 Penpot

- 日期：2026-12-28
- 作者 / Agent：Codex
- 分支：`codex/penpot-filter-alignment`
- 当前 HEAD：`68b0e9e68e829f06e06f428dfc9f2b34f8ba2838`（交接提交前）
- 相关 commit：在 `a22289c0` 和筛选修复 `cbd2ddd6` 基础上继续
- 相关 tag / release：无新增
- 状态：`validated`（本地正式 Web）

## 工作摘要

承接[上一轮逐页对照](./2026-12-28-penpot-filters.md)。用户要求先按 Penpot 对齐实际界面。只读回查现行画板，按 03/01、03/03、03/05 恢复列表和手机操作布局，按 05 的目录浮层调整边距。未改设计文件。

## 影响范围

- 产品只改共用的 [reading-workspace.css](../../assets/styles/reading-workspace.css)，保留现有 HTML、事件、数据结构和持久化行为。
- [文章目录](../design/entries-directory-follow.md)、[主题选择器](../design/theme-author-selector-reference.md) 与正式 Web 浏览器测试同步调整。未改工作流、Rust 或版本号。

## 关键变更

- 实际画板中，日期组最后一篇也有底线。撤销每个来源子列表最后一篇的去线规则。此前交错来源导致时间分组首屏 50 篇全部失去分隔线。未读标题字重由 550 调至 500，已读仍为 400。
- 390 × 844 的标题和四项批量／列表操作在首行，来源与筛选在第二行，分组在第三行右侧。每个分组按钮为 54 × 44。手机标题和元信息居中列，已读及收藏在右侧纵排，点击区均为 44 × 44。用内容和内边距形成短行高度，长文可继续增高。
- 手机面板可用宽度小于 21rem 时优先留出标题和计数空间，四项操作同排移至第三行。默认导航、无安全区时目录浮层宽 220、顶部 72、右距 16 CSS px。
- 新增 [listLayout](../../scripts/browser/css_shell/list_layout.cjs)，两种分组都遍历所有文章，验证组尾底线、字重、操作排列、行高、工具栏和目录几何。切换来源分组需收到成功回执。原工作区及 UI 反馈断言改为检验新布局，保留长计数、点击区和不重叠检查。

## 验证与验收

### 自动化验证

- 修改前在本地旧构建实测时间分组底线 0/50，新增测试按预期失败。修改后两种分组均为 50/50。桌面短行高 72、工具栏高 44。手机短行高 109、工具栏高 148，筛选和分组相对栏顶分别为 52 和 104。
- macOS，Chrome 159.0.8154.113，Node 22.24.0，Playwright 1.64.1。提交前以 `RSSR_BUILD_ID=dev-a22289c0-layout` 统一构建，产品内容对应 `68b0e9e6`。执行 `dx bundle --platform web --package rssr-app --release --locked --debug-symbols false --out-dir target/web-dist`、`cargo build --release --locked -p rssr-web` 与 `cargo build --release --locked -p rssr-infra --example browser_fixture_library`。
- `bash scripts/run_ui_workflows.sh workspace target/penpot-check` 13 组退出成功，含 CSS 外壳 19 项、筛选几何 48 个样本、工作区 29 项、UI 反馈 70 项、目录跨页 26 项。每组用隔离资料库。
- `cargo test --release --locked -p rssr-app --test test_default_style_token_contract --test test_builtin_theme_contracts` 12 项通过。四个变更脚本的 `node --check` 与 `git diff --check` 通过。
- 另用长中英文标题和长来源做压力检查。实际勾选 3 个来源并确认列表有 36 篇。默认明暗两种主题、16 档宽度（320–1320）与 100%、125%、150%、200% 根字号，128 组均未检出工具栏重叠、文字横向溢出或来源计数挤压箭头。
- 排除过期材料。首次新页面连接旧服务端时出现构建不匹配，已重建同标识服务端并重跑。首次缩放采样抢在目录切换前，测试现等待实际布局属性。压力检查最初直接写入的来源地址被夹具重写后失效，随后改为操作选择框、核对数量及文章 ID，排除空列表和依赖首行排序的尝试。

### 手工验收

- 复核 Penpot 图层与正式 Web 桌面、手机尺寸截图。未做逐像素等价声明。未执行原生端、实体设备、人工读屏或远端 CI。

## 结果

指定列表视觉调整已在隔离分支完成。原工作树保留。无推送、合并、打标签或发布操作。

## 风险与后续事项

- 采用 07/08–12 新版阅读稿，桌面正文宽约 744px，现有 Web 实测约 746.5px，未套用旧阅读器栏位。保留主题渐变、清晰错误提示及目录长标题自然折行。系统字体、滚动条和内容长度仍会影响换行。
- 极窄屏和放大字体按可用空间重新排布。补丁发版前仍需固定最终候选并完成平台验收。

## 给下一位 Agent 的备注

正式证据见隔离工作树 `target/penpot-check/`。本机 `~/.codex/archives/rssr-penpot-filters/layout2/` 下，`compare.html` 为已验证的离线前后对照页，`before/`、`after/` 为列表截图，`selected2/geometry.json` 为有效压力样本。前述未通过的临时尝试不纳入最终证据。
