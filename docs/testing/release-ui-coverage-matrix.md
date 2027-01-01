# 用户流程与反馈验收矩阵

每条用例从用户能执行的操作开始，检查界面上可见或可访问的反馈，再检查重进页面、重载或另一个会话实际能读到的结果。生产入口为 Dioxus 页面、同源 rssr-web 和 SQLite。表中的编号用于定位失败；列表与表单的版本和证据见[界面交接](../handoffs/2026-12-11-ui-feedback.md)，Android 双返回退出的发布包复现与验收见[退出交接](../handoffs/2026-12-12-android-home-exit.md)。

## 运行与留证

在仓库根目录构建同一提交的正式页面、服务和造库工具。安装 CI 锁定的 Playwright（见 [CI 工作流](../../.github/workflows/ci.yml)），设置 `NODE_PATH` 和 `CHROME_BIN` 指向对应模块与 Chrome。默认服务器与造库工具取自 `target/debug`，页面取自 Dioxus 的 release/web/public。自定义产物可用 `RSSR_WEB_BIN`、`RSSR_FIXTURE_BIN` 和 `PUBLIC_DIR` 指定。

```bash
dx build --platform web --package rssr-app --release --locked --debug-symbols false
cargo build --locked -p rssr-web --bin rssr-web -p rssr-infra --example browser_fixture_library
bash scripts/run_ui_workflows.sh
```

统一入口为每次运行新建证据目录，执行工作区、两套预设、主题、首次订阅、服务器长任务和反馈反例，最后逐行判定。某个套件失败后，独立套件继续执行。只重跑受影响功能时可用 `node scripts/browser/rssr_ui_feedback_acceptance.cjs directory reader`；部分运行保留自身断言记录。Pages 由独立工作流打包和验收，macOS 命令见下方。

## 证据判定

驱动按测试对象管理连接。Android 首页退出组会按预期销毁 WebView，不创建阅读器触摸会话。返回组和阅读组仍检查触摸会话清理，发生断连时保留最先失败的操作。正式 Web 视口测试只关闭自己创建的标签页，通过浏览器接口确认该目标消失。页面检查中的断连、关闭请求失败或目标残留均判失败。

各流程按实际执行宿主分别判定。原 P02 的自动化部分见 W03、B04–B07、G01–G02，感知与实物检查见 H01–H06。下表最后一列是机器读取的必需见证，按实际 JSON 中完整的场景名或断言名匹配。同一行列出的每项都要通过。大括号表示穷举维度，工作区宽度为 1536、390，桌面阅读宿主为 1280、390，Android 在判定时把 `@width` 替换为设备报告的实际视口宽度；目录排序取 1278 浅/深、760 浅、390 深。列表几何取四套配色、六种宽度、两档字号。一次重命名要同时更新断言与矩阵。

| 代号 | 运行产物及内容 |
| --- | --- |
| WEB、GLASS、THEME、FEED、SERVER | 正式 [Web 驱动](../../scripts/run_server_web_regression.sh) 的默认、Amethyst、主题、首次添加、长任务五份 `assertions.json`。记录真实服务器构建号，回归另核对预设。 |
| UI、WS、LIFE | [订阅和导入交互](../../scripts/browser/feed_feedback_scenarios.cjs)、[界面反馈](../../scripts/browser/rssr_ui_feedback_acceptance.cjs)、[文章与订阅工作区](../../scripts/browser/rssr_workspace_acceptance.cjs)、[页面生命周期](../../scripts/browser/rssr_entries_lifecycle_acceptance.cjs)。 |
| WINDOW、PAGE | [目录窗口与键盘](../../scripts/browser/rssr_directory_window_review.cjs)、[跨页排序](../../scripts/browser/rssr_directory_page_order_acceptance.cjs)。 |
| CSS | [页面语义、输入与主题布局](../../scripts/browser/rssr_css_shell_acceptance.cjs)的 `workspace/css_shell/acceptance.json`。每个场景保留实测值，按既有流程逐项核对。 |
| PREF、HOST | [设置、文件和 WebDAV](../../scripts/browser/rssr_native_preparation_acceptance.cjs)、[阅读会话与快捷键](../../scripts/browser/rssr_reader_host_acceptance.cjs)。两者在隔离的正式 Web 服务上运行。 |
| ORACLE | [反馈反例](../../scripts/browser/feedback_oracles.browser.cjs)对 X05 注入单一错误，记录预期中的断言拒绝和独立读回的值。 |
| WIN、WINREADER、ANDROID、ANDROIDREADER | [原生返回与阅读驱动](../../scripts/browser/rssr_back_navigation_acceptance.cjs)连接隔离应用进程的 WebView，记录 EXE 或已安装 APK 的 SHA-256、源码提交、视口和逐项断言。每个系统分别留存返回与阅读两份报告。 |
| ANDROIDHOME | 在单独的应用会话验证首页提示、任务结束、重新启动和收藏读回，生成 `android/home/acceptance.json`。其他导航场景失败时，此会话仍会运行。 |
| ANDROIDREL | [Release 退出验收](../../scripts/browser/android_release_exit_workflow.cjs)直接驱动正式包名的不可调试 APK。以临时测试密钥签名，核对已安装 APK、R8 映射的 SHA-256 与提交；启动页用 Android 辅助功能树确认。首按前后用系统截屏与简体中文 OCR 逐字比对提示，退出取自系统任务记录。 |
| WINFILES、ANDROIDFILES、INPUT、GTK | 真实 Windows 通用文件面板、Android DocumentsUI、输入法与系统选择菜单，以及 Linux WebKitGTK / AT-SPI / XDG 文件面板。CI 留存每个宿主独立的执行报告。 |
| MAC | [macOS 原生窗口脚本](../../scripts/test_macos_ui_workflows.py)构建当前源码，创建隔离库，通过 macOS 辅助功能树操作应用，记录二进制 SHA-256，并独立读取 SQLite。 |
| DEMO | [真实 Pages 交互](../../scripts/browser/pages_smoke.mjs)的 `result.json`。记录页面使用的 WASM 摘要，与打包时留存的摘要和检出提交相配。 |

Web 工作区将独立套件分成两组并发运行，共用一次构建。每组使用独立端口，每个套件使用独立资料库与浏览器会话。任一组失败都会保留各组报告并拦截 CI。

每个执行平台各自保存 `workflow-results.json`。每条记录带流程 ID、运行平台、精确见证和结果；源报告带相对路径及 SHA-256。只要当前平台有 `failed`（断言或套件失败）、`missing`（报告或断言缺席）、`skipped`（未执行）或 `invalid`（构建、预设或报告不符），命令返回非零。`other-host` 指向另一工作流，`manual` 需要对应设备记录。离线复核时，按下列目录放置同一次 CI 的产物。

```bash
# web/ 存 ci-ui-default 与 ci-ui-amethyst-glass，workspace/ 存 ci-reading-workspace，各保留子目录。
python3 scripts/check_ui_feedback_matrix.py --profile web --evidence target/matrix --output target/matrix/workflow-results.json
# 在有辅助功能权限的 macOS 图形会话中运行，使用全新目录保留首次失败。
RUN="$(mktemp -d)"
python3 scripts/test_macos_ui_workflows.py --output "$RUN/macos"
python3 scripts/check_ui_feedback_matrix.py --profile macos --evidence "$RUN" --output "$RUN/workflow-results.json"
# 当前 Pages 运行目录同时包含打包回执 pages-build.json 和浏览器回执 result.json。
python3 scripts/check_ui_feedback_matrix.py --profile pages --evidence "$PAGES_RUN" --output "$PAGES_RUN/workflow-results.json"
```

Windows 使用同一提交的原生 EXE 和造库程序；Android 从同一次打包中提取已核对摘要的 APK 和 SQLite 写锁工具。本地运行 Release 退出套件时，`tesseract --list-langs` 应包含 `chi_sim`，CI 通过 Ubuntu 软件包提供该语言。两个命令都准备新库、启动真实窗口、执行各套件并生成 `workflow-results.json`。共用设备的系统键、剪贴板和文件面板依次操作；各操作系统在不同 runner 上并发。

```powershell
cargo build --locked -p rssr-app --bin rssr-app -p rssr-infra --example browser_fixture_library
python scripts/native_ui/host.py windows --binary target/debug/rssr-app.exe --fixture-bin target/debug/examples/browser_fixture_library.exe --output target/windows-ui-run
```

```bash
# 下载同一提交的 ci-android-ui-inputs 与 ci-web-server，并设置 NODE_PATH 到锁定版本的 Playwright。
python3 scripts/native_ui/host.py android --serial "$EMULATOR_SERIAL" --binary target/android-ui-inputs --fixture-bin target/ci-server/examples/browser_fixture_library --output target/android-ui-run
# Linux 使用与 CI 相同的隔离显示和会话；程序、造库工具与 GTK / portal 来自当前环境。
xvfb-run -a dbus-run-session -- bash scripts/native_ui/run_linux.sh target/linux-ui-run
```

没有指定宿主或缺少回执时，该宿主的逐行判定返回非零并标出 `missing`。Linux、Windows 和 Android 运行参数与工具版本见 [CI 工作流](../../.github/workflows/ci.yml)。

默认检验当前 Git HEAD。历史候选可传 `--commit` 指定完整提交号。PR 工作流记录实际检出的合并测试提交。离线复查应同时核对 GitHub 运行编号和工件来源。

## 用户流程

“入口”列记录稳定的 `action/`、`nav/`、`field/` 选择器（分别对应 `data-action`、`data-nav`、`data-field`）以及无选择器的原生操作。每行的准备条件、操作、反馈和最终状态都是验收的一部分。涉及两个页面的回执还要核对收到反馈的页面身份。

