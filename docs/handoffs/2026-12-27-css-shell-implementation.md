# 阅读输入、页面语义和按需目录的六端验收

- 日期　2026-12-27
- 作者 / Agent　Codex
- 分支　`codex/css-complete-shell`
- 当前 HEAD　交接前固定的验收提交 `f261ebf03bcd1b0ca9d6722291d9fe481f31978c`，tree `269c326622da797bebb9bb5c0494c3624c165193`
- 相关 commit　基线 `origin/main@e35ff32c953e11bbbbb95047bb2255306e14a5a1`，经确认的设计 `571894ea`。交接提交只补文档和实测数据，产品与验收脚本的 SHA 单独固定
- 相关 tag / release　v0.4.0 之后的本地分支，无新发布
- 状态　`validated`，六端自动化 **60/60**，人工 **0/6**

## 工作摘要

[四项决策](../design/css-complete-shell.md)已落实。搜索关闭后，空闲搜索容器不再挡住正文点按。主题可重排现有页面、显式进入选择模式、按需打开只读阅读目录。默认勾选、工具栏、列表目录定位与阅读切篇规则保留。「一条轴线」仅作测试，未新增主题预设。交付停在本地审阅。

[基线与早期反例](2026-12-27-css-complete-shell.md) · [候选实测与构建摘要](../testing/evidence/2026-12-27-css-shell/implementation.json) · [逐状态差异表](../testing/evidence/2026-12-27-css-shell/default-differences.tsv) · [验收矩阵](../testing/release-ui-coverage-matrix.md)

## 影响范围

- `rssr-app` 的导航、列表、阅读、订阅、设置、弹窗和图片查看器，`rssr-presentation` 的既有规则入口，`assets/styles`、验收脚本及契约文档。未改 API、配置包、迁移、工作区成员或依赖。正式 Web、Pages、macOS、Linux、Windows、Android 均使用页面改动。
- [主题作者参考](../design/theme-author-selector-reference.md)列出现行标记、布局取值与 CSS 范围。[原生准备](../design/native-ui-preparation.md)逐项说明 18 个文件中的规则归属。沿用[共享入口 1–13](../design/native-shared-logic-inventory.md)。颜色、密度、预设与设计稿保持原状。

## 关键变更

| 职责 | 提交与入口 | 行为 |
| --- | --- | --- |
| 输入与阅读位置 | `ea68f6e4`、`ec2016b3`、`0320b743`、`65583441`、`3ca7513d`，`reading_controls.js`、`ui/readable_viewport.js`、`ui/page_layout.js` | 区分活动搜索、实际编辑焦点、原生模态与保留节点。切布局等待组词完成，保留选区。按阅读列测量遮挡，保留月界、用户滚动和沉浸栏规则 |
| 页面语义 | `9301db99` 至 `080ef502`、`a9513c77`，`components` 与 `pages` | 导航、阅读元信息、标题链接、来源、日期、计数、字段帮助、反馈和操作可分别排版。每个对象在每个操作位置只有一个真实控件。显式选择与已选集合分离，退出清空，提交中保护。即时状态筛选和来源草稿各自生效 |
| 布局与目录 | `662fcab4`、`3b866565`、`c6b5e26f`、`9dbc5a97` 至 `c70bcf98`，`navigation/panels.rs`、[目录规则](../../crates/rssr-presentation/src/article_list/reader_directory.rs)、[阅读适配](../../crates/rssr-app/src/pages/reader_page/directory.rs) | 默认不挂载。主题开启后，列表目录仍定位，阅读目录在原范围直接打开文章。`Arc<EntryQuery>` 低成本传递已接受查询，不携带列表或选择。交接只消费一次，按查询、库版本、相关标记变化和请求身份接收回执。直达明确显示按路由和默认筛选重建，空来源保持空 |
| 外壳精简 | `caa13120` 后分职责提交至 `08e582a4` | 列表失效、订阅确认、阅读访问及手势策略、设置草稿、传输、启动和刷新结果取舍回到各自的 Rust 模块。焦点、测量、即时事件拦截、异步任务、通知与清理留宿主。阅读正文和高频事件不做跨层镜像 |
| CSS 和回归 | `94e8c5a9`、`bca12582`、`d766c3ed`、`fbbfea7a`、`5e6b0f58`、`968b9c5f` | 17 个尺寸值集中到 `tokens.css`。[一条轴线](../../tests/fixtures/themes/one-axis.css)仅为夹具。[16 个实页场景](../../scripts/browser/rssr_css_shell_acceptance.cjs)接入已有矩阵流程，缺少测量或启用默认阅读目录均不能通过 |

