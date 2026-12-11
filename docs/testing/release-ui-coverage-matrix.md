# 用户流程与反馈验收矩阵

每条用例从用户能执行的操作开始，检查界面上可见或可访问的反馈，再检查重进页面、重载或另一个会话实际能读到的结果。生产入口为 Dioxus 页面、同源 rssr-web 和 SQLite。表中的编号用于定位失败；本次运行的版本、环境、结果与未验项见[交接记录](../handoffs/2026-12-11-ui-feedback.md)。

## 运行与留证

从仓库根目录构建同一提交的页面、服务和造库工具。新终端若未设置 `PUBLIC_DIR`、`RSSR_WEB_BIN`、`RSSR_FIXTURE_BIN`，工作区套件读取下列默认产物。Playwright 和 Chrome 使用 CI 的版本设置。`ARTIFACT_DIR` 应指向本次任务的独立目录，`RSSR_WORKSPACE_PORT` 可为并发的独立夹具指定不同端口。

```bash
dx build --platform web --package rssr-app --release --locked --debug-symbols false
cargo build --locked -p rssr-web --bin rssr-web -p rssr-infra --example browser_fixture_library
python3 scripts/check_ui_feedback_matrix.py
node scripts/browser/rssr_ui_feedback_acceptance.cjs
node scripts/browser/rssr_workspace_acceptance.cjs
node scripts/browser/rssr_native_preparation_acceptance.cjs
bash scripts/run_server_web_regression.sh --suite regression
bash scripts/run_server_web_regression.sh --suite regression --preset amethyst-glass
bash scripts/run_server_web_regression.sh --suite theme-matrix
bash scripts/run_server_web_regression.sh --suite feed-smoke
bash scripts/run_server_web_regression.sh --suite acceptance --long
```

`feedback.json` 逐格记录视口、字号、行高、命中区域和截图像素的对比度。服务器套件保存 `summary.md`、逐场景断言、截图及服务器日志，工作区其他套件保存各自的日志或 JSON。单独重放一条路径，例如 `node scripts/browser/rssr_ui_feedback_acceptance.cjs directory reader`。完整目录窗口、读写回执、Pages 和平台专项入口见下表及 [CI 工作流](../../.github/workflows/ci.yml)。

## 证据索引

最后一列用“套件/场景”指向可搜索的函数或用例名。矩阵检查会核对该名称确实存在，并检查当前源码中的公开操作、导航和字段是否已登记在流程中。行为通过与否以执行断言为准。

| 套件 | 执行文件 |
| --- | --- |
| `UI` | [界面反馈、重排、对比度、登录](../../scripts/browser/rssr_ui_feedback_acceptance.cjs) |
| `WEB` | [正式 Web 浏览器回归](../../scripts/browser/rssr_small_viewport_assertions.mjs) |
| `WS` | [文章、选择、订阅与设置工作区](../../scripts/browser/rssr_workspace_acceptance.cjs) |
| `LIFE` | [跨页面生命周期](../../scripts/browser/rssr_entries_lifecycle_acceptance.cjs) |
| `SOURCE` | [来源选择](../../scripts/browser/source_filter_contract.mjs) |
| `DIR` | [目录分组、跳转、跟随](../../scripts/browser/directory_contract.mjs) |
| `WINDOW` | [虚拟目录、重开与输入竞争](../../scripts/browser/rssr_directory_window_review.cjs) |
| `PAGE` | [页与目录身份](../../scripts/browser/rssr_directory_page_order_acceptance.cjs) |
| `PREF` | [设置、CSS 文件和本地 WebDAV 往返](../../scripts/browser/rssr_native_preparation_acceptance.cjs) |
| `HOST` | [阅读器图片、路由与返回](../../scripts/browser/reader_host_scenarios.cjs) |
| `KEY` | [阅读器键盘事件](../../scripts/browser/reader_shortcut_scenarios.cjs) |
| `WRITE` | [阅读标记写入与回执](../../scripts/browser/reader_write_scenarios.cjs) |
| `REC` | [阅读器恢复](../../scripts/browser/reader_recovery_scenarios.cjs) |
| `SERVER` | [任务、重试、登录失效与版本恢复](../../scripts/browser/rssr_server_acceptance.mjs) |
| `SYNC` | [自动同步跨设备与冲突](../../crates/rssr-infra/tests/test_library_remote_sync.rs) |
| `DEMO` | [Pages 实际演示包](../../scripts/browser/pages_smoke.mjs) |
| `BACK` | [真实宿主返回与未保存设置](../../scripts/browser/rssr_back_navigation_acceptance.cjs) |