| 编号 | 入口 | 准备与操作 | 用户得到的反馈 | 状态、恢复与断言 | 自动化见证 |
| --- | --- | --- | --- | --- | --- |
| A01 | 登录、退出、返回阅读器 | 无 cookie 打开设置；输错密码，再用夹具账户登录；确认退出，再访问设置 | 错误栏可读，正确登录回到设置，退出后再次出现登录表单 | 错误凭据留在登录页；检查受保护的深链与新会话 | `UI/login`、`SERVER/proxy-origin-cookie-csrf` |
| A02 | `nav/entries` `nav/feeds` `nav/settings` `action/activate-home` `action/toggle-nav` | 从不同页面点 R，折叠和展开主导航，再次点首页 R | 当前页标记可见，按钮名称随“首页/刷新”变化；刷新忙碌时有状态 | 从其他页面回首页只导航，再点才刷新；刷新中重复点击共用任务 | `WEB/nav collapse none 360: a new session starts expanded`、`GLASS/nav collapse amethyst-glass 360: a new session starts expanded`、`WEB/settings to Home only navigates`、`WEB/repeated Home activation starts one batch`、`WEB/Feeds reflects a refresh started on Home with disabled busy feedback` |
| A03 | `action/toggle-search` `field/entry-search` | 展开搜索，输入标题、Enter、Esc；窄屏及输入法组合中重复；输入中切换目录位置 | 输入框获得焦点；查询结果、计数和空态随已提交内容变化，组合输入完整；列表和阅读器保留焦点、选区方向与组合文本 | 重新进入和刷新回到当前有效查询；清除空态后焦点回可用控件 | `WS/queryStability`、`LIFE/search-refresh-return-{workspaceWidth}`、`WEB/Escape during IME composition leaves search open`、`WEB/search toggle restores navigation`、`CSS/layoutFocus` |
| A04 | `field/startup-view` `action/dismiss-startup-failure` `action/retry-settings-load` `action/retry-settings-reread` | 切换全部/上次订阅，保存后启动；让启动目标或设置读取失败，再恢复 | 正常时落到目标；失败时显示对应错误和可用的关闭/重读入口 | 核对落点与恢复后的真实设置；已有草稿保留 | `WEB/pending entries do not claim the library is empty`、`WEB/reopening after a read failure preserves existing entries`、`SERVER/startup-target-fails`、`SERVER/settings-read-fails-at-start`、`CSS/surfaces` |
| F01 | `field/feed-url-input` `action/add-feed` | 新库输入 RSS 地址按 Enter；慢响应时继续编辑，或粘贴另一地址 | 提交期间显示正在添加；成功提示首次刷新结果，列表出现实际来源 | 仅清空仍等于已提交值的输入；重复、无效和失败不吞草稿 | `FEED/a first run adds, refreshes and reads a subscription`、`WEB/Enter adds the subscription exactly once`、`WEB/completed subscription keeps the next address typed during refresh`、`WEB/repeated pending submits produce one refresh and do not add the next draft`、`UI/feedRejection` |
| F02 | `action/select-feed-candidate` `action/cancel-feed-discovery` | 输入有两个候选的网站；取消，再提交并选另一项 | 可读候选标题和完整 URL、选择提示；取消后候选消失，选中后显示首次刷新回执 | 取消时订阅数不变且原输入保留；重载只有选定地址。发现期间离页收到重选提示 | `UI/discovery`、`SERVER/feed-discovery-after-reopening` |
| F03 | `action/edit-feed` `action/save-feed-edit` `field/feed-edit-name` `field/feed-edit-url` `action/cancel-feed-edit` `action/close-feed-edit` `action/reset-feed-title` | 打开铅笔，改显示名称和地址；用冲突地址保存，再修正、取消或恢复原名 | 错误就近显示，草稿保留；成功关闭，条目显示新名称及完整 URL | 重开编辑核对实际值；另一页先改址时，旧编辑只改名也须拒绝并保留草稿和新地址。已有文章、筛选范围及迟到保存按来源身份处理 | `WS/staleFeedEdit`、`WS/editing`、`WS/editEdges`、`WS/stalePageSaveAfterSourceEdit`、`WS/dialogComposition`、`CSS/surfaces` |
| F04 | `action/refresh-all` `action/refresh-feed`、首页下拉 | 新增、零新增、失败或慢订阅；点单源、刷新全部，手机下拉跨过/未跨阈值 | 名称、进行中、部分失败/新增数和最终反馈在正确位置可见；下拉有阈值提示 | 单源范围、合并重复请求、离页后完成、重载后只读刷新 | `WEB/short pull does not refresh`、`WEB/a manual refresh fetches every subscription once`、`WEB/refresh failure is exposed and releases the gate`、`GLASS/successful manual refresh shows a completion message`、`SERVER/job-survives-page-switch` |
| F05 | `action/remove-feed` `action/cancel-remove-feed` | 删除有文章的来源，先取消再提交，忙碌时重复触发。另在等待确认时完成 OPML 导入 | 第一次展示具体来源、后果、确认和取消；取消后焦点回该行；提交后有等待状态 | 取消无删除。成功后来源及其文章消失，被移除来源的筛选范围有可解释空态。新快照改变配置后需重新确认。拦住已提交的删除，另一页改址或同址重订并收藏后再放行，原删除应返回 409，保留新来源及收藏 | `LIFE/removed-source-scope-{workspaceWidth}`、`WS/editEdges`、`UI/removeFeed`、`WS/deleteAfterSnapshotChange`、`WS/staleFeedDelete`、`WS/readdedFeedDelete` |
| F06 | `nav/feed-entries` `nav/back` | 打开单个订阅，打开一篇再返回；从首页打开并比较 | 来源上下文、文章数量与导航名称随入口而变 | 同源前后篇与全局未读导航各自按当前上下文，返回保留会话位置 | `WEB/separate feed navigation can still open a read entry`、`WEB/unread shortcuts do not fall back to already read feed entries`、`HOST/navigation-{readerWidth}` |
| L01 | `action/open-source-filter` `field/entry-source-filter` `action/apply-source-filter` `field/source-search` `action/toggle-all-sources` `action/toggle-source` `action/close-source-filter` `action/cancel-source-filter` `action/toggle-entry-filters` | 搜索来源，逐项/全选/半选；清空、取消、Esc，再选一个并应用；编辑时切换行内、浮层、抽屉和分栏 | 空选择时应用禁用；关闭焦点回入口；按钮显示“全部来源”或“已选 N 个”，展开可读全名；只保留一份来源草稿和搜索选区 | 取消保留文章勾选和原范围；应用后清选择、计数和每行来源正确 | `WS/sources`、`WEB/partial source draft projects the mixed checkbox state`、`WEB/empty source draft cannot be applied as all`、`WEB/applying source draft clears article selection`、`WS/shortSourceDialog`、`WS/dialogComposition`、`CSS/filters` |
| L02 | `action/clear-entry-filters` `action/filter-read` `action/filter-unread` `action/filter-starred` `action/filter-unstarred` | 叠加状态与来源筛选，制造零结果，通过空态或列表选项清除；把未读和收藏移到快捷区后交替点按 | 选中标线、按下语义与筛选摘要一致；空态说明原因；列表选项支持 Esc 和外部关闭；快捷区和面板没有重复控件 | 实际行标记匹配条件；清除后恢复结果并处理旧标签页范围 | `WS/queryStability`、`WS/clearFiltersFromStalePage`、`LIFE/status-filter-buttons`、`WEB/always visible filter summary explains every active condition`、`GLASS/always visible filter summary explains every active condition`、`CSS/quickFilters` |
| L03 | `action/group-by-source` `action/group-by-time` `action/toggle-archived` `action/toggle-entry-options` | 在两种分组间切换，开关归档可见性，重载 | 组名、数量、当前分组、隐藏归档数量说明与列表相符；取消来源草稿保留即时生效的状态与归档条件 | 保留已提交的工作区偏好；跨页更新不同字段不会相互覆盖 | `WS/preferenceOrdering`、`WS/twoPagesSaveDifferentFields`、`PAGE/{orderView} page identity and responsive layout`、`CSS/filters` |
| L04 | `action/select-entry` `action/select-current-page` `action/entry-page-next` `action/entry-page-previous` `action/toggle-entry-selection` | 当前页选择零、一、全选；键盘空格切换，翻到末页再返回；触摸进入和退出选择模式 | 选中数完整可读；全选状态分三态，批量入口可用性、页码及边界一致；零勾选时仍可处于选择模式 | 翻页重置选择；来源与目录操作对选择有明确影响；读写时不会误作用到新一页 | `WS/selection`、`WS/responsive`、`WS/markingWhilePaging`、`UI/LIST {palette} {width} {scale}`、`CSS/parts` |
| L05 | `action/mark-selected-read` `action/archive-selected` `action/mark-read` `action/toggle-starred` | 在过滤列表逐行/批量操作，按下后迟延、拒绝或导航，再从服务器重读 | 仅相应按钮忙碌；已读图形、收藏按下状态、行和回执一致；失败保留可重试状态 | 只写所选 ID，归档补齐页；原页已关闭时回执送全局，新页面不冒领 | `WS/pendingWrites`、`WS/articleWritesSurviveNavigation`、`HOST/writes-{readerWidth}`、`WEB/reader write errors remain visible and leave the button state unchanged` |
| D01 | `action/open-directory` `action/close-directory` | 1000 与 320px 用 Enter 打开；正反向 Tab、尝试聚焦背景，分别用 Esc、收起或遮罩关闭；打开时扩到 1001px；预览和撤回目录布局 | 模态目录有名称、初始焦点和可循环的可用项；背景不接受焦点；关闭回入口，宽屏恢复侧栏；恢复侧栏时保留原收起状态 | 名称相同的目录只有一个在工作；收起或变更视口不清选择、上下文 | `UI/directory`、`WEB/short floating directory does not scroll unnecessarily`、`WS/selection`、`CSS/panels` |
| D02 | `action/expand-directory-source` `action/collapse-directory-source`、来源/月/日/文章 `nav/entry-directory-month` `nav/entry-directory-date` `action/toggle-directory-branch` `nav/locate-entry` | 展开、收起、手动滚目录，再滚正文和跨页跳转；改变顶栏高度、移到侧边或点按隐藏 | 当前层级、展开/收起和活动文章与正文位置相符；手动浏览不突然跳回；定位按实际遮挡确定可读起点 | 保持同页选择与手动位置，跨页回执按原上下文处理；新查询重建目录 | `WEB/time: same-page directory jump preserves route history`、`WEB/source: cross-page article navigation clears the old selection`、`WEB/source: main keyboard scroll resumes within the current group`、`WS/selection`、`CSS/readableAnchors` |
| D03 | 长目录键盘、滚轮、窗口重排 | 600 项目录到尾部和另一分支；隐藏、改宽度、重开；叠加迟到滚动；在阅读目录中滚轮浏览并用 Enter 切篇 | 原来可见的逻辑文章仍在视口，焦点/展开状态可达；手动浏览优先；当前篇可见，手动浏览不被打断 | 核对实际文章 ID、已选 ID、逻辑总数和渲染窗口，并覆盖 5000 篇跨页顺序 | `WINDOW/Hidden resize restores the same logical row and selection`、`WINDOW/Multiple expanded windows preserve the middle article across hidden resize`、`WINDOW/Shift+Tab traverses backwards and outside Tab does not resume follow`、`PAGE/last directory article retains global page identity`、`CSS/virtualReader` |
| R01 | 打开标题、原文、`action/open-original` `nav/reader` | 打开有/无作者、原文链接或缺失文章的长正文；返回再进；分别从已加载列表和冷链接进入，按主题开启目录并模拟读取失败 | 标题、来源、时间按实际资料展示；错误替换加载标题，隐藏空元信息；有原文才有入口；默认无目录请求。启用后按有效查询或路由范围显示，目录失败仍可阅读 | 核对本地时间和链接目标；无效 ID 可导航离开，错误后重读可恢复 | `UI/reader`、`WEB/missing title falls back to the subscription address; blank author and missing link are hidden; missing time is unknown`、`WEB/the original link opens a new tab without an opener and keeps the reader`、`HOST/recovery-{readerWidth}`、`CSS/readerOptIn`、`CSS/readerScope`、`CSS/coldRoutes`、`CSS/directoryFailure` |
| R02 | `nav/previous-unread-entry` `nav/next-unread-entry` `nav/previous-feed-entry` `nav/next-feed-entry`、J/K/M/F/方向键 | 首中末文章、同来源/全局、输入中和图片打开时试快捷键；分别在离页前、离页后送达筛选保存回执，在筛选目录下改标记，快速往返同篇后再释放旧响应 | 上/下一篇可用性、标题、已读/收藏状态同步；输入框、组合键和图片内操作不误跳；只按关联标记更新目录。离页后保存完成只追加一次同范围重读，旧响应不替换当前篇的目录 | 单独验证按键与按钮、返回阅读位置、服务端标记重读；跳篇清旧图层和回执 | `HOST/shortcuts-{readerWidth}`、`HOST/navigation-{readerWidth}`、`WS/readerWritesSurviveNavigation`、`WEB/finishing all unread entries disables both unread directions`、`CSS/readerWrites`、`CSS/latePreference`、`CSS/lateDirectory` |
| R03 | `action/open-reader-image` `action/close-reader-image`、正文选取、链接、数学和代码 | 阅读含图片、长代码、多列表格、公式的内容；选文字、开大图、Esc/关闭、聚焦文末链接 | 正文保持单列，可横滚的内容局部滚动；图层关闭可回到图片；文末焦点真实命中链接 | 跨阅读页时图层关闭；各屏宽的四个底部按钮均可触达 | `UI/reader`、`WEB/viewer uses rendered image and native modal focus`、`WEB/closing image restores scroll and focus`、`WEB/native copy shortcut copies the reader selection` |
| R04 | 正文点按与页内阅读位置 | 在 1280 和 390px 打开长文，点同一段两次，逐次测量该段上边缘和页面滚动位置 | 上下栏一起消失，再一起出现。隐藏时点击穿透，正文位置偏差至多 1 CSS px | 检查实际绘制、命中和文字位置，保留两态截图 | `HOST/controls-tap-{readerWidth}` |
| R05 | 滚动与键盘找回工具栏 | 轻滚 2px，再滚过一行，到文末、往回翻一页、回到页首。把行高设为 normal，再按 PageDown 和 Home。手动收起时按 Tab，搜索框内输入并滚动 | 轻滚保留两栏，翻页收起，到两端显示。Tab 焦点可见，输入值与当前文章保持一致 | 翻页后先核对主文档沿预期方向滚动并收到可信的 `scrollend`，再按一次 Home，距页首不超过 2 px。搜索收起后可返回列表 | `HOST/controls-scroll-{readerWidth}`、`HOST/controls-focus-{readerWidth}` |
| R06 | 正文选字、图片、切篇 | 双击选字并等候单击判定，在隐藏状态打开图片并关闭。按 J 切文后返回 | 选中文字可读。图层关闭后焦点回图片，两栏仍保持隐藏。新文章及返回文章均显示导航 | 在两套宽度记录起始文章标识，生命周期检查离页后释放监听 | `HOST/controls-content-{readerWidth}`、`HOST/navigation-{readerWidth}` |
| R07 | 玻璃表面与一屏短文 | 默认与 Amethyst 的浅、深模式打开短文，切换减少透明度和强制颜色。在无法滚动的正文中点按、滚轮、再点按 | 常规表面半透模糊，深浅极端底图上的启用标签对比至少 4.5∶1、导航图标至少 3∶1。减少透明度与强制颜色使用不透明底色 | 短文保持手动选择，滚轮空转没有副作用。检查合成色与两栏的实际点击命中 | `UI/READER surface {palette}` |
| S01 | `field/theme-mode` `action/apply-theme-preset` `action/save-settings` | 切换浅/深/跟随系统及默认/Amethyst，预览、离开、保存后重进；保存期间再次编辑；在不同宽度和缩放下预览主题变量 | 两卡可比较、当前已选可读；有未保存修改、正在保存、已保存或具体失败提示；标题、正文和缩进生效，点击区仍可用 | 仅显式保存才持久化；保存中的后续修改仍是草稿；重读核对对应字段 | `SERVER/settings-preview-explicit-save`、`PREF/per-field-save-and-later-edit-{workspaceWidth}`、`UI/appearance`、`THEME/theme amethyst-glass: the reader shows the entry with the theme`、`CSS/tokens` |
| S02 | `field/refresh-interval` `field/archive-after-months` `field/entries-page-size` `field/reader-font-scale` | 各输入清空，整数填小数或字号溢出；修正一次并保存，重载核对四项 | 原输入及焦点保留；输入靠近底栏时完整错误仍可见，字段描述读出沿用上一有效值；修正撤去错误 | 无效文本不变成新值；成功回执与字段修订对应，不抹掉保存期间的新输入 | `UI/fieldErrors`、`PREF/equal-value-save-retires-parse-feedback-{workspaceWidth}`、`PREF/font-overflow-keeps-previous-edit-and-retires-file-{workspaceWidth}` |
| S03 | `field/custom-css` `action/apply-custom-css` `action/clear-custom-css` `action/import-custom-css-file` `action/export-custom-css-file` `action/toggle-theme-advanced` | 手工预览或清空 CSS，导入 UTF-8/BOM、无效字节、两次乱序文件，再导出；保存单轴测试主题，切换浅深色与三档宽度并重载 | 显示预览/读取失败/导出反馈；出错保留上一份可用内容；可打开高级设置；核对列表、阅读器、设置页布局及操作 | 校验下载字节、过期 FileReader 不覆盖新文件，不触发额外保存；显式保存后服务器有相同内容 | `PREF/theme-utf8-bom-export-and-stale-file-{workspaceWidth}`、`SERVER/settings-preview-explicit-save`、`CSS/oneAxis` |
| S04 | `action/open-github-repo` | 在设置打开项目链接，再模拟浏览器阻止弹窗 | 成功打开精确仓库 URL；阻止时有可读失败原因和重试方法 | 原设置仍可使用，草稿和资料库无写入 | `UI/repositoryLink` |
| S05 | 数字越界、默认值与再次保存 | 输入超过字段上限的刷新间隔并保存；修正间隔，把每页数量填为 0 再保存 | 首次提示明确上限，保留错误草稿；第二次显示已保存，并说明每页数量回退为 100 | 拒绝后独立读取全部设置等于基线；重载页面和服务端均为新间隔及 100，其余字段相同 | `UI/saveRangeAndDefault` |
| X01 | `field/config-text` `action/import-config` `action/export-config` `field/opml-text` `action/import-opml` `action/export-opml` | 用带来源别名的内容导入导出 JSON 和 OPML。在途编辑并重复提交。另一页先修改设置后再确认旧配置 | 配置覆盖显示影响范围，OPML 直接追加。等待时禁用对应按钮，迟到导出不覆盖新输入。冲突显示未导入并保留草稿 | 核对 URL、显示名和独立读回的来源与设置。各操作只派发一次。旧指纹返回 409，重新确认前不得覆盖另一页的写入 | `WS/importNames`、`WS/subscriptionExchange`、`WS/configConflict`、`SERVER/two-browsers` |
| X02 | `field/webdav-endpoint` `field/webdav-username` `field/webdav-password` `action/toggle-password-visibility` `action/push-webdav` `action/pull-webdav` | 向隔离 WebDAV 上传，二次确认下载；下载等待时本页改不同字段，切换密码显隐 | 显隐按钮名称与输入类型一致；显示上传/下载回执；回执只覆盖对应字段 | 真实 HTTP PUT/GET 读回远端配置；本页较新的草稿保留，保存后再读服务器 | `PREF/download-merges-per-field-and-retains-edit-feedback-{workspaceWidth}`、`PREF/remember-and-stop-webdav` |
| X03 | `action/save-webdav-sync` `action/clear-webdav-sync` `field/webdav-saved-endpoint` `field/webdav-sync-status` | 只有密码时试图记住；补用户名、记住、重载，再停用；两台设备同时修改 | 字段缺失有错误，显示已记住的地址和同步状态；不显示密码；停用有回执 | 重新进入核对已记住/已清除；两边都改时保留冲突供手工选择 | `PREF/remember-and-stop-webdav`、`PREF/webdav-conflict-and-explicit-resolution` |
| E01 | `action/dismiss-job-notice`、离页、重开、刷新 | 延迟添加、刷新或批量标记后换页、重开同页或整页重载。配置导入写入后延迟响应，重开订阅页并确认新草稿 | 活页显示本地结果，已离开的任务显示全局通知可关闭；重载后只显示实际资料 | 查任务请求数和真实写入；后挂载同名页的状态不会被旧回执覆盖 | `SERVER/job-ends-after-the-page-was-left`、`SERVER/reload-loses-the-job`、`WS/articleWritesSurviveNavigation`、`WS/configImportAfterReturn`、`SERVER/page-gone-stops-polling` |
| E02 | 断网、恢复、两标签、后台重新可见 | 写入后丢响应、读失败、超时或畸形回执；恢复网络、切换焦点、第二浏览器改值 | 写结果未知与明确失败分别展示；重读后行或设置能更新，不补发成功提示 | 断言写请求次数、无自动重发、读刷新合并、草稿不丢，后台轮询在时限内 | `SERVER/unknown-write-then-reread`、`SERVER/read-failure`、`SERVER/malformed-answers`、`SERVER/malformed-poll-backoff`、`SERVER/reread-triggers`、`SERVER/background-tab-time-limit`、`SERVER/failures-and-unknowns-visible`、`SERVER/no-browser-periodic-refresh` |
| E03 | `action/reload-page` `action/reload-anyway` `action/sign-in` `action/sign-in-anyway` | 设置有草稿时令会话过期或构建不一致；存储可用、满额、离开时继续编辑 | 提示重载/重登和草稿是否能保留；无法保留时停留，只有显式选择才放弃 | 同标签恢复一次，草稿仍未保存；旧版本写入被拒绝且资料库保持原值 | `SERVER/build-mismatch-keeps-edits`、`SERVER/draft-storage-unavailable`、`SERVER/later-edit-not-kept-stays`、`SERVER/restored-draft-then-sign-in`、`SERVER/stopped-departure-restores-once`、`SERVER/stopped-departure-then-saved`、`SERVER/slow-departure-lands-late` |
| X04 | JSON 导入错误、修改后重试 | 导出有效配置；填入残缺 JSON 请求确认，继续编辑，然后重新确认；修正为合法且改变刷新间隔的配置并导入 | 编辑撤回旧确认；错误提示说明 JSON 无效，原文仍在；重试先请求确认，再显示配置包已导入 | 每次拒绝或仅确认后重新读订阅、指纹、文章计数和设置；成功重载后只有指定偏好改变 | `UI/configRecovery` |
| X07 | 已确认的配置导入仍在执行 | 夹具延迟真实 PUT，确认后继续编辑下一份文本，再试提交，随后释放响应 | 提交时状态栏显示正在导入；按钮禁用且有忙碌语义；完成后恢复可用并保留下一份草稿 | 总共一次 PUT，服务端保存第一次提交的配置，下一份文本需要重新确认 | `UI/pendingConfigImport` |
| X05 | OPML 解析失败与恢复 | 输入残缺 XML；修正为包含一个新 URL 的 OPML，提交后重载 | 失败栏指出 OPML 无法解析，编辑内容完整；恢复后显示 OPML 已导入 | 拒绝不写库；成功后恰好多一个订阅，旧订阅、文章数和设置相同 | `UI/opmlRecovery`、`ORACLE/wrong-message`、`ORACLE/missing-write` |
| X06 | WebDAV 拒绝写入、手动重试 | 编辑未保存的数字草稿；令隔离端点拒绝 PUT；恢复权限并手动再传一次 | 首次明确显示上传失败，输入仍为草稿；第二次显示已上传 | 逐次核对远端内容、本地设置、草稿和 PUT 次数；重试只上传已保存配置，按保存后才写入草稿值 | `PREF/webdav-upload-denied-and-retried` |
| P01 | Pages 首次打开、阅读、星标与网络入口 | 用 pages-demo 构建及内置种子进入列表、阅读与设置，再刷新 | 允许的本地操作立即反馈；尝试在线新增显示静态演示限制 | 重载回到演示数据，正式 Web 构建独立运行 | `DEMO/deep-link-reader`、`DEMO/favorite-reload-reset`、`DEMO/network-action-feedback`、`DEMO/article-rendering-and-attribution` |
| P03 | macOS 原生窗口的目录 | 在隔离库中打开真实应用，窗口调为 720px；点打开目录，再点收起 | AX 树出现名为“文章目录”的对话框；关闭后入口重新可用 | 复核同一窗口的四份 AX 快照和各自摘要。返回时树须完整，原弹层消失，入口可点击 | `MAC/directory-modal` |
| P04 | macOS 原生主题与保存 | 从列表进设置，预览 Amethyst Glass，点保存；回首页再进设置 | AX 树先出现未保存，再出现设置已保存，重进显示当前已选 | 八步 AX 回执与同一窗口匹配。独立读取 SQLite，预览不改库，保存后只有 CSS 改为完整预设，重进保持 | `MAC/theme-persistence` |
| W01 | Windows 原生返回与弹层 | 在 1280、390px 的 WebView2 中滚入长文、开关大图并返回，再开来源、目录和订阅编辑 | 关闭图片后焦点回到图片，滚动位置恢复；退出当前弹层回到所属页面 | 核对阅读位置、返回目标与关闭后的页面；用 EXE 摘要及进程归属绑定当前候选 | `WIN/toolbar-position-and-image-priority-{readerWidth}`、`WIN/source-directory-and-edit-dismiss-{readerWidth}` |
| W02 | Windows 原生阅读快捷键 | 在上述两种宽度切换已读与收藏、切篇、关图、离页；在输入和组合输入中按键 | 状态随操作切换，输入时保留文本；关图回焦、切篇前保存位置 | 在快捷键按下时记录可见段落及偏移，返回时要求原文相同且偏移差 ≤3px。另在段落上方加入 96px 后重复，核对文章 ID、监听器与样式清理 | `WINREADER/reader-shortcuts-flags-and-return-{readerWidth}`、`WINREADER/reader-host-lifetime-{readerWidth}`、`WINREADER/reader-shortcut-inputs-{readerWidth}` |
| B01 | Android 系统返回与保存门禁 | 在独立测试包中打开大图、来源、目录、订阅编辑；持有真实 SQLite 写锁时按系统返回 | 按返回优先关闭最上层，回到正确控件；保存中编辑器保持打开，解锁后关闭，重进订阅页能看到已保存的名称 | 核对原生返回事件、页面、图片位置和持久化结果；ADB 进程、已安装 APK 与 CDP 属于同一次启动 | `ANDROID/toolbar-position-and-image-priority-@width`、`ANDROID/source-directory-and-edit-dismiss-@width`、`ANDROID/saving-editor-consumes-system-back` |
| B02 | Android 路由返回与连按 | 在阅读页触发位置采集成功、失败及超时，连续按三次返回；采集中切页后再按一次 | 返回落在预期页面，同一轮只导航一次。切页后旧采集失效，下一次返回可用 | 系统返回前核对原 PID 和前台。仅在有效清单暂无恢复中的 Activity 时最多采样三次，恢复后还须核对焦点窗口。按键只发送一次。操作时在 Dioxus 关闭通道前挂起采集，核对当前路由、捕获次数及事件次序。超时返回须在 400 至 1500 ms 之间（不含上限），切页后释放迟到回执不得改变路由 | `ANDROID/system-capture-success-failure-timeout-and-merged-input`、`ANDROID/route-change-cancels-capture-and-allows-next-return` |
| B03 | Android 阅读状态、图片与快捷键 | 在实测视口读长文，切换已读/收藏、切篇；按系统返回关图，在输入中发送受控按键 | 阅读状态更新，关图回焦、位置恢复；输入中的快捷键不会切走文章 | 按键前记录可见段落，在上方高度改变后返回，读到原文且视口偏移差 ≤3px。另核对节点、文章 ID 与退出后的监听清理。系统输入法见 B04，物理输入见 H06 | `ANDROIDREADER/reader-shortcuts-flags-and-return-@width`、`ANDROIDREADER/reader-host-lifetime-@width`、`ANDROIDREADER/reader-shortcut-inputs-@width` |
| W03 | Windows 通用文件面板 | 编辑 CSS 草稿，实际打开面板取消；重新打开并选择带中文、空格和标点的文件，保存后重进 | 取消提示可见且原草稿保留；选择后显示已载入并预览，显式保存才显示保存成功 | 核对原生对话框所属 PID 和前台。发出一次文件名快捷键后限时等待本面板的 Edit 1148 获得焦点，记录等待过程。直接写入完整 Unicode 路径并逐字读回，再次核对同一控件、焦点与前台，一致后才确认。分别读 SQLite 与重进字段。再编辑后看见离页提示，主动离页重开时恢复已保存值 | `WINFILES/cancel-keeps-draft-and-library`、`WINFILES/select-preview-save-reopen`、`WINFILES/departure-discards-only-unsaved-draft` |
| W04 | Windows WebView2 沉浸阅读 | 在同一原生进程内依次以 1280 和 390px 点按、滚轮、Home/End、Tab、搜索、双击选字、看图和返回正文 | 两栏同步显隐，原段落偏差至多 1px。图片焦点、输入值和切篇归属正确 | 分宽度保存 EXE 摘要、两态截图和四项结果 | `WINREADER/controls-tap-{readerWidth}`、`WINREADER/controls-scroll-{readerWidth}`、`WINREADER/controls-focus-{readerWidth}`、`WINREADER/controls-content-{readerWidth}` |
| B04 | Android 系统输入法 | 点开搜索，系统键入文本后按一次 Android 返回 | 输入法出现并先关闭，搜索页与输入仍在，不出现首页退出提示 | 对照返回前后的系统输入法状态、首页、输入原文和退出提示数 | `INPUT/system-keyboard-back-keeps-search` |
| B05 | Android 正文长按、复制与粘贴 | 在长文中长按单词，从系统浮动菜单复制，返回列表在搜索框粘贴 | 长按产生文字选择；系统菜单提供复制；粘贴内容与刚选的文字完全相同 | 清空筛选后等搜索框回焦、列表选项关闭。系统明确报告空根节点时最多取三份新快照，每次核对原进程与前台。保留取样顺序，不能重放输入或沿用旧树。ADB 实际长按、复制、粘贴各一次，核对系统菜单、实际选区和粘贴值 | `INPUT/long-press-copy-and-paste` |
| B06 | Android 系统字号与操作区 | 在文章列表把系统文字调到 200%，保留当前页面，进入正文并切换收藏 | 同一 Activity 和 WebView 保持响应，列表字形变大；四个阅读操作均在屏内、点击区至少 44px，切换收藏有反馈 | 核对进程、字号、字形高度、四项名称和命中。对照收藏的外观状态、按下状态与返回列表后同一 ID 的状态和名称，结束恢复设置 | `INPUT/system-font-scale-and-action-hit-test` |
| B07 | Android 系统文件选择、失败重试与持久化 | 用 DocumentsUI 取消、选择有效 CSS、读错误文件及边界大小文件；离页、重开、保存 | 取消/失败保留草稿和预览；成功先预览，迟到读取无法覆盖新编辑，保存后重进一致 | 十一个选择请求按顺序各打开一次面板。先用系统点按预览当前 CSS，确认预览值为 19。同页延迟读取时额外点一次导入，必须收到忙碌提示并留在原页，放行后首次文件应进入草稿、预览更新为 37，资料库不变。核对应用和 WebView 已回到前台、预览和导入按钮可命中、每次点按各有一个成功回执，分开记录可信点击与 DocumentsUI 取得前台的时刻。缺失、重复或错序均失败。使用真实 ContentResolver、测试文档提供器与独立 SQLite 核对每条状态。显式保存由系统无障碍树取按钮位置，实际触摸必须送达；同时记录可见系统栏边界、成功提示和独立读库值 | `ANDROIDFILES/system-picker-cancel-preserves-draft-preview-and-storage`、`ANDROIDFILES/utf8-bom-crlf-import-previews-exact-text-without-saving`、`ANDROIDFILES/invalid-utf8-keeps-current-draft-preview-and-storage`、`ANDROIDFILES/oversize-keeps-current-draft-preview-and-storage`、`ANDROIDFILES/invalid-css-keeps-current-draft-preview-and-storage`、`ANDROIDFILES/read-failure-keeps-current-draft-preview-and-storage`、`ANDROIDFILES/exact-65536-byte-file-is-admitted`、`ANDROIDFILES/duplicate-import-keeps-first-selection`、`ANDROIDFILES/later-edit-rejects-delayed-file-and-feedback`、`ANDROIDFILES/page-disposal-releases-waiter-and-old-provider-cannot-revive`、`ANDROIDFILES/explicit-save-persists-only-current-import-and-reopens` |
| B08 | Android WebView 沉浸阅读 | 在安装的测试 APK 内用触摸点按和纵向滑动，翻到两端、Tab 唤回、在非空和空搜索中分别按 Esc 关闭搜索后轻点一次正文，中间单击正文唤回两栏、看图并返回，最后切换文章 | 两栏同步显隐，正文偏差至多 1px。焦点可见，图层和输入不会误触收栏 | 从底部按一次 PageUp，确认两栏收起并收到正文向上移动后的文档 scrollend，记录起止偏移，再按一次 Home。未到顶部或缺少结束事件均失败，不补按。保留视口、APK 摘要、两态系统截图及回焦、触点、点击和显隐事件。Android 通过 ADB 采集 PNG，截图前后检查前台进程、原 WebView 与工具栏状态，断连或缺图即失败。收栏后仍可按名称找到已读、收藏和按下状态 | `ANDROIDREADER/controls-tap-@width`、`ANDROIDREADER/controls-scroll-@width`、`ANDROIDREADER/controls-focus-@width`、`ANDROIDREADER/controls-search-tap-@width`、`ANDROIDREADER/controls-content-@width` |
| B09 | Android 首页的第一次返回、超时与恢复前台 | 首次按系统返回，等满 5 秒后再次按；提示期间按系统 Home 键，回到原任务后再按一次 | 首页和最近任务保留，提示逐字显示“再按一次返回键退出”。超时或恢复前台后，从第一次提示重新开始；旧计时器不会提前清除新提示 | 同时核对提示可见时长、原任务 ID；Release 另从首次按键前后的系统截图检查文案确实出现，保留图片与识别文本 | `ANDROIDHOME/home-hint-expires-and-rearms`、`ANDROIDHOME/home-resume-cancels-exit-and-old-timeout`、`ANDROIDREL/release-first-back-shows-exit-hint` |
| B10 | Android 确认退出并重开 | 改变一篇文章的收藏状态，在首页按返回，提示显示后于 5 秒内再按一次，再从启动器打开 | 系统切换到其他前台，原 Activity 结束，最近任务卡片消失，原进程正常退出。重开显示首页，收藏状态仍是刚保存的值，退出提示已清除 | 比对退出前后的 Activity 栈和最近任务，以及新旧任务 ID、同一文章 ID 和收藏值。正式包名的 R8 Release APK 单独验证退出 | `ANDROIDHOME/home-confirmed-back-removes-activity-and-recents`、`ANDROIDHOME/launcher-opens-new-task-with-saved-article`、`ANDROIDREL/release-confirmed-exit-removes-task` |
| B11 | Android 首页快速连按两次返回 | 在新启动的首页用一条 ADB 命令发送两次独立的系统返回；两次按键之间没有等待或 UI 查询 | 两次输入足以退出，系统栈与最近任务都找不到该任务，重开的进程正常退出 | 在可调试测试包和 R8 Release APK 中各执行一次。Release 还须从启动器取得新任务 ID 并读到首页 | `ANDROIDHOME/home-two-immediate-system-backs-remove-new-task`、`ANDROIDREL/release-relaunch-and-immediate-double-back` |
| G01 | Linux 键盘、目录、来源、正文和原文 | 720px 原生窗口中用键盘打开目录和来源；Esc 返回。Page Down/Up 滚动长列表后打开同一文章，打开原文并返回 | AT-SPI 暴露具名对话框；关闭后回到入口；系统获得当前文章的完整 URL | 在独立 X11 / D-Bus 会话观察窗口、焦点与系统 URI 处理器；重返列表看到同一文章 | `GTK/keyboard-overlays-reader-and-original` |
| G02 | Linux 桌面文件面板 | 在自定义 CSS 快速键入一段带空格的草稿，打开系统文件面板，先取消后选文件，再保存 | 取消显示提示并逐字保留草稿；选中后显示文件内容及已载入预览提示；显式保存显示成功 | AT-SPI 识别实际文件面板；取消及预览保持 SQLite 原值，确认后只改 CSS | `GTK/system-file-cancel-import-save` |
| H01 | macOS VoiceOver 实听 | 开启 VoiceOver，仅用 VO 键浏览来源筛选、已选数、目录和设置数值错误 | 听到控件名、选择数、对话框名、错误与字段；关闭目录后续读触发按钮 | 记录系统/VoiceOver 版本、键序、实际播报及录音时间点 | 实机专项 |
| H02 | Windows NVDA 实听 | 使用 Tab/Shift+Tab、Space 操作选择/半选、无效数值、来源和目录；从浏览模式转焦点模式再返回 | 听到已选/半选、错误所属字段和模态边界；后台条目不混入，返回后能继续操作 | 记录 Windows、WebView2、NVDA 版本以及 Speech Viewer 顺序，标注重复/漏读 | 实机专项 |
| H03 | Android TalkBack 实听、触摸探索 | 单指滑动浏览目录、双击来源筛选、修正设置错误；系统返回关层 | 语音和触摸焦点落在同一控件；报出选择与错误；关闭后读回触发处 | 记录设备、Android、TalkBack、输入法及逐步播报；截图配录音时间点 | 实机专项 |
| H04 | Linux Orca 实听 | 用 Orca 浏览与焦点模式走过来源、目录、字段错误和系统文件取消 | 听到弹层名称、回焦位置、错误描述与取消反馈 | 记录发行版、桌面会话、WebKitGTK、Orca 和语音输出 | 实机专项 |
| H05 | 真机边缘手势与物理安全区 | 刘海/手势导航真机上竖横屏各滚到文末，开启系统大字，触摸四个阅读操作并做边缘返回 | 操作标签和焦点可见，手指能触达；系统返回先关当前层，一次手势仅生效一次 | 留存设备型号、导航方式、方向、字体档位、屏幕录像和实际触摸反馈 | 实机专项 |
| H06 | 实体键盘、候选词与第三方输入法 | 用硬件键盘和实际中文输入法在搜索/编辑中组合、选词、取消，随后退出输入并用阅读快捷键 | 组合期间不切篇、不提前提交；确认后文本和结果相符，离开输入后快捷键恢复 | 记录键盘布局、输入法和版本、候选窗口及按键序列，逐步记录屏幕反馈 | 实机专项 |

