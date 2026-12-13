# 共享逻辑第 5 项 · 阅读位置、快捷键与下拉刷新

- 日期：2026-12-14
- 作者 / Agent：Codex
- 分支：`codex/reading-input`
- 当前 HEAD（验收候选）：`9bb90c5915f13d1e58049ad29dec3a4540cef6a2`
- 相关 commit：`ba2d20ae` 文稿，`d94f5ca9` Web 回归，`9bb90c59` 共享规则与应用接入
- 相关 tag / release：无
- 状态：`validated`（本地范围）

## 工作摘要

从[第 4 项验收](./2026-12-13-reader-native-verification.md)的 `a560e3a163a372b68f3e0959436027708c6cba46` 新建分支，保留 `codex/reader-body-status`。第 5 项中，位置和阅读快捷键已有共享入口。本批把全局文章列表的下拉规则也交给共享 Rust，用独立调用、正式 Web 和隔离 macOS 实窗检查行为。见[结构化证据](../testing/evidence/2026-12-14-reading-input.json)。

## 影响范围

- [共享规则](../../crates/rssr-presentation/src/pull_refresh.rs)面向 Rust 调用者。应用继续由 [PullRefresh](../../crates/rssr-app/src/pages/entries_page/pull_refresh.rs) 接收文档事件，更新提示和请求手动刷新。订阅页和列表均通过 shell 读取刷新忙闲。
- [规则清单](../design/native-shared-logic-inventory.md)、[适配分工](../design/native-ui-preparation.md)、[前端约定](../design/frontend-command-reference.md) 和[正式 Web 回归](../../scripts/browser/rssr_small_viewport_assertions.mjs)同步。未改可见设计、交互文案、样式、JS 采样、后端、资料库、命令契约、依赖或工作流。

## 关键变更

- 每个列表实例持有独立 `Gesture`。每次采样先取走上次记录，只有有效起手和移动会留下跟踪状态。相邻触点决定嵌套区域能否消费移动，离起点的距离决定提示及释放。刷新中、失去触点或取消后，旧的松手事件无效。
- 去掉重复保存的距离。本机 arm64 上 `size_of::<Gesture>()` 从 40 降到 32 字节。接收采样只短暂借用刷新状态，读出布尔值后结束借用，避免复制完成态的消息和样式字符串。原入口仍在启动作业前同步去重。
- 用基线源码直接构造正无穷的释放纵坐标，旧判断返回 true。普通 JSON 无法表达该输入。新增的 Rust 调用入口对非有限坐标及溢出距离取消跟踪。没有据此推断 Android 正文轻点异常的原因。

## 验证与验收

### 基线和对照

1. 改文稿前运行 `cargo test --locked -p rssr-presentation -- reading_position reader::`，15 项单测及 1 项文档测试通过。`cargo test --locked -p rssr-app --bin rssr-app -- pull_refresh reading_position reader_shortcut characterization` 通过 15 项，含原 13 个手势用例以及时间戳归一化、命令轨迹各 1 项。对照源码、入口脚本与构建散列后使用第 4 项产品 `78ad027e45986ab9cf4e2f55e3be9c7f31cfec87`，该提交到 `a560e3a1` 没有产品代码差异。原脚本在旧构建新跑 412 项。
2. `cargo test --locked -p rssr-presentation` 默认特性通过 77 项，包含迁移的全部用例、非有限坐标和直接调用示例。应用刷新与命令轨迹再跑 6 项通过。独立 Cargo 根目录只直接依赖 `rssr-presentation`，`cargo run --offline --locked` 与 `cargo clippy --offline --locked --all-targets -- -D warnings` 通过。验证 J 与 M 的导航差异、组合与修饰键跳过解码、旧访问、坐标限幅、锚点、主动输入、到期、嵌套回拉、忙时松手与单次触发。普通依赖树无 Dioxus、infra 或 SQLite。
3. 单独编译旧模块，与公开入口逐事件对照 38,880 条四事件轨迹。枚举 12 个移动纵坐标、9 个终点纵坐标、6 个横坐标、10 种输入条件、3 个条件施加位置和释放或取消，最后补一次松手。155,520 次阶段与刷新判断差异为零。网格包含缺坐标、多指、选区、嵌套余量和刷新中，非有限值另测。

### 页面与原生