## 用户流程

“入口”列记录稳定的 `data-action`、`data-nav`、`data-field` 值以及无选择器的原生操作。每行的准备条件、操作、反馈和最终状态都是验收的一部分。涉及两个页面的回执还要核对收到反馈的页面身份。

| 编号 | 入口 | 准备与操作 | 用户得到的反馈 | 状态、恢复与断言 | 自动化见证 |
| --- | --- | --- | --- | --- | --- |
| A01 | 登录、退出、返回阅读器 | 无 cookie 打开设置；输错密码，再用夹具账户登录；确认退出，再访问设置 | 错误栏可读，正确登录回到设置，退出后再次出现登录表单 | 错误凭据留在登录页；检查受保护的深链与新会话 | `UI/login`、`SERVER/proxy-origin-cookie-csrf` |
| A02 | `entries` `feeds` `settings` `activate-home` `toggle-nav` | 从不同页面点 R，折叠和展开主导航，再次点首页 R | 当前页标记可见，按钮名称随“首页/刷新”变化；刷新忙碌时有状态 | 从其他页面回首页只导航，再点才刷新；刷新中重复点击共用任务 | `WEB/checkNavCollapse`、`WEB/checkHomeRefreshAndGestures` |
| A03 | `toggle-search` `entry-search` | 展开搜索，输入标题、Enter、Esc；窄屏及输入法组合中重复 | 输入框获得焦点；查询结果、计数和空态随已提交内容变化，组合输入完整 | 重新进入和刷新回到当前有效查询；清除空态后焦点回可用控件 | `WS/queryStability`、`LIFE/searchRefreshReturn`、`WEB/checkNavCollapse` |
| A04 | `startup-view` `dismiss-startup-failure` `retry-settings-load` `retry-settings-reread` | 切换全部/上次订阅，保存后启动；让启动目标或设置读取失败，再恢复 | 正常时落到目标；失败时显示对应错误和可用的关闭/重读入口 | 核对落点与恢复后的真实设置；已有草稿保留 | `WEB/checkEntriesInitialization`、`SERVER/startup-target-fails`、`SERVER/settings-read-fails-at-start` |
| F01 | `feed-url-input` `add-feed` | 新库输入 RSS 地址按 Enter；慢响应时继续编辑，或粘贴另一地址 | 提交期间显示正在添加；成功提示首次刷新结果，列表出现实际来源 | 仅清空仍等于已提交值的输入；重复、无效和失败不吞草稿 | `WEB/checkFeedSmoke`、`WEB/checkReadingPreferencesAndFeedInput` |
| F02 | `select-feed-candidate` `cancel-feed-discovery` | 输入有两个候选的网站；取消，再提交并选另一项 | 可读候选标题和完整 URL、选择提示；取消后候选消失，选中后显示首次刷新回执 | 取消时订阅数不变且原输入保留；重载只有选定地址。发现期间离页收到重选提示 | `UI/discovery`、`SERVER/feed-discovery-after-reopening` |
| F03 | `edit-feed` `save-feed-edit` | 打开铅笔，改显示名称和地址；用冲突地址保存，再修正、取消或恢复原名 | 错误就近显示，草稿保留；成功关闭，条目显示新名称及完整 URL | 重开编辑核对实际值；已有文章、筛选范围及迟到保存按来源身份处理 | `WS/editing`、`WS/editEdges`、`WS/stalePageSaveAfterSourceEdit` |
| F04 | `refresh-all` `refresh-feed`、首页下拉 | 新增、零新增、失败或慢订阅；点单源、刷新全部，手机下拉跨过/未跨阈值 | 名称、进行中、部分失败/新增数和最终反馈在正确位置可见；下拉有阈值提示 | 单源范围、合并重复请求、离页后完成、重载后只读刷新 | `WEB/checkHomeRefreshAndGestures`、`WEB/checkReaderRefreshFeedback`、`SERVER/job-survives-page-switch` |
| F05 | `remove-feed` `cancel-remove-feed` | 列表中删除一个有文章的来源；先取消，再确认提交，在忙碌时重复触发 | 第一次展示具体来源、后果、确认和取消；取消后焦点回该行；提交后有等待状态 | 取消无删除；成功后来源及其文章消失；被移除来源的筛选范围有可解释空态 | `WS/editEdges`、`LIFE/removedSourceScope` |
| F06 | `feed-entries` `back` | 打开单个订阅，打开一篇再返回；从首页打开并比较 | 来源上下文、文章数量与导航名称随入口而变 | 同源前后篇与全局未读导航各自按当前上下文，返回保留会话位置 | `WEB/checkPrimaryWorkflow`、`WEB/checkReadingPosition` |
| L01 | `open-source-filter` `entry-source-filter` `apply-source-filter` | 搜索来源，逐项/全选/半选；清空、取消、Esc，再选一个并应用 | 空选择时应用禁用；关闭焦点回入口；按钮显示“全部来源”或“已选 N 个”，展开可读全名 | 取消保留文章勾选和原范围；应用后清选择、计数和每行来源正确 | `WS/sources`、`SOURCE/checkSourceFilterContracts` |
| L02 | 已读、未读、已收藏、未收藏、`clear-entry-filters` | 叠加状态与来源筛选，制造零结果，通过空态或列表选项清除 | 选中标线、按下语义与筛选摘要一致；空态说明原因；列表选项支持 Esc 和外部关闭 | 实际行标记匹配条件；清除后恢复结果并处理旧标签页范围 | `WS/queryStability`、`WS/clearFiltersFromStalePage`、`UI/directory` |
| L03 | `group-by-source` `group-by-time`、显示已归档 | 在两种分组间切换，开关归档可见性，重载 | 组名、数量、当前分组、隐藏归档数量说明与列表相符 | 保留已提交的工作区偏好；跨页更新不同字段不会相互覆盖 | `WS/preferenceOrdering`、`WS/twoPagesSaveDifferentFields`、`PAGE/page identity` |
| L04 | `select-entry` `select-current-page` `entry-page-next` `entry-page-previous` | 当前页选择零、一、全选；键盘空格切换，翻到末页再返回 | 选中数完整可读；全选状态分三态，批量入口可用性、页码及边界一致 | 翻页重置选择；来源与目录操作对选择有明确影响；读写时不会误作用到新一页 | `WS/selection`、`WS/responsive`、`WS/markingWhilePaging` |
| L05 | `mark-selected-read` `archive-selected` `mark-read` `toggle-starred` | 在过滤列表逐行/批量操作，按下后迟延、拒绝或导航，再从服务器重读 | 仅相应按钮忙碌；已读图形、收藏按下状态、行和回执一致；失败保留可重试状态 | 只写所选 ID，归档补齐页；原页已关闭时回执送全局，新页面不冒领 | `WS/pendingWrites`、`WS/articleWritesSurviveNavigation`、`WRITE/readerFlagWrites` |
| D01 | `open-directory` `close-directory` | 1000 与 320px 用 Enter 打开；正反向 Tab、尝试聚焦背景，分别用 Esc、收起或遮罩关闭；打开时扩到 1001px | 模态目录有名称、初始焦点和可循环的可用项；背景不接受焦点；关闭回入口，宽屏恢复侧栏 | 名称相同的目录只有一个在工作；收起或变更视口不清选择、上下文 | `UI/directory`、`WEB/checkShortDirectory` |
| D02 | `expand-directory-source` `collapse-directory-source`、来源/月/日/文章 | 展开、收起、手动滚目录，再滚正文和跨页跳转 | 当前层级、展开/收起和活动文章与正文位置相符；手动浏览不突然跳回 | 保持同页选择与手动位置，跨页回执按原上下文处理；新查询重建目录 | `DIR/checkDirectoryContracts`、`WS/selection` |
| D03 | 长目录键盘、滚轮、窗口重排 | 600 项目录到尾部和另一分支；隐藏、改宽度、重开；叠加迟到滚动 | 原来可见的逻辑文章仍在视口，焦点/展开状态可达；手动浏览优先 | 核对实际文章 ID、已选 ID、逻辑总数和渲染窗口，并覆盖 5000 篇跨页顺序 | `WINDOW/Hidden resize restores`、`WINDOW/Multiple expanded windows`、`PAGE/page identity` |
| R01 | 打开标题、原文、`open-original` | 打开有/无作者、原文链接或缺失文章的长正文；返回再进 | 标题、来源、时间按实际资料展示；错误替换加载标题，隐藏空元信息；有原文才有入口 | 核对本地时间和链接目标；无效 ID 可导航离开，错误后重读可恢复 | `UI/reader`、`WEB/checkReaderMetadataAndTime`、`WEB/checkOpenOriginal`、`REC/readerRereadRecovery` |
| R02 | `previous-unread-entry` `next-unread-entry` `previous-feed-entry` `next-feed-entry`、J/K/M/F/方向键 | 首中末文章、同来源/全局、输入中和图片打开时试快捷键 | 上/下一篇可用性、标题、已读/收藏状态同步；输入框、组合键和图片内操作不误跳 | 单独验证按键与按钮、返回阅读位置、服务端标记重读；跳篇清旧图层和回执 | `UI/reader`、`KEY/readerShortcutInputs`、`HOST/readerHostLifetime`、`WS/readerWritesSurviveNavigation` |
| R03 | `open-reader-image` `close-reader-image`、正文选取、链接、数学和代码 | 阅读含图片、长代码、多列表格、公式的内容；选文字、开大图、Esc/关闭、聚焦文末链接 | 正文保持单列，可横滚的内容局部滚动；图层关闭可回到图片；文末焦点真实命中链接 | 跨阅读页时图层关闭；宽屏工具在正文外；窄屏四个按钮均可触达 | `WEB/checkReaderImagesAndSelection`、`WEB/checkImageViewerLifecycle`、`UI/reader`、`DEMO/formula` |
| S01 | `theme-mode` `apply-theme-preset` `save-settings` | 切换浅/深/跟随系统及默认/Amethyst，预览、离开、保存后重进；保存期间再次编辑 | 两卡可比较、当前已选可读；有未保存修改、正在保存、已保存或具体失败提示 | 仅显式保存才持久化；保存中的后续修改仍是草稿；重读核对对应字段 | `SERVER/settings-preview-explicit-save`、`PREF/per-field-save-and-later-edit`、`UI/appearance` |
| S02 | `refresh-interval` `archive-after-months` `entries-page-size` `reader-font-scale` | 各输入清空，整数填小数或字号溢出；修正一次并保存，重载核对四项 | 原输入及焦点保留；输入靠近底栏时完整错误仍可见，字段描述读出沿用上一有效值；修正撤去错误 | 无效文本不变成新值；成功回执与字段修订对应，不抹掉保存期间的新输入 | `UI/fieldErrors`、`PREF/equal-value-save-retires-parse-feedback`、`PREF/font-overflow-keeps-previous-edit` |
| S03 | `custom-css` `apply-custom-css` `clear-custom-css` `import-custom-css-file` `export-custom-css-file` | 手工预览或清空 CSS，导入 UTF-8/BOM、无效字节、两次乱序文件，再导出 | 显示预览/读取失败/导出反馈；出错保留上一份可用内容；可打开高级设置 | 校验下载字节、过期 FileReader 不覆盖新文件，不触发额外保存；显式保存后服务器有相同内容 | `PREF/theme-utf8-bom-export-and-stale-file`、`SERVER/settings-preview-explicit-save` |
| S04 | `open-github-repo` | 在设置打开项目链接，再模拟浏览器阻止弹窗 | 成功打开精确仓库 URL；阻止时有可读失败原因和重试方法 | 原设置仍可使用，草稿和资料库无写入 | `UI/repositoryLink` |
| X01 | `config-text` `import-config` `export-config` `opml-text` `import-opml` `export-opml` | 导出 JSON/OPML，用带来源别名的内容导入；预览后确认；无效和已变更资料另测 | 预览列出影响，最终回执区分配置包/OPML；失效时重新确认，错误可纠正 | 用重新导出及来源列表核对 URL/显示名；两浏览器共享服务器；配置交换范围仅订阅和偏好 | `WS/importNames`、`SERVER/two-browsers` |
| X02 | `webdav-endpoint` `webdav-username` `webdav-password` `toggle-password-visibility` `push-webdav` `pull-webdav` | 向隔离 WebDAV 上传，二次确认下载；下载等待时本页改不同字段，切换密码显隐 | 显隐按钮名称与输入类型一致；显示上传/下载回执；回执只覆盖对应字段 | 真实 HTTP PUT/GET 读回远端配置；本页较新的草稿保留，保存后再读服务器 | `PREF/download-merges-per-field-and-retains-edit-feedback`、`PREF/remember-and-stop-webdav` |
| X03 | `save-webdav-sync` `clear-webdav-sync` `webdav-saved-endpoint` `webdav-sync-status` | 只有密码时试图记住；补用户名、记住、重载，再停用；两台设备同时修改 | 字段缺失有错误，显示已记住的地址和同步状态；不显示密码；停用有回执 | 重新进入核对已记住/已清除；两边都改时保留冲突供手工选择 | `PREF/remember-and-stop-webdav`、`SYNC/a_change_on_one_device_reaches_the_other_and_a_change_on_both_is_a_conflict` |
| E01 | `dismiss-job-notice`、离页、重开、刷新 | 延迟添加/刷新/批量标记后换页、重开同页或整页重载 | 活页显示本地结果，已离开的任务显示全局通知可关闭；重载后只显示实际资料 | 查任务请求数和真实写入；后挂载同名页的状态不会被旧回执覆盖 | `SERVER/job-ends-after-the-page-was-left`、`SERVER/reload-loses-the-job`、`WS/articleWritesSurviveNavigation` |
| E02 | 断网、恢复、两标签、后台重新可见 | 写入后丢响应、读失败、超时或畸形回执；恢复网络、切换焦点、第二浏览器改值 | 写结果未知与明确失败分别展示；重读后行或设置能更新，不补发成功提示 | 断言写请求次数、无自动重发、读刷新合并、草稿不丢，后台轮询在时限内 | `SERVER/unknown-write-then-reread`、`SERVER/malformed-poll-backoff`、`SERVER/reread-triggers`、`SERVER/background-tab-time-limit` |
| E03 | `reload-page` `reload-anyway` `sign-in` `sign-in-anyway` | 设置有草稿时令会话过期或构建不一致；存储可用、满额、离开时继续编辑 | 提示重载/重登和草稿是否能保留；无法保留时停留，只有显式选择才放弃 | 同标签恢复一次，草稿仍未保存；旧版本写入被拒绝且资料库保持原值 | `SERVER/build-mismatch-keeps-edits`、`SERVER/draft-storage-unavailable`、`SERVER/later-edit-not-kept-stays` |
| P01 | Pages 首次打开、阅读、星标与网络入口 | 用 pages-demo 构建及内置种子进入列表、阅读与设置，再刷新 | 允许的本地操作立即反馈；尝试在线新增显示静态演示限制 | 重载回到演示数据，正式 Web 构建独立运行 | `DEMO/静态演示已禁用此网络操作` |
| P02 | 原生返回、长按、文件、辅助技术 | Windows WebView2 与 Android 实际宿主验证目录/来源/图片/草稿门禁；macOS 实际窗口复核 | 优先关闭当前弹层；受阻时说明原因，再按返回退出有提示；读屏要能按名称、状态与字段错误完成流程 | 系统返回见原生脚本；读屏实听、系统文件对话框、长按菜单与安全区逐设备留证 | `BACK/rssr-capture-position`、`HOST/readerHostLifetime`；人工记录设备与读屏版本 |