## 错误反馈的反例

这两个负向对照执行与 X05 完全相同的 OPML 流程。隔离夹具每次只改变一个可观察结果；验收必须在指定断言报错，然后独立读取服务器，确认改变确实发生。每次工作区运行保留 `feedback_oracles/controls.json`。[反例脚本](../../scripts/browser/feedback_oracles.browser.cjs)

| 实际写入 | 界面回执 | 必须拦下的错误 |
| --- | --- | --- |
| 已新增 1 个来源 | 把 OPML 成功回执替换为“配置包已导入” | 用户看到了错误操作名称；X05 的状态栏断言必须失败，同时服务器能读到新来源。 |
| 新来源未写入 | 正常显示“OPML 已导入” | X05 的重载后订阅数断言必须失败；独立读数确认没有新来源。 |

## 离线复核与反例

- Windows 返回和阅读套件逐次读取 WebView 的实际宽度，必须覆盖 1280 与 390。文件面板不受这两档宽度约束。Windows 各套件必须使用同一 EXE，Android 隔离包也只允许一个安装包摘要，正式包的摘要须与之不同。报告标注同一源码 SHA 仍须比较二进制摘要。
- W02 在调试构建上检查 `processes/reader/app.log` 并记录日志摘要。阅读页标记回执若出现 Dioxus `__copy_value_hoisted` 警告，即使界面断言通过也判该项无效。日志缺失、为空或仅有空白均无法核验。其余页面的日志与 W04 手势断言分开处理。
- W03 只操作候选进程的前台文件面板。核对焦点属于该面板的原生文件名框（`Edit`，控件 ID `1148`），记录控件身份和输入语言。部分系统将该控件报告为 UI Automation 的 `Pane`。直接写入 Unicode 路径，按 Enter 前逐字比对完整读数，保留预期与实测值。失焦、控件不符或多出一个字符都应停止。不逐键模拟路径，不改全局输入法或剪贴板。复测中英文布局时分别记录实测语言，不能从布局推断候选窗或组词状态。人工输入另见 H06。
- [macOS 离线核对](../../scripts/macos_ui_evidence.py)读取本次报告绑定的 AX 文件。P04 将 SQLite 的自定义 CSS 和其余设置分开计算摘要，保留进入前、预览、保存和重进四次读数。用本次源码的预设文件重算预期 CSS。启动失败保留进程退出信息及 `app.log`，未进入的流程记作 `missing`。
- 先看 `workflows` 中每条流程的判定。单条记录声称通过却缺少对应读数时，该条记作 `invalid`，具体差异在 `sources.<代号>.evidenceErrors`。同一套件内其余可独立核对的操作保留各自结论。整套执行中止、构建身份错误仍按整份报告处理。历史证据使用原提交的判定器。
- E01 的离页停止轮询另有原生 Rust 对照。用 `cargo test --locked -p rssr-infra --lib http_backend::tests::` 运行，确认日志中实际出现 `a_wait_given_up_between_polls_polls_no_more`。相同的等待在取消后不再发请求，未取消时继续轮询。此项与 E01 的正式浏览器验证分开，不另计一条 UI 流程。