## 验证与验收

### 固定构建与可复验入口

本机为 macOS 27.3 arm64。Rust 1.101.0、dx 0.7.9、wasm-bindgen 0.2.128、Playwright 1.64.1、Chrome 159.0.8154.113。CI 浏览器命令使用 Node 22.24.0，独立采样和性能对照使用 Node 24.24.0。全程隔离资料库、进程和浏览器数据目录。下述命令在同一候选依职责分批执行。部分集合有交集。

```sh
cargo fmt --all --check
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo test --workspace --locked
cargo clippy --locked -p rssr-presentation --features commands --all-targets -- -D warnings
cargo test --locked -p rssr-presentation --features commands --lib --test commands
python3 scripts/check_rule_boundary.py entries entries_state feeds settings reader --target-dir target
cargo check --locked -p rssr-app -p rssr-cli --target aarch64-linux-android
cargo clippy --locked -p rssr-app --target aarch64-linux-android --no-deps -- -D warnings
```

- workspace 1,483 通过、7 忽略、304 过滤。commands 148 通过、1 忽略。五组规则边界 154 通过、1 忽略。八包逐项 Clippy 与测试、CLI 帮助和示例共 18 条通过。另用独立 Cargo 工作区运行 Rust 调用者，覆盖手势、面板、一次性交接、A→B→A、修订、空来源与路由，依赖树无 Dioxus、WebView 或 web-sys。离线包的 `external/` 含源码及独立锁文件，按说明替换本地路径后 `cargo run --offline --locked` 再验通过，锁文件逐字节一致。
- 正式 Web、Pages、infra 及内存仓储四组 wasm Clippy 通过。`bash scripts/run_wasm_contract_harness.sh` 的 14 组浏览器用例 118 通过。工具组 20 条通过，包括矩阵判分 54、矩阵汇总 7、点按与监听器 44、Android 宿主 14 和 Node 35、发布工具验收 27、Linux deb、actionlint。这四组本地 CI 的命令与退出记录在证据包 `automation/`。
- `dx bundle --platform web --package rssr-app --release --locked --debug-symbols false` 和 release 版 `rssr-web`、`browser_fixture_library` 构建通过。`RSSR_BUILD_ID=dev-f261ebf03bcd`。将 `RSSR_WEB_BIN`、`RSSR_FIXTURE_BIN`、`PUBLIC_DIR` 指向本次产物，运行 `bash scripts/run_ui_workflows.sh web "$out"`。`--skip-build` 下摘要沿用脚本默认的 debug 字样，实际使用构建摘要固定的 release 产物。

### 六端自动化

| 平台及实测入口 | 流程 | 核对结果 |
| --- | ---: | --- |
| 正式 Web，`run_ui_workflows.sh web` | 40/40 | 225 个映射检查，13 组工作区。默认主题 420、Amethyst Glass 199、主题矩阵 3、订阅冒烟 6、`--suite acceptance --long` 30 个场景均通过 |
| Pages，`pages_snapshot`、`dx build … --features pages-demo`、`prepare_pages.py`、`bash scripts/test_pages.sh` | 1/1 | 本地静态构建，4 个映射检查 |
| macOS，`python3 scripts/test_macos_ui_workflows.py --output "$out/macos"` | 2/2 | WKWebView、agent-desktop 1.4.1、隔离库，实测面板、操作和持久化 |
| Linux，`xvfb-run -a dbus-run-session -- bash scripts/native_ui/run_linux.sh "$out"` | 2/2 | Debian 容器 aarch64，真实 WebKitGTK 2.50.6 宿主和文件面板 |
| Windows，`python scripts/native_ui/host.py windows --binary "$exe" --fixture-bin "$fixture" --output "$out"` | 4/4 | Windows 11 26H2 x64、WebView2 159.0.4402.78，单次完整运行 `full-02`。W01–W04 分别 4、6、3、8，共 21 个检查。1280、390 两档切篇返回偏差为 0 px，PageUp、PageDown 均滚动 605 px |
| Android，`python3 scripts/native_ui/host.py android --serial emulator-5592 --binary "$inputs" --fixture-bin "$fixture" --output "$out"` | 11/11 | 全新隔离 API 35 default arm64-v8a 模拟器，WebView 124.0.6367.219。35 个映射检查。首次返回前 OCR 识别单个标题和空库提示。两种退出路径本轮未观察到崩溃 |