## 环境与判定

| 分组 | 必跑组合与边界 | 通过条件 |
| --- | --- | --- |
| 列表几何与主题 | 默认、Amethyst Glass 各自浅/深 × 320/480/720/1000/1001/1440px × 根字号 100%/200%，合计 48 格；开启减少动态效果 | 根文档无横向溢出；手机计数完整、分组与命令无重叠；行内已读和收藏水平排列，各至少 44 × 44 CSS px；每种配色分别采样勾、半选横线和输入边线，合成后均 ≥3:1 |
| 阅读与模态 | 长正文按 320/480/720/1000/1440px × 两档字号；目录测试覆盖断点两侧、Esc/遮罩/按钮、正反 Tab、背景焦点隔离；来源与编辑另测输入法组合 | 阅读四项操作均可达；宽屏工具不交叠正文，文末聚焦链接能被屏幕命中。弹层打开、关闭、缩放都能找到合适的下一个焦点 |
| 失败与竞争 | 长任务启用 `--long`。每类写入检查成功、已知失败、迟到、结果未知的适用路径；两个会话各自读回；检查预期的错误与意外控制台异常 | 除业务结果外必须记录回执归属、可见提示、禁用/恢复、草稿与重试；自动重发数量必须为零。每个场景的预期请求错误仅在该场景内豁免 |
| 宿主与感知 | 服务器用正式 wasm；Pages 用独立构建；原生用实际二进制和隔离库。实测 VoiceOver/NVDA/TalkBack、系统 200% 文字与浏览器根字号模拟分开记录 | 无障碍树可验证名称、模态、状态和描述；朗读顺序、触屏手势、系统文件选择、物理安全区及软键盘遮挡按平台提交实机证据。未执行的单元格记录“未验” |
