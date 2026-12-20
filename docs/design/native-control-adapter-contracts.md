# 原生控件适配契约

核对日期：2026-10-30。页面规则对应 PR #40 合入 main 后的实现，见[最终合并回执](../handoffs/2026-10-29-pr40-final-review-merge.md)；App 设置读取约束已通过 PR #47 合入 main，见[实现交接](../handoffs/2026-10-30-shell-settings-lifecycle.md)。旧分支的整份 Settings 草稿相等规则已退役。本文不新增公开 API 或原生渲染器；适配须遵守[功能边界](./functional-design-philosophy.md)、[前端命令](./frontend-command-reference.md)与[验收入口](../testing/native-control-acceptance.md)。

## 架构与状态所有权

- facade/session → UiCommand → runtime → Arc<dyn Backend>；application/domain 保持统一用例语义。平台差异留在 infra 和控件适配器。
- Windows/Android 仍用 WebView；HTML dialog 不等同于 OS 窗口。HTML select 的弹出实现须逐宿主核对：本轮 Android 已观察到系统原生列表弹窗，Windows 为 Chromium 控件，见[主题选择评估](./native-theme-selector-assessment.md)。系统文件选择器是单独的宿主能力。
- 原生 LocalBackend 使用单个 library.sqlite3；正式 Web 使用同源 HTTP Backend 与服务器 SQLite。不得恢复 rssr-host、SQLx、双库或 BrowserStore。
- Dioxus session 装配共享规则。SettingsSession 负责补丁转换、请求身份、暂存回执和[主题选择与文件操作](./native-ui-preparation.md#主题预览与文件归属2026-12-14)。主题预览值与归属、Reader 标记回执去向和列表卡片解析遵循[多端共享规则](./native-ui-preparation.md#多端分工与三个共享规则2026-12-03)，session 和 Shell 负责发布结果及执行宿主操作。

## 输入和回填

| 输入/结果 | 当前规则 |
| --- | --- |
| Settings 枚举、数值、CSS | 按主线 SettingsPatch::between 记录实际改变的字段，再合并到 pending。列表密度已按用户要求退役，适配器不暴露该输入，共享会话丢弃旧草稿的 `list_density`，其他字段继续恢复；呈现忽略旧存储值。A→B→A 后该字段仍可保留在 pending；无变化的通知不构造补丁。无法解析的数字保留上次有效值并显示字段提示，不构造补丁、不自动保存。 |
| Settings 初次加载/重新读取 | 只接纳最新读取；成功写入使更早读取失效。在途写入期间的读取回执暂存：成功写入丢弃；写入失败且没有更新读取则应用。若全局已应用更新的存储结果，使用当前全局值。 |
| 顶栏与返回 | [导航契约](./native-ui-preparation.md#导航搜索与启动2026-12-15)区分用户输入和外部替换。设备搜索词同步恢复，折叠与退出提示留在会话内。页面先处理浮层，历史与按键时间由宿主提供。 |
| 全局重读和提示 | [共享外壳](./native-ui-preparation.md#全局刷新通知与恢复2026-12-15)给出重读窗口、当前刷新与通知的超时归属及恢复要求。计时器回传原凭据。宿主只发布实际推进的代次，读写草稿并执行用户允许的离开动作。 |
| App 级设置读取 | `rssr_presentation::shell::settings_read` 决定启动/只读命令、在途合并和错误归属。页面打开时自动读取不排队，显式重试仍可进入；完成时页面已打开则丢弃合并的后续读取。ThemeController 的存储 revision（含等值存储）使旧成功失效，重读错误绑定完成时 revision；App 任务、命令和主题发布留给 Shell。 |
| Settings 草稿投影 | 唯一规则为 stored → submitted → pending。加载和下载更新 stored，任何尚未保存的逐字段编辑都继续覆盖它；未编辑字段立即反映新存储。保留主线跨刷新/登录的草稿恢复。 |
| Settings 保存 | 仅发送 pending 字段；仅校验编辑过的 CSS，仅把补丁内页大小 0 规范化为默认值。成功清除 submitted，再覆盖 pending；失败把 submitted 放回 pending 下方。后续编辑即使等于已存储值，仍须明确保存。 |
| Settings 数值输入 | 控件把字段和当前文本交给 Rust。刷新间隔、归档月数、分页大小按 `u32` 解析，字号接受可表示为有限 `f32` 的数值。字号溢出（如 `1e100`）、无穷和 NaN 沿用解析失败提示，保留原草稿值。解析成功会清除该字段的提示，并记录实际变化。业务范围在保存时校验，分页大小 `0` 在提交时才转为默认值。每次输入都会使更早的 CSS 文件读取失效，包括清空字段或再次输入相同的值。 |
| 数值解析提示 | 解析失败时保留上一次可解析的草稿值，提示随该字段当时的投影代次显示。存储结果供应该字段时，等值回填也使旧提示失效。有 submitted/pending 编辑覆盖的字段保留提示。宿主负责输入法、焦点和显示提示，回填沿用独立的存储结果入口。 |
| 预设选择 | 卡片选择、恢复默认和文件导入仅更新草稿及本页预览，明确保存才入库；输入/恢复 CSS 草稿不自动预览。加载/下载在 CSS 未编辑时跟随 stored CSS。保存回执仅在当前选择仍等于提交选择时重新识别预设，保持主线规则。 |
| WebDAV | [卡片会话](./webdav-auto-sync.md#设置页会话与回执)先校验当前目标，再判定上传、第一次确认或实际下载。设置保存占用时保留确认。档案只能由最新请求更新。宿主持有传输至结束，按原会话身份投递给页面或外壳，并通知全局重读一次。 |
| 主题导入 | 打开选择器即取得身份；新选择器、草稿/预设输入、预览尝试（包括校验失败）、明确保存、下载准入作废旧身份。存储投影实际改变 CSS 时同样作废旧身份。验证、提示、草稿与预览更新之前消费身份；旧成功/失败不得复活，导入本身不保存。 |
| 主题文件 | UTF-8 严格解码。Web 沿用去开头 BOM 的行为；原生保留文件原文，Dioxus 传输解码器保留 BOM。内联 style 呈现时只略去一个开头 BOM，避免其成为第一条选择器的一部分；草稿、导出、入库原文不变，见[独立缺陷回归](../handoffs/2026-10-30-css-leading-bom-render.md)。导出捕获点击时 CSS，回执仅属于发起页，不保存设置。真实文件错误可重试。 |
| Android 主题导入 | 点击时先在 Rust 侧占用唯一等待位置，成功后才取得页面凭据并向宿主交付一次选择请求。已有请求时只提示忙碌，不替换正在等待的页面凭据，不再打开面板。首次选择仍可更新本页预览，后续编辑或离页已作废的凭据仍然无效。宿主在 UI 线程打开系统面板。交付不依赖页面异步任务首次被调度，页面任务只等结果并复核归属。系统 OpenDocument 只返回所选文档的字节，不新建设置状态。沿用 domain 的 64 KiB 上限，按实际读取量判断，JNI 复制前再次检查；UTF-8、CSS 校验、草稿与预览仍走原 Rust 路径，不取得持续文档权限。传输请求编号与页面导入身份分别负责宿主等待和业务回填。页面取消释放 Rust waiter；宿主选择器/读取尚未返回时保留其物理占用，新调用报告忙碌，避免无编号的 ActivityResult 串到新请求。销毁 Activity 结束其请求，旧回调不得消费新 waiter。 |
| 来源编辑 | ID + 打开代次归属，纯 FeedEditState 管理草稿、忙碌和错误。保存中拒绝编辑、关闭及重开；错误类别先由主线 UiFailure 投影为文案。App 写入、配置指纹和 URL/偏好写入顺序不变。 |
| Entries | 查询身份先于 flags revision；写入规则只输出有序发布和 Reread。补读必须走主线完整恢复流程，偏好队列、读失败期间的选择和离页回执保持。 |
| Reader/Feeds | Reader 的身份为文章 ID + 访问代次，只有只读刷新额外检查刷新代次；刷新代次不能作废同访问的标记写入。普通 Rust 规则与 Dioxus 装配的依赖证明、准入及操作顺序见[Reader 边界](./native-ui-preparation.md#reader-规则与装配边界2026-10-30)。保留 App 标记写入及离页反馈。Feeds 只有快照使用查询代次；结果未知的提示时长与错误同为 6 秒，其他为 3 秒。 |

上传与 CSS 导出没有导入那样的“最新请求”规则，不在本次接入时擅自添加。页面任务取消、App 作业继续等待与存储已提交是不同层次；取消等待不能当成事务回滚。

## 控件与宿主边界

- 程序回填不能回送成用户输入；同步表单准入不能只依赖 disabled 外观。
- 来源保存时，即使焦点因控件禁用离开 dialog，Esc/cancel/背景点击也必须由 Rust 关闭 gate 决定。组词期间先同步阻止默认关闭。
- 快捷键、下拉刷新、目录/阅读位置继续使用既有 Rust 控制器；DOM 仅提供输入、几何、真实滚动、帧提交和焦点事实。
- Reader 图片激活、dialog 焦点/滚动与快捷键监听集中到 `pages/reader_page/webview/`，页面仅收图片值、原始按键和关闭请求，并通知 dialog 挂载。保持各自 Dioxus 作用域及原停止消息清理；阅读位置复用共享适配器，不新增状态镜像或通用宿主接口，见[Reader 宿主入口](./native-ui-preparation.md#reader-宿主入口2026-10-30)。
- Reader 按键/动作只在普通 Rust `BINDINGS` 定义；宿主从它投影配置并共用同步过滤。位置捕获保留捕获阶段且不检查 `defaultPrevented`，动作派发保留冒泡阶段的该门禁；按键别名、默认动作和两个监听的归属不能在去重时悄然统一，见[快捷键边界](./native-ui-preparation.md#reader-快捷键定义与同步边界2026-10-30)。
- 共享快捷键规则与 WebView 脚本生成归 `ui/reader_shortcuts/`；Reader 专用 hook 归页面私有 `shortcuts.rs`。`ui/reading_position` 不引用 Reader 页面，页面 `webview` 不向外暴露。共享模块不持有 session、路由、Signal 或监听生命周期，见[依赖方向](./native-ui-preparation.md#模块归属与依赖方向)。
- 正文准备、资源地址和阅读锚点的语义见[正文渲染边界](./reader-rendering-boundary.md)。当前 DOM 锚点仅在本次运行使用，图片状态持有宿主实际选择的地址；不能把它们直接当作持久书签或原生资源句柄。候选宿主仍须证明主题、选择复制、IME 和无障碍兼容。
- 原生 BOM 兼容点依赖锁定的 Dioxus 0.7.9/sledgehammer 0.6.5 解释器 c 字段；升级依赖必须复核初始化时序与原生字符串表验收。
- 不改变自定义 CSS、正文 HTML、语义选择器、选择复制、IME 或系统返回能力。新的原生控件必须另留实际宿主证据；浏览器小视口不替代 Android。
