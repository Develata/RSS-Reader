# 第 4 项本地验收 · macOS 实窗与正式 Web 双视口

- 日期　2026-12-13（新加坡）
- 作者　Codex
- 分支　`codex/reader-body-status`
- 产品候选　`78ad027e45986ab9cf4e2f55e3be9c7f31cfec87`
- 相关提交　`3702809b` 先更新验收文稿，`baba899d14dd43e2984461ca1d98b49c107dde46` 更新回归脚本。后续文档提交仅补交接、索引与[结构化证据](../testing/evidence/2026-12-13-reader-native-verification.json)。
- tag / release　无
- 状态　`validated`，限下列脚本与本地宿主范围

## 工作摘要

补齐[阅读动作](./2026-12-13-reader-actions.md)和[文章信息](./2026-12-13-reader-metadata.md)两批锁屏期间无法执行的 macOS 实窗验收。直接比较主线、上批和本批，重验[正文与消息](./2026-12-13-reader-body-status.md)的场景。第 4 项已在现有应用和独立 Rust 程序接入，正式 Web 和 macOS 实窗分别对照主线，已测范围内未发现行为回归。真实读屏听感和其他原生平台仍需分开签收。

## 影响范围与关键变更

本轮修改[验收约定](../testing/native-control-acceptance.md)和[阅读器回归](../../scripts/browser/reader_presentation_scenarios.cjs)。原先正文和状态专项只固定在 1280 宽，390 宽另用临时副本补跑。现在同一入口在两种宽度逐一打开文章，每种正文只建库一次。各自核对收藏初值、写入读回和三次访问的身份，再比较两边的结果。原有报告字段保留，`presentation.viewports` 记录实际测试的宽高和各自的访问标识。

产品、UI、Penpot、数据格式、公开命令和工作流均无变更。复用先前已固定的构建，按 SHA-256 核对原生程序以及 Web 的 JS、Wasm、服务端和夹具。独立 Rust 默认及 `reader-html` 的通过记录和全量本地 CI 见[产品候选交接](./2026-12-13-reader-metadata.md)，本轮重跑受影响的验收。

## 验证与验收

### 固定构建

| 代称 | Git SHA | 本轮运行 |
| --- | --- | --- |
| main | `9cb28cc3e192769e950a8b9516ff87fe902bd7ec` | macOS 全组，正式 Web 配同版本 debug 服务端 |
| initial | `bc4f9e305ff5abe6a7561ccaaf0e7e5e261992c7` | 动作提取前的 macOS 导航与标记 |
| baseline | `d488d725ca368bd7be4bb71202214c5be6fd7c56` | macOS 全组，正式 Web 配同版本 release 服务端 |
| candidate | `78ad027e45986ab9cf4e2f55e3be9c7f31cfec87` | macOS 全组，正式 Web 配同版本 release 服务端 |

### macOS 27.2.1 arm64

使用 Dioxus 原生 debug 程序、独立 HOME、同一个 `browser_fixture_library` 和按场景新建的 SQLite 库。按 PID、窗口 ID 和 `lsof` 核对目标及唯一打开的资料库。通过 `agent-desktop` 语义操作实际窗口，复核截图、系统通知、回环请求和独立 SQLite 读回。三版各 12 个进程，另有 initial 的 1 个导航进程。共 37 个通过的隔离进程，探路失败另计。

| 操作 | 实测结果 |
| --- | --- |
| 从 64 号分别前后切换，每次返回 | 四版均到达同订阅 70、58 和未读 65、63。7 号的下一未读禁用，标记读回 0 → 1 → 0，同订阅仍可到 1 号 |
| 72 号六种输入 | HTML 显示“正文 甲”。纯文本保留字面标签和换行。两种摘要分别显示“摘要回退”和“摘要 乙”。显式空字符串保持空白，缺失显示“暂无正文” |
| 收藏、返回重开、制造写入失败 | 普通成功无可见横幅，重开保留收藏，旧提示消失。隔离库触发器分别拒绝收藏和取消收藏，两次均保留正文与原标记，并显示失败提示 |
| 监听成功后取消失败的进程 | 每版收到两次 `AXAnnouncementRequested`，来源为 `AXApplicationStatus`，`polite`、原子播报、优先级 10。逐条核对源节点文案。未开启 VoiceOver，未采集读屏音频 |
| 暂扣旧图并用写锁延迟收藏，72 → 71 → 72 | 放行前已显示新正文和未收藏。WebKit 和原生请求的两份旧图响应发出后未弹图。旧收藏通知归全局。当前访问经重读与库中已收藏一致，正文指纹仍为 `fixture-new` |
| 72 号打开和关闭图片 | 字面标签保留。标题与作者的排版空白在窗口中折叠，库中原值保留。查看器使用回环图片地址，替代文字为“示意图 & 说明”。焦点先到“关闭图片”，关闭后回到正文图片 |
| 71、70 号来源回退 | 空白订阅标题显示订阅 URL，缺少来源显示“未知来源”。空白或缺失作者隐藏，缺少时间显示“未知发布时间”，`mailto` 与无 URL 均无原文入口 |
| 打开原文 | 72 号核对 HTTPS 链接中的查询和片段，未访问外站。69 号点击 HTTP 原文，系统默认 Chrome 打开本机测试页，查询和片段正确，`opener` 为空、无来源信息。阅读器仍停在 69 号 |