## 同一候选的跨平台复核

首轮产物沿用原名。同一 CI 运行内重跑时，五端回执包和总表追加 `-attempt-N`，其中 N 是 GitHub 的运行轮次。例如首次 Android 验收上传 `ci-native-android`，第 2 轮重跑上传 `ci-native-android-attempt-2`。汇总按平台取数字轮次最大的目录，核对回执的 `ci.attempt`，未重跑的平台保留自己的原轮次。保留所有轮次，不按产物 ID 大小、下载顺序或通过与否挑选。最新轮缺失回执、轮次错配或判定失败均不能回退到旧结果。早期同名的重跑包需用上传任务日志中的实际产物 ID 对照回执和摘要，分别留存。

CI 末尾重新下载各宿主的原始文件和逐项判定，运行[汇总脚本](../../scripts/summarize_ui_matrix.py)。在 `lint-and-test` 的摘要查看各宿主通过数，在 `ci-matrix` 的 `ci-matrix.json` 查看具体断言、各平台回执摘要与差异。每个平台只贡献归属自己的编号。CI 检查运行编号及完整合并候选 SHA。另一轮 CI、错平台、伪造人工通过、重复计入其他平台均不能补齐本轮。原始文件被改动时，依赖该来源的行会列入 `differences`，重算值见 `replayedStatus`。