- 正式 Web 用 `dx bundle --platform web --package rssr-app --release --locked`、同源 release 服务器和隔离夹具，运行 `bash scripts/run_server_web_regression.sh --release`。新脚本在旧产品和候选各通过相同 419 项。首次补测时刷新反馈盖住标题，改用同一可触达的文章元数据区域做两次 130 px 下拉。之后一次在图片查看器阶段等待 CDP 触摸响应超时，保留原记录，完整重跑通过。
- 两个版本在 360 和 1280 宽度都验证了 2,000 段长文。关闭浏览器自带滚动锚定，首段增高 120 px 后视口由 2800 校正到 2920。让原锚点失效后回到 2800 附近（误差小于 4 px），滚轮接管至 2960 后，恢复锚点并再次增高仍停在 2960。全过程在两秒校正窗口内。挂起两路订阅请求时再次下拉保持 idle，随后点 Home 仍只请求这两路。
- `node scripts/browser/rssr_reader_host_acceptance.cjs` 通过 8 组，1280 和 390 两档均覆盖六种正文、四种消息和同文重开。与第 4 项留存的正文、消息、重开、文章信息和导航结果逐项相同。这里检查了播报区域，实际听感未验。
- macOS 27.2.1 arm64 实际运行两个 debug 原生应用，各用独立 HOME 和同一夹具。校验 PID、可执行文件和打开的唯一 `library.sqlite3`。首次用滚动区未获确认位移，未计通过。改用带链接的第 48 段作为滚动目标，只执行滚到可见。两个版本均从第 72 篇切到第 71 篇再返回，目标段相对窗口纵坐标依次为 2969、469、另一篇的 2969、返回的 469 点。超过校正期限后复测偏差 0 点。原始截图和窗口数据在 `{baseline,candidate}/link-v1/window/`。

### 本地 CI

| 检查 | 实际结果 |
| --- | --- |
| `cargo fmt --all --check`、`cargo clippy --workspace --all-targets --locked -- -D warnings`、`cargo test --workspace --locked --no-fail-fast` | 通过，macOS 工作区通过 1,410 项，按原设置忽略 6 项。沿用上批的独立临时 APFS 卷承载测试 TMPDIR，已卸载并移除该次临时镜像。未重测默认临时目录中的备份夹具超时 |
| `python3 scripts/check_rule_boundary.py entries entries_state feeds settings reader --target-dir target`、`bash scripts/run_ci_local_container.sh --no-host-network --cmd …` | macOS 边界通过 182 项、忽略 1 项。Linux 容器中八个包的 Clippy、测试、规则、目录示例、CLI 和 deb 检查通过 |
| Wasm Clippy 和依赖树、`bash scripts/run_wasm_contract_harness.sh`、`bash scripts/test_pages.sh` | 四组 Clippy 通过，正式前端无 SQLite。14 组契约 116 项通过。Pages 首次 Chrome 在 Runtime.enable 断开。单独重建，复用同一快照，经指向应用实际路径的启动脚本通过 2 个来源、6 篇文章、深链接和重载重置 |
| 阅读工作区、`bash scripts/run_server_web_regression.sh --release` 及 `--suite acceptance --long` | 工作区 10 组通过。默认 419、紫晶 198、主题矩阵 3、订阅 3。服务器长验收 30 场景、142 项通过 |
| Node 24、actionlint 1.7.12、打包和 release-ui 工具 | Node 的 17 项测试及工具检查通过。首次 27 项中 2 项被旧构建 Chrome 的调试端口 18092 占用挡住。端口释放后单独重跑 `python3 -X utf8 scripts/release-ui/tests/acceptance.py --bash "$BASH"`，27 项通过 |
| Android API 34，NDK 27.3.13750724，JDK 21，dx 0.7.9 | App 与 CLI 的 arm64 检查、`dx bundle --platform android`、`assembleDebug`、APK 内容及元数据通过。9.87.65 是测试版本。未安装到设备 |

### 与草稿 #85 的关系