初探时预先删除订阅，原生列表无法找到 70 号，等待超时。正式对照只在隔离库内先让列表列出该条目，随后将来源标为已删除，再点击已有列表项。该场景验证来源缺失时的读取。它不覆盖正常删除订阅的用户操作。

三版各 21 张 2560 × 1864 窗口截图。每张从 (12, 72) 起比较 2536 × 1780 像素，RGB 全部相同。候选与上批 21 张完整 PNG 逐字节相同，与主线 19 张相同。另两张导航截图仅在系统标题栏 x=170–323、y=22–42 范围内各有 762 个像素不同，最大通道差 2/255。

### 正式 Web 与本地 CI

- `node --check scripts/browser/reader_presentation_scenarios.cjs` 通过。Node 24.24.0 和 22.24.0 分别执行 `node --test scripts/browser/api_traffic.test.mjs scripts/browser/server_acceptance.test.mjs scripts/browser/workspace_response_probe.test.cjs`，各 17 项通过。
- Node 22.24.0、Playwright 1.64.1、Chrome 158.0.8127.109 运行 `node scripts/browser/rssr_reader_host_acceptance.cjs`。main、baseline 和 candidate 各 8 组宿主检查通过且相同。两种宽度下六种正文、四种状态、重开、文章信息与导航均通过。未知结果来自已写入后交付不可读的响应，提示可见、正文保留、写入一次，读回为未收藏。
- 在独立测试页临时加样式，仅在宽度不超过 400 像素时隐藏纯文本。原单宽度专项仍通过，更新后在 `text at 390` 报告预期可见、实际隐藏。故障样式未加入仓库。
- [#85](https://github.com/Develata/RSS-Reader/pull/85) 仍为开放草稿，HEAD `e605263ef1a8f17f1ee10b7fb02551263d3d4cc7`，远端合并候选 `7c2dc3498ca41c8043ca9bcf7e69b0529253cd9d`。本地与草稿重叠 7 个文件。`git merge-tree --write-tree baba899d e605263e` 得到 `82b15c9edcaeabf129bd4231ac10f554e960b3b2`，无文本冲突。相对上批组合树 `93d148a41f15e510b60bb3a7b18325e3f34c414a` 只改文档和上述测试脚本，复用原组合构建。首次输出目录被隔离检查拒绝，改用导出树内的 `target` 后 16 组通过。汇总命令仍指向旧目录，已直接核对实际 JSON 和运行日志，两者一致。正文、状态、重开、文章信息及导航与候选一致。

## 结果、风险与后续事项

第 4 项本地验证达到本批交付范围。没有推送、合并、发布或更改 PR。原工作树已有修改和 `.codegraph/` 均保留。上批默认临时目录的备份夹具超时仍需独立排查。

结果未知的可见行为由正式 Web 验证，未在原生本地库制造同类结果。未实听 VoiceOver，未执行物理键盘、中文输入法、Windows 或 Linux 原生窗口、移动端交互及 Swift 或 Kotlin 宿主验收。未更新 #85 人工矩阵或 Android 触摸结论。

## 给下一位 Agent 的备注

原始材料在本工作树 `target/reader-native-78ad/`。各版本的 `nav`、`window`、`announce`、`failure`、`race`、`metadata`、`external` 下有 `results.json`、截图或事件记录。复用本地脚本时，以当前工作树为 `ROOT`，将 `RUN`、`PREV`、`META`、`ACTIONS` 分别指向 `target/` 下的 `reader-native-78ad`、`reader-baseline`、`reader-metadata`、`reader-actions` 绝对路径。用 `python3 "$RUN/collect.py"` 重核本次记录。复跑单项可用 `python3 "$RUN/metadata.py" candidate 新目录名`。使用新输出目录，保留现有资料库和证据。Web 实测在 `web/{main,baseline,final}/` 和 `preview/target/preview2/`。