从同一次 CI 下载 `ci-ui-workflow-results` 和 `ci-native-{windows,linux,android,macos}`，分别解压至同名子目录。Web 包已含复核所需原始 JSON。使用该次检出的代码和完整 SHA，保留产物的目录结构。CI 范围暂列出另跑的 P01 和六项实机检查。要核对全部自动化，传入同一 SHA 的 Pages 产物中放有 `result.json` 的运行目录。

```bash
python3 scripts/summarize_ui_matrix.py --ci --commit "$SHA" --evidence "$ARTIFACTS" --output "$ARTIFACTS/ci.json"
python3 scripts/summarize_ui_matrix.py --pages "$PAGES_RUN" --commit "$SHA" --evidence "$ARTIFACTS" --output "$ARTIFACTS/full.json"
```

macOS 使用 `agent-desktop` 1.4.1。P03 检查弹层消失且目录入口取回焦点。P04 要求预览前与重进后开关的角色、名称、值和选中态相符。每一步有独立的 AX 快照编号，重复使用旧快照即使重写摘要也会被拒绝。任一宿主同时提供 `pass` 和 `status` 时两者必须一致。实机签收另记，AX 与进程日志不能证明真实语音播报。

### A02 阅读页导航几何

手机布局下，展开的顶栏与视口上沿、左右边缘贴合。手动收起导航后，箭头的 44 × 44 CSS px 触控区与文章标题区域的左边缘对齐。窄屏正文保留内边距，因此两个状态分开测量。桌面仍同时要求与展开栏左缘对齐。默认主题与 Amethyst 均检查搜索保留、焦点、展开和横向溢出。