Windows 从已确认的公共祖先 `89d43a1e` 在独立检出中应用私有增量包，核对候选和 tree。回传 ZIP 摘要 `6f1c9159e4daa3ae72f8bd849e2df72cd55fecd1e8dda36dae80aef6317d6d59`，83 个文件的原始摘要均一致。在 Mac 逐轮重跑 `scripts/check_ui_feedback_matrix.py --profile windows --commit "$PIN"`，六轮结果仅 CRLF 与 LF 不同。实际文件名框中，中文 `0804` 和英文 `0809` 均有成功轮，含中文、空格、加号和括号的完整反斜杠路径逐字一致。Windows 驱动另读 SQLite 断言只改变 `custom_css`。正反斜杠替换为顿号的反例由受控测试验证。

Android 使用 JDK 21、NDK 27.3.13750724、API 34 链接器。`dx bundle --platform android … --release`、`prepare_android_bundle.py` 与 `native_ui/android_package.py` 生成隔离 QA 包和不可调试的 R8 对照包。`v9.87.65` 仅为本地打包测试参数。两者的 `libmain` 一致，包摘要分列。未运行远端 x86_64 Google APIs 镜像。

### 输入、范围和页面结构

- 在正式 Web 的 390px 视口关闭非空搜索后，确认按钮已回焦、活动层已移除。同一触点 `(195, 299)` 准确命中正文。未注入节点、注入带搜索标记的隐藏表单、注入无标记的隐藏表单各 3 次。基线 6/9，候选 **9/9**。三次失败都发生在基线注入带搜索标记的隐藏表单后。另测真实选区、快捷键、图片、滚动、模态、焦点回归和模拟组词。切换布局后反向选区仍为 `[1, 4, backward]`，组词 `zhong` 后保留 `Directory 中/rss`。
- 184px 固定栏挡住原列表目标 72/72、正文目标 32/32 个采样点，现分别改选 68 和下一段。侧栏保留列表项 69 和原段落，隐藏沉浸栏后正文也保留原段落。另验两个月份空隙和默认定位线。
- 16/16 个 CSS 场景通过。条件状态合计观察到 267 个不同标记。在渲染结果的副本上，只删第 72 篇的标题 `data-slot` 就报 0 个匹配，只重复该篇收藏动作就报 2 个。默认复选框可见。零选中可进入、退出并清空。四种筛选布局切换时保留草稿，应用后剩 12 篇。1001 / 1000 px 来回切换及预览撤销，检查真实模态、Tab、Escape、返回和焦点。
- 默认和 Amethyst Glass 合计每轮 24 次打开，连续两轮均只见 `GET /api/v1/entries/72` 与 `POST /api/v1/entries/72/localize-assets`。额外目录请求和隐藏目录均为零。另验五条直接进入阅读的路径。开启主题目录后分别核对侧栏、抽屉、六条冷路由、空来源、失效来源、跨页、手动与跟随、失败重开。未读、标题 `09/02`、来源 1 和 3 一并沿用，切到 70。迟到的 72→70→72 回执被拒。按已读或收藏改变集合时，当前高亮依次为 72、无、72。600 篇夹具列表与阅读目录分别挂载 19、22 行。
- 「一条轴线」CSS 共 9,463 字节，55 条规则、66 个选择器，低于 64 KiB。通过设置保存、重载，覆盖明暗两种模式及 1200、760、390 三档，共 42 张图。来源和日期可分栏，导航与搜索可同时显示，触控能进入选择，目录可与正文并排。两套提案的结构映射见[设计表](../design/css-complete-shell.md#两份提案怎样复用同一套界面)。

### 默认界面差异

基线、候选及候选复采各 268 个状态，覆盖默认与 Amethyst Glass、明暗、1200×936、760×1024、390×844，DPR 1。**原框和像素均相同 198 个，逐像素相同 208 个。** 原 34,072 个元素样本按顺序全部匹配，记录的计算样式、文档尺寸及视口均无变化。新语义节点增加 4,904 个样本，原始几何数组因此全部不同。保留框差、框架 ID、目录修订、夹具 URL 和时间差。无横向溢出。逐项见差异表，未设像素容差。

| 分组 | 状态数 | 观测与解释 |
| --- | ---: | --- |
| 勾选和来源筛选 | 20 | 10 个有像素差，10 个仅布局框变化。拆分标签和计数后，72 处未读数、80 个相邻控件发生小数取整变化，记录到两位小数的最大差 0.02 CSS px。诊断时还原合并文本可消除对应字形差异 |
| 订阅、编辑和确认 | 36 | 隔离服务的端口和刷新时间变化。另一次固定两条订阅接口返回，36 组共 4,476 个原元素的框与样式相同。仍有计数字形 7,031 个像素和窄屏 Amethyst 弹窗边缘 4 个像素不同 |
| 搜索、设置与编辑样式 | 14 | 搜索 8、设置 3、主题编辑 3。差异在焦点、光标或表单边缘。基线和候选各自复采均有 42 帧出现波动，不能用波动推断所有差异都来自环境 |

### 目录开销

- `cargo test --release --locked -p rssr-app --bin rssr-app measure_entries_projection -- --ignored --nocapture --test-threads=1` 和 `cargo test --release --locked -p rssr-presentation --lib measure_source_tree -- --ignored --nocapture --test-threads=1` 各 3 轮。40 源、每页 50，800 / 2,000 / 5,000 篇。5,000 篇下，时间分组 2.379→1.101 ms，来源分组 1.093→0.568 ms，缓存翻页 22.5→12.8 / 39.5→18.2 μs，单建来源树 0.823→0.416 ms。两轮相隔较久，原投影算法没有对应改写，不能据此声称优化带来倍数加速。
- 两套 release 产物分别运行 `scripts/browser/directory_performance.mjs`。回归包装脚本仅补传 `--directory-perf` 元数据。6 源 72 篇、1280×800、默认主题、时间分组，记录可信事件至 DOM 目标首次命中。各 7 条路径 × 3 批 × 20 次。首轮同组恢复跟随为 29.95→35.70 ms。为区分运行时段，另用同一版脚本按 A-B、B-A、A-B 交替启动，A 为基线，B 为候选，每次重新核对 5 个产物、版本和浏览器状态。每批每路径 3 次预热、20 次计入，共 840 条事件记录。首次选出的临时端口超出驱动范围，启动前退出，随后逐批检查 HTTP 和 CDP 两个端口。下表取三批各自中位数的中位数，单位 ms。两轮样本分开。

| 路径 | 基线 | 候选 | 候选减基线 |
| --- | ---: | ---: | ---: |
| 组内滚动 | 33.85 | 34.00 | +0.15 |
| 鼠标展开 | 0.80 | 1.05 | +0.25 |
| Enter 展开 | 0.95 | 1.10 | +0.15 |
| 空格展开 | 0.90 | 1.05 | +0.15 |
| 导航对齐 | 363.70 | 363.50 | −0.20 |
| 同组恢复跟随 | 35.45 | 35.35 | −0.10 |
| 跨组恢复跟随 | 35.55 | 35.80 | +0.25 |

交替复测中没有重现首轮的同组延迟。展开目录的 DOM 时间增加 0.15–0.25 ms。原始批次和监听延迟均保留，未扣减事件分发开销。这里只量浏览器内的响应，样本量不足以对帧率、显示器延迟、冷启动、原生设备和内存作推断。

### 失败与定位

- `5e6b0f58` 的独立场景通过，但矩阵缺少对应声明。`968b9c5f` 将 CSS 观测纳入现有流程，保留对缺失、非法值与默认目录额外读取的反例。
- 在隐藏的 macOS WKWebView 中，主页出现后可访问性树仍无目录按钮。记录到浏览器尺寸变化但绘制帧未执行。`248e391c` 在实际页面挂载后读取布局，隐藏时同步读取，恢复侧栏与抽屉切换。另有一次原生超时发生在锁屏，解锁后同一构建通过。
- `248e391c` 在 390px 下出现 PageDown 后 Home 未回顶。相同输入第 33 次复现，独立空白页面也能在最后一帧和滚动结束间收到 Home。`372bc014` 的驱动在文档可信 `scrollend` 且方向匹配后发送后继按键。定向复验 60/60，阅读宿主 3 轮各 16/16。未放宽位置阈值。
- `372bc014` 的两次隔离 AVD 空白启动均为 B01–B08 通过、B09 和 B10 失败、B11 未执行。准备脚本首次写入后 `user_setup_complete` 回到 0，系统设置页也无法返回桌面，WindowManager 记录 setup in progress。`f261ebf0` 只对命名、QEMU 和用户 0 均匹配的隔离 AVD 核对 HOME、前台与两个设置的读回，迟到归零至多补写一次，准备失败则在安装前退出。新增 5 个测试。受控归零和旧包定向复验单列，最终全新 AVD 无需补写。未改手机设置或应用退出逻辑。
- Windows 前两次 W03 在取消前因系统对话框未取得前台而保护性中止。只辅助激活候选窗口，并保留原驱动的焦点与路径校验。前台与原中文布局已恢复。补充计时测试首次找不到默认 Chromium，指定已安装 Chrome 后 32/32。原有 Cargo 依赖警告和环回夹具刷新告警仍在，未将在线刷新列入 Windows 结论。

### 人工验收

H01 VoiceOver、H02 NVDA、H03 TalkBack、H04 Orca、H05 实体手机边缘操作、H06 实体键盘与中文输入法均按约定未执行。自动化的焦点、模拟组词和 Windows 输入布局不代替人工验收。

## 结果

- 可本地审阅。按 `f261ebf0` 的原始回执在证据根目录运行 `python3 "$repo/scripts/summarize_ui_matrix.py" --commit "$PIN" --evidence evidence --pages evidence/pages --output matrix.json`，六端 60/60。只使用同一 SHA 的完整轮次。未推送、未合并、未触发远端工作流、未改标签或发布。
- 本机工作树下 `.handoff/css-complete-shell-f261ebf0/review/review.html` 可查看四类证据。用 Playwright 验证三档宽度下的筛选、图像解码和叠看，无外部请求。完整包 `.handoff/css-complete-shell-f261ebf0/RSS-Reader-css-f261ebf0.zip`，SHA-256 `fa2d727444931cd303691149cdb4b3838633a87ba2d436ca51244ee8d8f2f7d8`，仅本地保留。
- 解压后 `python3 verify.py --repo /path/to/RSS-Reader` 校验 2,253 个文件、两套原始几何、历史轮和矩阵，矩阵汇总逐字节一致。`node scripts/compare.cjs reference candidate new.json` 的输出与 `comparisons/pixels.json` 逐字节一致。含原始回执和夹具路径，勿作为产品包公开。

## 风险与后续事项

- Web 的空闲节点反例已经修复。Android 模拟器的空查询与非空查询各测 1 次，均能点击收栏。非空轮从计时起点到回焦 12.9 ms、搜索层移除 22.2 ms、按下 61.1 ms、click 63.1 ms、收栏 346.5 ms，滚动偏差为 0。按下时输入法已隐藏，视口未收缩。真机 B08 严格时间窗口、两种历史 SIGSEGV 仍未排除。下次保留 `searchTap.nonempty`、输入法日志和进程身份，用 `scripts/android_search_timing.py` 核对。
- Windows 的自动前台辅助不保证任意桌面状态下都能无人值守。用户主题可能改变点击目标及阅读顺序。新增的布局能力只覆盖已声明的现有操作，不会自动保证任意用户 CSS 的可访问性。
- `codex/directory-refresh-costs@706978ae` 仍独立。基于 `f261ebf0` 的 `git merge-tree --write-tree` 预览无冲突，预览树 `8b479975caf30dfe8f64bb2d0a3fc07d7f0515ff`。只验证文本可合并，未执行合并。若将来整合，复核 `pages/directory/virtual_articles.rs` 的移动和查找、目录初始化及刷新取名，并按新 SHA 复跑受影响项。

## 给下一位 Agent 的备注

先看[主题契约](../design/theme-author-selector-reference.md)、[命令与回执](../design/frontend-command-reference.md)和[目录规则](../design/entries-directory-follow.md)。原检出和其他工作树均保留。新证据不要覆盖本轮文件。只有文档后续提交可沿用上述产品和脚本的验收，重判仍传固定 SHA。