远端 main 仍为 `9cb28cc3e192769e950a8b9516ff87fe902bd7ec`。[#85](https://github.com/Develata/RSS-Reader/pull/85) 开放、Draft、未合并，远端 HEAD `e605263ef1a8f17f1ee10b7fb02551263d3d4cc7`。其本机检出 `f346f4f8` 落后远端 5 次提交。原主工作区在途文档和 `.codegraph/` 保留，两处检出均未切换或修改。

本批与草稿同改 shell、订阅会话、两份设计文稿和小视口脚本，累计分支与草稿重叠 10 个文件。`git merge-tree --write-tree 9bb90c59 e605263e` 得到无文本冲突的树 `3df3bdd5007856f896d8febc08ab9a25f47959c3`。在临时导出树按该树标识重建服务器和 Web，阅读宿主 16 组通过，正文、消息、访问、信息和导航结果与候选相同。组合树的默认主题也通过 419 项。与本地候选相比有 4 个不同的断言名称，涉及工具栏和目录。本批 7 项新增检查在旧版、本地候选与组合树上结果一致。

### 实机签收速查

下表单列 #85，固定远端合并候选 `7c2dc3498ca41c8043ca9bcf7e69b0529253cd9d`。已校验 [CI 48980543156](https://github.com/Develata/RSS-Reader/actions/runs/48980543156) 的 19 个作业和历史矩阵，59 项自动化加[同候选 Pages](https://github.com/Develata/RSS-Reader/actions/runs/48980543158) 的 P01 为 60/60。人工本轮 0/6。未把这组远端成绩计到本地分支。

按[固定矩阵](https://github.com/Develata/RSS-Reader/blob/e605263ef1a8f17f1ee10b7fb02551263d3d4cc7/docs/testing/release-ui-coverage-matrix.md#L182-L200)准备隔离库，两个来源、至少三篇未读，取带插图与文末链接的中间长文。每项记录候选完整 SHA、安装包散列、设备、系统、相关软件版本、字号与主题、实际操作和反馈、录音或录像时间点、终态和首处差异。以下操作是待测步骤，六项均无本轮人工回执。

| 顺序 | 状态和阻塞 | 最短路径 |
| --- | --- | --- |
| H03 TalkBack | 未执行，无连接的 Android 真机 | 单指滑动、双击进目录、系统返回听回焦。双击选来源听摘要，核对触摸焦点。清空刷新间隔听错误，修正听新值。做共用阅读和首页返回 |
| H05 物理边缘 | 未执行，无同一台真机 | 关读屏，开手势和最大字号。竖横屏各滑至两端，聚焦文末链接，单手点上一未读、已读、收藏、下一未读。核对光线、落点、焦点与安全区。大图边缘返回一次只关图且留原段，再做首页边缘返回 |
| H01 VoiceOver | 未执行，无实听与录音 | 仅用 VO 键选两来源听名称、状态和数量。目录首尾导航、Esc 听回焦。清空刷新间隔听字段错误，修正听旧错误消失 |
| H06 实体键盘和中文输入法 | 未执行，无实体输入记录 | 搜索和订阅编辑各输入拼音，候选内左右键及 Esc 取消，不切篇或提前提交。重输选词，核对汉字与结果。退出编辑后按 J 仅切一次 |
| H02 NVDA | 未执行，无 Windows 会话 | Tab、Shift+Tab、空格选一行听半选。浏览与焦点模式走来源、窄屏目录首尾，听弹层边界和 Esc 回焦。清空和修正刷新间隔听错误变化 |
| H04 Orca | 未执行，无 Linux 桌面会话 | Tab 进来源，切换阅读和焦点模式听选中态。设置无效值再修正，目录 Esc 回焦。取消主题文件选择听反馈并确认草稿保留 |

H01–H04 均补共用阅读。轻点隐藏两栏，顺序听到已读和收藏的名称与按下态，各激活一次只切换一次，返回原段续读。H03 和 H05 在干净首页首次返回听到或看到“再按一次返回键退出”，5 秒内再次返回，最近任务无卡片，从启动器重开无旧提示且收藏保留。结束后恢复系统设置。

## 结果、风险与后续事项

- 本地第 5 项验证完成。没有推送、实际合并、转 Ready、发布或修改仓库设置。未验 Windows、Linux 桌面、iOS、Android 实际交互及 Swift 或 Kotlin 调用。
- Android 关闭搜索后轻点正文偶发未收栏，真机本轮尝试 **0 次**，无法判断复现与否。历史证据只有一条此候选的成功轨迹。已核对 `ci-native-android` 压缩包、矩阵、阅读回执与 APK 摘要。模拟器 WebView 124.0.6367.219，宽 393，`reader:100`，Esc 后焦点回搜索按钮，指针 6 在段落约 (196.5, 377.2) 按下、抬起，随后一次可信 click，工具栏从 visible 变 hidden 一次。按下至点击位置保持 1304。未确认当时系统输入法窗口和遮挡层状态。
- 下次按 B08 固定安装包、文章与坐标，只点一次。从 Esc 前记录搜索、IME 窗口与视口、焦点和可见焦点、选区、覆盖层及命中元素，再对齐触点 ID、事件与回调时刻、取消、click、工具栏变化和滚动。保存首次异常原始文件与同输入的成功记录，定位最早差异，建立失败用例后再决定是否调整交互。

## 给下一位 Agent 的备注

当前工作树的原始材料位于 `target/reading-input-20261214/`。基线在 `baseline/{default,extended,web-v2,web-v3}`，独立程序和对照在 `client/`、`compare/`，CI 记录与脚本在 `ci/`，组合版在 `preview/target/`，历史回执在 `remote85/`。在本批产品和测试文件未改变的工作树根目录运行下列命令可核对摘要，已有文件留存时无需重新构建。

```sh
ROOT="$PWD" RUN="$PWD/target/reading-input-20261214" \
META="$PWD/target/reader-metadata" PRIOR="$PWD/target/reader-native-78ad" \
python3 target/reading-input-20261214/collect.py
```