## Android 失败定位与离线复核

已安装的真机空库隔离包可按[复用验证](android-installed-relaunch.md)再次冷启、确认退出和重开。此路径不初始化设备，结果与全新安装、模拟器矩阵及 H01–H06 分开。

### 模拟器首次启动和系统 Home

只在新建的隔离 AVD 上运行[启动脚本](../../scripts/native_ui/run_android_emulator.sh)。`sys.boot_completed=1`、启动动画结束后，系统仍可能在首次配置时把 `user_setup_complete` 改回 `0`。此时返回键提示可以出现，系统 Home 却不离开当前应用。两者要分开判断。

安装前核对模拟器身份和用户，等待系统桌面实际取得焦点。检查 `device_provisioned` 和 `user_setup_complete` 均为 `1`。若首次配置覆盖了这两个值，只在该临时 AVD 内重设并再次读回。超时保留桌面、焦点和实读值，停止安装。真机流程不执行这一步。验收 B09–B11 仍需观测按系统 Home 后的前后台变化、任务号、返回提示与退出结果，不在用例中代按或重复发送。

### Android 冷启动的焦点与初始化重叠

在空的专用模拟器中，使用与 Android 验收相同的 SDK、dx、Node 和 Playwright 环境。先将待验改动提交到本地，使用新的输出目录。下面的命令导出当前 HEAD，在副本中构建独立包 `io.github.develata.rssreader.startupoverlap`。原检出和正常 APK 均不注入等待。

```bash
python3 scripts/native_ui/android_startup_overlap.py --serial "$EMULATOR_SERIAL" \
  --target aarch64-linux-android --output target/android-startup-overlap
```

测试只在每个进程首次收到 Resumed 时暂停 Tao 线程。窗口焦点与 WebView 初始化各自投递后，分别通知该线程继续。每个信号最多等待 10 秒，未收到记为失败。分别核对首启和确认退出后冷启的 PID、任务、`overlap.json` 和原始 XML。两次都须在等待结束前收到焦点和唯一的初始化投递标记，显示完整空库首页，再通过返回键正常退出。未覆盖重叠、重复初始化、未就绪或进程异常均失败。脚本只卸载此次安装的独立包，保留构建副本及材料。此项单独统计，B09–B11 仍用无延迟的候选包验证。

若 WebView 已有标题且内容高度为零，依次检查该 PID 的首次构建、开库开始和成功日志。Android [ALooper 说明](https://developer.android.com/ndk/reference/group/looper)指出就绪的文件描述符可能与唤醒同时出现。审查 Tao 升级时，复核其处理用户队列的时机，再决定是否保留获得焦点时的补唤醒。

### 系统资源变更与 Activity 生命周期

在专用的空 Android 模拟器内，先确认前台为本次安装的阅读器，记下包摘要、PID、Activity 和 WebView。保持同一页面，先做一次无变化对照，再启用、撤销系统自带的字体资源覆盖。每步都要求进程、前台和原页面仍在，编辑框里的未保存文本保留且可继续编辑。测试结束恢复原来的资源状态。此项单独记录，缺可切换的覆盖包时记为未执行。不得用重新拉起应用或补点代替连续性。

若前一项仍在搜索，先通过导航按钮收起搜索。输入报告的 `assetPaths` 记录原 Activity、三次资源序号和同一个输入框在两次切换前后的值。离线核验要求序号逐次变化、上一步的编辑值能连续读回，最后仍可输入。任何已记录的无效观测都使核验命令失败，独立诊断不增加矩阵行数，也不抵扣其他用例。

若进程消失，一起保存 Activity 重建原因、销毁顺序、系统退出记录及原生日志。对照 [Android 的 CONFIG_ASSETS_PATHS](https://developer.android.com/reference/android/content/pm/ActivityInfo#CONFIG_ASSETS_PATHS) 区分资源路径变化和字号变化。未到达正文的启动失败不计入 B08。打包仍使用 SDK 34，保留原有方向、屏幕、键盘和字号处理，仅为 MainActivity 补上资源路径变化。系统继续将配置传给宿主，WebView 沿用系统字号，其他 Activity 保持原策略。

- B04–B06 读取 `android/input/acceptance.json` 和同目录的 `selection.xml`。键盘关闭后搜索原文应保留。长按选中的文字应与系统粘贴后的值一致。字号 200% 下切换收藏，回列表核对同一篇文章。以上均在模拟器中完成，实体边缘和中文候选窗见 H05、H06。
- B07 以 `android/files/acceptance.json` 的 `pickerLaunches` 对照设备日志中的 `B07 DocumentsUI`。每次打开只触摸一次，分别记录可信点击和系统选择器进入前台的观测时间。两项均从发起触摸前计时，包含查询开销。若未打开，先查触摸送达、当前前台与焦点、草稿长度及保存区反馈。选择 65536 字节的边界文件后，检查草稿全文、原预览变量消失及原库未写入。同页重复场景单列 `duplicateImport`，在提供器挂起期间核对第二次可信点击、唯一 200 回执、前台和忙碌提示，放行后核对原文件内容、预览值、成功提示和独立读库。另一个延迟场景先确认编辑生效，再放行文件并复查。
- B08 在搜索框仍聚焦时将目标段落移到视口中间。按 Esc 收起搜索并把焦点交回搜索按钮，保留当前阅读位置。此后不再滚动定位或补点。自 Esc 至两栏隐藏后，逐个事件核对滚动位置与按键时相差至多 1 CSS px，防止回焦导致跳段后又被测试脚本复位。
- 搜索关闭与点按重叠时，另存焦点交还时刻及按下、抬起、click 时的搜索状态。这三处都已关闭、回焦完成且命中原段落，才可计作关闭后的点按。若按下后焦点才回到工具栏，保留焦点保护并单列事件顺序。用 `node --test scripts/browser/reader_tap_timing.test.cjs` 对照回焦先后，受控事件不计作设备实测。
- B08 的 `android/reader/acceptance.json` 中，`searchTap.nonempty.events` 和 `searchTap.events` 分别记录非空和空查询。核对两次为同一篇文章，Esc 时记录字符数，不保存输入内容。每组从按 Esc 前记录到两栏收起或断言超时。先看搜索是否关闭、焦点是否回到搜索按钮，再看目标段是否收到同一指针的按下、抬起和一次可信点击，最后检查 `data-reader-controls` 是否仅改变一次、原文和位置是否保留。记录同时保留事件时间与回调时间、选区、坐标和焦点可见性。按[阅读器实际规则](../../crates/rssr-app/src/pages/reader_page/webview/reading_controls.js)计算 `click.time - pointerdown.time`（来自 `event.timeStamp`），须在 0 至 450 毫秒内，含两端。两次回调的 `now` 差只记录监听器观察间隔。即使最终两栏收起，超时输入也不能证明轻点通过。若有异常，保留首份记录，并用同包同文段同输入顺序对照。对齐输入法时按 PID 取搜索框获焦至观察结束的记录，保留晚于点按的回调。出现 `pointercancel`、没有合成点击、回焦迟到、收起后又显示这几种情况时，保留各自的原始顺序。脚本不补点、不重试手势。设备日志同时打印以毫秒计的事件顺序、焦点和工具栏状态，便于与原始报告对照。隐藏后按角色和名称检查两项开关及其按下状态，播报仍由 H03 实听。
- B08 另核对按下、抬起与 click 的指针编号、事件时间顺序和命中。三次命中都要明确记录空覆盖层列表且不带修饰键。从正文按下到工具栏变化前，若搜索按钮又收到 focusin，监听器会取消这次轻点。即使最终隐藏，两种相互矛盾的记录也不能证明本次点按有效。连续移动超过 8 CSS px、上下文菜单或出现选区均会取消轻点。记录视口高度、覆盖层、命中元素和设备时钟 `wallMs`，按同一 PID 与 `processes/reader/ime.log` 的 ImeTracker 回调对齐。缺日志时将输入法时序记为未知，不能从视口变化推断物理键盘状态。浏览器另用受控事件重放 450 ms 边界、迟到的 click 与取消路径，单列规则结果，不计作 Android 操作。
- 在搜索表单的父元素上观察移除，记录首次观察到搜索层消失的 `search-removed` 回调。该时间表示观察时刻，按下时是否有遮挡仍以当次命中和覆盖层为准。点关闭图标后立刻触摸正文时，单列图标是否收到 click、搜索层何时消失和焦点归还的顺序。图标只有按下和抬起、搜索一直在场的样本保留作对照，不能计作搜索已关闭后的 B08。
- 软键盘出现时，[可视视口相对布局视口的偏移](https://developer.mozilla.org/en-US/docs/Web/API/VisualViewport/offsetTop)可能非零。Android WebView 通过 CDP 轻点正文时，在同一次页面取样中用布局坐标验证目标命中，减去当时的可视视口左、上偏移得到触摸坐标，以 CSS px 记录两套坐标和视口尺寸。中心已不可见时停止并保留现场，不能移到另一点或重试。触摸过程中若视口变化使 click 换段，即使工具栏隐藏也不通过。桌面鼠标沿用原坐标。
- Esc 只记录该键的按下和抬起，分别命名为 `escape` 和 `escape-up`。软键盘收起而页面只收到抬起时，若搜索仍在，不能判定为关闭后点按失败。分别保留系统按键、预先收键盘后按键与 CDP 送键的结果，不能将三种输入互相替代。
- 非空查询专项以当前阅读器搜索框收到可信、无修饰、非组合态 Esc 按下时的长度为准。只采集长度和事件类型，不保存搜索词。区分按键时已为空、随后输入事件清空、失焦时仍非空和缺证。准备时填过文字、重开时保留草稿均不能替代按键现场。按“首次观察到移除减去按钮回焦”的毫秒差记录先后，正值为先回焦。不能用其中一个信号代替另一个，也不要求宿主固定顺序。
- 输入框失焦与按钮回焦时同步读取按钮的 `aria-expanded` 和搜索层是否仍在，区分回焦时仍展开与已收起。不从 `change` 或清空事件推断草稿丢失。另在同一篇重开后、再次编辑前核对长度和与夹具相等的布尔值。
- 单列非空严格窗口时，须同时有非空按键证据、下述严格按下时序和完整轻点通过。只在按下时要求视口收缩和输入法尚未回报隐藏，抬起与 click 仍需完整命中原段。已收稳和按下早于移除观察的有效点按只作对照。缺失或矛盾的现场不得从分组名推断。该诊断不增加矩阵分数。
- 先回焦专项在可信、非空 Esc 后只认一次按钮回焦。回焦当时表单仍在且按钮展开，此后才观察到移除。移除时按钮仍聚焦，至按下前不得失焦、重开或再次移除。以按下的事件时间确认这两步已完成。完整点按必须在原段落通过。区分关闭后立即采点与视口首次恢复时才采点，两者均只采一次，不改瞄。另列按下时视口仍收缩、已恢复和输入法时序未知的结果，不能把系统尚未完成隐藏等同于视口仍收缩。视口变化通知可能晚于 click，应逐次核对按下、抬起和 click 回调采到的视口偏移、实际坐标和命中。
- 补查输入法收起期间的点按时，另记三组事实。第一组是搜索消失和按钮回焦的观察时刻，比较页面单调时钟上的 `pointerdown.time` 和回调 `now`，区分输入已发生但尚未送达的情形。第二组是按下、抬起和 click 各自的视口偏移、高度与命中，采点时仍有偏移不能替代按下时的观察。第三组是同包、同 PID、同一请求标识的 ImeTracker 隐藏请求与完成记录。只在设备时钟上比较，缺失、取消、重叠或时间次序有歧义时保持未知。视口恢复与系统回报隐藏可以相隔数百毫秒，不能据此断言某一帧键盘的实际位置。诊断不改变 B08 通过条件，不给关闭图标或准备未满足的样本补分。
- 在 Android 证据根目录，使用仓库内的 [android_search_timing.py](../../scripts/android_search_timing.py) 读取 `android/reader/acceptance.json`，参数 `--ime-log processes/reader/ime.log`。报告分别给出按下时的窗口和完整轻点判定。事件发生时的设备时间按回调的 `wallMs` 扣除同一事件的派发延迟估计。只有搜索移除、按钮回焦均已在按下事件前观察到，按下命中原段、无覆盖且视口仍收缩，事件与回调均落在可配对的隐藏请求内，才单列为严格窗口样本。即使如此，抬起或点击换段仍须拒绝。
- B05 只在明确的 ADB offline 时有限重读输入法状态。退出码 1 或 255 且无错误输出、无信号时须由同一设备的 `get-state` 确认离线，丢弃失败输出。重读前校验原 PID、前台和 WebView 焦点，禁止重放输入。B07 两次首页离页分别记录窗口、单次系统点按、可信 click、Dioxus 回执和列表到达，任一步失败不得补点。B08 手机宽度核对两栏贴边和收起后轻点同时唤起，轻微手抖与真实滚动分开判定。
- Android 自动化轻点在同一个 CDP 会话内依次发送按下和抬起，再等两份回执，避免驱动把等待回执的时间加到按压时长。拖动仍逐步发送。B08 的 `searchTap.dispatch` 另记驱动侧两条指令的发送和回执时间（Node 单调时钟，毫秒）。只在同一时钟内相减，轻点判定仍使用页面事件时间，超时保留原始失败，不补点。
- B09–B11 的[离线核对](../../scripts/android_ui_evidence.py)逐项读取首页报告中的提示实文与时长、变更前后的收藏、重开后同一文章的收藏，以及两种包的前台、Activity 和最近任务。Release 还保留启动、恢复、重开的三个系统窗口 XML，核对正式包名、首页与旧提示消失。两包各自独立保存首次返回前的任务 ID。B09 另核对两次回前台后任务不变、残留提示为零。B10 核对恢复或确认退出前的任务，B11 要从重开后的新任务发起。首按前后的 PNG、OCR 和三个 XML 都计算摘要，按检查名写入 `observations`。缺失、失败、跳过、证据矛盾按实际依赖归属。共用的任务或整套构建身份有误时，依赖它的各项仍不能通过。缺少新字段的历史构建使用原提交上的判定器复查。
- B09–B11 不可调试包的首次启动、从 Home 恢复与退出后重开各只发一次启动意图。保留系统启动结果、首次和末次层级、每次读取时刻、本包节点数、WebView、首页与旧提示状态。仅同一 PID、窗口回到本包且本包出现“文章”并无旧提示时才进入按键步骤。45 秒的首页观察期只复查层级。UIAutomator 明确报告根节点为空时记录为缺树，不能读取旧文件、当作就绪或吞掉设备断连错误。前台丢失、换进程或持续未就绪时保留原始失败，在卸载前尽量保存任务、渲染进程、该 PID 的日志和退出信息。仅在仍由原进程持有前台时留存画面。没有按返回键的启动不能算退出样本。
- 首次读到未就绪的层级时，尽量在原进程仍占前台时另存一帧和采集时刻。截图可能晚于层级，不能据图重写该次采样。零面积的“文章”节点不能证明首页可见。重判时把三次启动的 PID、末次就绪采样和对应 XML 分别核对，拒绝仅有旧层级、进程被替换或启动失败却声称退出成功的记录。若任务未如期消失，也要先保存原进程的退出和崩溃记录，保留任务失败原因。
- 全新安装首启与已有安装的进程冷启分开。用空的测试环境或从未安装的独立测试包名，安装前核对包含保留数据项的包列表。已有同名记录时停止，不覆盖或清库。安装后核对 APK 摘要、不可调试标志和当前用户未启动标志，首次只发一条启动意图，核对冷启动、原 PID 与已启动标志。若不能确认，单列首启未证实。恢复前台和重开沿用原判据。
- 首启另在首份层级之前采集一帧，记录实际采集起止时刻。截图前后核对包、前台和 PID，画面未就绪或取帧失败不得引发重新启动。保留每次层级的采集区间，区分采集结束时刻与页面完成绘制时刻。可见首页和系统层级分别记录。
- 首页未就绪时，若本包的 WebView 层级没有 `main` 标识，只出现一个无标识、无文字且高度为零的 TextView，另存第一次出现时的 XML、样本序号和边界。它不能证明该节点是正文，也不能单凭它推断白屏。对照同一进程的系统帧。超时仍记失败，不重启补过。
- 空库首启时，“正在准备你的阅读入口…”也会显示“文章”。等待本包内有面积的标题和完整空订阅提示，不把准备态当成就绪。按返回前的系统截图单独核对。OCR 反复读到标题、读不到空库提示时保留原图并检查重影。记录模拟器实际 GLES 后端，必要时以同一 APK、系统和 WebView 换后端复验。首启画面专项单列，B09 的返回提示断言不证明整页正确。
- 汇总时直接查看 `hosts.android.firstInstallScreen` 和平台表下的首启 OCR 说明。仅在 B09 复核通过、回执与原始文件一致且有全新安装证据时列出。首按前识别到单个标题和空库提示记作 `empty-library`，多次读到标题记作 `repeated-title`，其余为 `unconfirmed`。无记录时保持缺证。此项不增加流程数，不计入人工验收。出现重复时保留设备、实际渲染后端和原始回执，单独排查。
- B10、B11 在 API 35 分别检查隔离包与不可调试包的退出进程。退出前记下前台任务和应用 PID。任务消失后，在重开或卸载前采集同一包的启动、任务结束、进程死亡事件、对应 PID 的 crash 缓冲与系统 [ApplicationExitInfo](https://developer.android.com/reference/android/app/ApplicationExitInfo)。系统记录须与本次主进程、任务和按键顺序一致，退出原因为 `EXIT_SELF` 且状态为 0。即使退出码为 0，出现 FORTIFY、致命信号、应用崩溃或 ANR 也不通过。其他进程、旧任务和 WebView 子进程的记录不得替代本次证据。B11 两次返回之间不插入查询。这里检查当前宿主已有的退出路径，不要求按 Home 或切换应用时结束进程。
- 用 `node --test scripts/browser/android_task_state.test.cjs` 复核采集过程。任务先消失时，须等本次 PID 的退出记录，保留由 system_server 报告的崩溃以及应用进程的原生错误。上一次运行或另一包的记录单独排除。受控回放不计入设备验收。
- 首次未就绪的层级可能只有外壳。如果之后首次出现零面积的 `main`，也保留该次 XML 和相邻截图及采集时刻，核对原 PID 与前台。相邻截图不得替代当次层级。退出时若应用报告致命信号，另查系统崩溃记录。写出堆栈的进程可能与应用 PID 不同，按故障进程、线程、包名和信号关联，只保留匹配的信号和首帧。缺失堆栈不能抹去原始故障。
- 末次采样与本包 XML 的 `main` 边界应一致。若系统明确给出空区域，即使另有“文章”文字也继续等待。缺少该节点时沿用可见标题检查。原生信号有记录或触发过故障堆栈采集时，不能仅用空的 crash 字段证明正常退出。
- B10 隔离包确认退出后，先等系统窗口取得输入焦点，启动器意图只发一次。在 `B10 launcher` 日志和首页报告的 `launcher` 中查看新进程号、查询次数及耗时。只在 `pidof` 返回 1 且标准输出与错误都为空时限时复查，不重发启动。首页就绪后再次核对进程仍存在，独立检查新任务、同一文章和收藏状态。持续无进程或未到达首页均记为 B10 重开失败，未做的 B11 保持缺证。
- 下载同一次 `ci-native-android` 并解压到 `$RUN`，从该次记录取得完整合并候选 SHA。用相应源码运行 `python3 scripts/check_ui_feedback_matrix.py --profile android --commit "$SHA" --evidence "$RUN" --output "$RUN/recheck.json"`。失败时先查 `sources` 的原因及对应原始报告，保留首次失败和重跑两份记录。

## 原生 CI 与实机留证

Windows、Android、Linux 使用各自的原生窗口和隔离资料库。Windows 与 Linux 在不同 runner 同时构建；Linux 复用原有应用检查任务。Android 复用打包任务产出的 ARM64 库和 Web 任务产出的造库工具，测试 APK 与常规 APK 的 `libmain.so` 须逐字节相同。各套件共用一个模拟器。可调试测试包装一次，各套件独立造库；原生返回另安装一次不可调试的 Release APK。两个包名分开，只在空闲测试设备上安装和卸载。相同宽度的返回与图片场景只执行一次。一个系统会话内的按键、剪贴板和前台窗口由一个流程独占。每个手工项 H01–H06 单独记录候选提交、设备/系统/辅助技术版本、操作、实听或触摸结果、证据位置和通过/失败/未执行。自动化结果与手工状态独立计数。

实机使用同一套隔离资料库，至少两个来源、三篇未读文章。取中间一篇含插图和文末链接的长文，便于双向切篇。录制前记下完整源码 SHA、系统和辅助技术版本、主题与字号。每一步记录实际听到的文字或触到的控件；任何一步与预期不符，该项记为失败，并标出最早出现差异的一步。

| 项目 | 操作与可观察反馈 | 已由自动化检查的部分 | 随结果留存 |
| --- | --- | --- | --- |
| H01 · VoiceOver | ① 打开来源，逐项选两个来源，应读出名称、选中态与数量。② 打开目录并在首尾导航，再按 Esc，应听到对话框名并回读目录入口。③ 清空刷新间隔，读回字段时应听到错误；改为有效值后再次读回，旧错误消失。 | L01 核对来源计数，D01 与 P03 核对目录模态及返回入口，S02 核对字段与错误说明。 | macOS、VoiceOver 语言、键序和关键播报时间点。 |
| H02 · NVDA | ① Tab、Shift+Tab 和空格选中一行，回全选框听半选。② 切换浏览和焦点模式，在来源和窄屏目录各走过首尾，听名称、不越出弹层，Esc 后回入口。③ 清空刷新间隔听字段和错误，修正后旧错误消失。 | L04 检查半选，L01 和 D01 检查弹层和回焦，S02 检查错误关联，W01 在 WebView2 操作弹层。 | Windows、WebView2、NVDA 版本以及 Speech Viewer 顺序。 |
| H03 · TalkBack | ① 单指左右滑动、双击开目录，听名称，系统返回回读入口。② 双击选来源并返回，听选择和新摘要，触摸焦点与播报一致。③ 清空刷新间隔听错误，修正后听新值。④ 完成下方共用阅读步骤。⑤ 在干净首页返回一次，须听到“再按一次返回键退出”。5 秒内再返回，最近任务无阅读器，启动器重开回首页、无旧提示、收藏保留。 | B01 检查系统返回优先级，B05 使用系统触控菜单，L01 和 S02 分别检查来源摘要及数值错误。B09–B10 核对提示文字和最近任务。 | 机型、Android、TalkBack 和输入法版本，触摸焦点截图与录音时间点。 |
| H04 · Orca | ① 用 Tab 打开来源，切换阅读和焦点模式，应能听清来源名与选中态。② 在设置输入无效值后修正，应先有字段说明，修正后错误消失。③ 在目录听名称并按 Esc，应继续从入口操作。④ 取消系统主题文件选择，听取消反馈，确认原草稿保留。 | G01 在 WebKitGTK 的 AT-SPI 树与实际窗口检查目录名、返回焦点和键盘操作，S02 验证字段错误。 | Linux 发行版、桌面、WebKitGTK、Orca、语音输出与键序。 |
| H05 · 实体屏幕边缘 | ① 用有挖孔或手势条的手机，关闭读屏，开启手势导航与系统最大字号。② 竖、横屏各从长文中段滑向两端，聚焦文末链接，单手点上一未读、已读、收藏、下一未读，逐次核对目标、文字、焦点与安全区。③ 打开大图，边缘返回一次，只关图并留在原段。④ 干净首页边缘返回，看到“再按一次返回键退出”，5 秒内再划一次。最近任务无卡片，启动器重开回首页、无旧提示、收藏保留。 | B06 验证系统大字下四项操作的触达，B07 在 API 35 检查系统栏及真实点按，B01 验证返回只关当前层，B11 在系统按键层验证快速双返。 | 机型、系统、方向、字体档位、导航方式，以及能看清手指落点的录像。 |
| H06 · 中文输入法与实体键盘 | ① 在搜索输入拼音，候选窗内用左右键与 Esc，应只编辑或取消组词，文章和查询保持原状。② 重输后选择候选并提交，应得到完整汉字和对应结果。③ 在订阅编辑框重复，随后关闭编辑并在阅读页按 J，应只切到下一篇。 | B04 通过 Android 输入法输入并收起键盘，W02 和 B03 检查编辑或组词时的快捷键保护。 | 键盘布局、输入法及版本、组合串、按键序列与候选窗口录像。 |

H01–H04 在对应读屏器中还需执行一次沉浸阅读。轻点收起两栏，从正文顺序浏览到「已读」和「收藏」，应听到名称与按下状态。激活一次应只切换一次，再找到原段落时应能继续朗读。H05 记录实际光线下的可读性和手指落点。测试完恢复原来的系统字号、导航及辅助功能设置。

### 实机签收单

先用同一部手机依次完成 H03、H05，再按设备分组完成其余四项。下表复制到候选记录，每项单独一行。共用的完整候选 SHA、机型和系统可在表头另记，换版另填。每项判定填通过、失败或未执行。报告自动化与实机两组分数时分别列出未执行项。

| 项目 | SHA、设备与系统 | 辅助技术或输入法、版本 | 操作顺序、实听实触与终态 | 证据与时间点 | 首处差异 | 判定 |
| --- | --- | --- | --- | --- | --- | --- |
| H03 · TalkBack | | | | | | 未执行 |
| H05 · 手势与安全区 | | | | | | 未执行 |
| H01 · VoiceOver | | | | | | 未执行 |
| H06 · 实体键盘与中文输入 | | | | | | 未执行 |
| H02 · NVDA | | | | | | 未执行 |
| H04 · Orca | | | | | | 未执行 |

## 环境与判定

| 分组 | 必跑组合与边界 | 通过条件 |
| --- | --- | --- |
| 列表几何与主题 | 默认、Amethyst Glass 各自浅/深 × 320/480/720/1000/1001/1440px × 根字号 100%/200%，合计 48 格；开启减少动态效果 | 根文档无横向溢出；手机计数完整、分组与命令无重叠；行内已读和收藏水平排列，各至少 44 × 44 CSS px；每种配色分别采样勾、半选横线和输入边线，合成后均 ≥3:1 |
| 阅读与模态 | 长正文按 320/480/720/1000/1440px × 两档字号；目录测试覆盖断点两侧、Esc/遮罩/按钮、正反 Tab、背景焦点隔离；来源与编辑另测输入法组合 | 阅读四项操作均可达；上下栏收起后正文位置稳定，文末聚焦链接能被屏幕命中。弹层打开、关闭、缩放都能找到合适的下一个焦点 |
| 失败与竞争 | 长任务启用 `--long`。每类写入检查成功、已知失败、迟到、结果未知的适用路径；两个会话各自读回；检查预期的错误与意外控制台异常 | 除业务结果外必须记录回执归属、可见提示、禁用/恢复、草稿与重试；自动重发数量必须为零。每个场景的预期请求错误仅在该场景内豁免 |
| 宿主与感知 | 服务器用正式 wasm；Pages 用独立构建；原生用实际二进制和隔离库。实测 VoiceOver/NVDA/TalkBack、系统 200% 文字与浏览器根字号模拟分开记录 | 无障碍树可验证名称、模态、状态和描述；朗读顺序、触屏手势、系统文件选择、物理安全区及软键盘遮挡按平台提交实机证据。未执行的单元格记录“未验” |
