# Reader 正文、资源与渲染边界

2026-12-13，第 4 项以 `main@9cb28cc3` 为基线。本轮先共享正文选择和状态消息，再接入阅读动作、访问归属、文章信息与图片查看状态。现有 Dioxus 页面和独立 Rust 程序调用同一组同步规则。正文仍包含 HTML，图片地址、排版与锚点由宿主解释。原生正文渲染器须另行验证兼容性。

## 当前职责与依赖

| 层次 | 当前入口 | 数据与职责 | 替换界面时的边界 |
| --- | --- | --- | --- |
| 业务读取 | [ReaderService](../../crates/rssr-application/src/reader_service.rs)、现有 Backend | 同一快照取得文章、正文、导航、来源名；不暴露仓储指纹 | 继续复用业务读取、标记写入及错误语义 |
| 正文选择 | [reader/body.rs](../../crates/rssr-presentation/src/reader/body.rs) | `select_reader_body` 从 HTML、文本、摘要选择 `ReaderBody::Html/Text`，调用唯一的 HTML 清洗链路 | 启用 `reader-html`，只在装配加载结果时执行一次 |
| 文章信息 | [`rssr_presentation::reader::ReaderMetadata`](../../crates/rssr-presentation/src/reader/metadata.rs) | 根据加载阶段、阅读快照字段和已格式化的时间确定标题、来源、作者、发布时间与原文地址 | 宿主提供本地时间，绘制标签和链接，执行外部打开 |
| 消息呈现 | [reader.rs](../../crates/rssr-presentation/src/reader.rs) | `reader_status` 借用当前加载错误和操作状态，选出文字、语气、播报内容、屏幕可见性及正文区域是否保留 | 宿主维护页面状态、通知渠道和实际播报 |
| HTML 处理 | [infra html/reader.rs](../../crates/rssr-infra/src/html/reader.rs) | 地址与懒加载规范化、清洗、MathML 与解析预算 | 继续复用唯一处理链路；不能因更换控件绕过或复制解析政策 |
| 命令装配与页面状态 | [runtime/reader.rs](../../crates/rssr-app/src/ui/runtime/reader.rs)、[state.rs](../../crates/rssr-app/src/pages/reader_page/state.rs) | 生成加载回执；正文进入 `Arc<str>`，状态与访问归属沿用现有规则 | runtime/session 仍是当前装配；纯 reducer 与归属规则不另建状态副本 |
| 正文呈现 | [ReaderPage](../../crates/rssr-app/src/pages/reader_page/mod.rs) | HTML 放入 `reader-body-html`，文本放入 `pre`；布局、选区和样式由当前宿主完成 | HTML 插入、排版及主题兼容需要由候选渲染器实际证明 |
| 图片处理与打开 | [图片本地化](../../crates/rssr-infra/src/local_backend/image_localization.rs)、[图片事件](../../crates/rssr-app/src/pages/reader_page/webview/image_events.js) | 后端按预算缓存；宿主选择实际显示源并发出 `generation/src/alt`，普通规则核对访问身份 | 缓存写入属于后端；图片解码、源选择、激活和焦点属于宿主 |
| 阅读位置 | [Rust 控制器](../../crates/rssr-presentation/src/reading_position.rs)、[DOM 适配器](../../crates/rssr-app/src/ui/reading_position.js) | 普通事实驱动保存/恢复；宿主生成锚点、测量并执行滚动 | 复用恢复规则；当前 DOM 锚点不是跨渲染器书签 |

```mermaid
flowchart TD
    Backend[Backend 读取快照] --> Runtime[Reader 命令装配]
    Runtime --> Choice[正文候选选择]
    Choice --> Html[共享 HTML 处理]
    Runtime --> State[页面状态与归属规则]
    State --> Messages[消息选择与可见性]
    Messages --> View[当前正文与消息呈现]
    State --> View
    View --> Facts[资源选择与布局事实]
    Facts --> Rules[图片状态与位置规则]
    Rules --> Host[宿主执行焦点和滚动]
```

`rssr-presentation::reader` 默认提供文章信息、消息、动作、访问和图片查看规则。原文地址直接使用 domain 已依赖的 `url::Url`。正文入口由 `reader-html` 特性启用。这样目录和消息调用者无须链接网络与存储，使用正文的原生程序会编译现有 `rssr-infra` 的 SQLite 和 HTTP 依赖。选择函数本身不发起 I/O。工作区外的 Cargo 根清单需沿用仓库 [Cargo.toml](../../Cargo.toml) 的 `url`、`html5ever` 补丁及兼容版本，尤其要保留解析预算需要的树构建器支持。

## 文章信息与原文地址

| 输入 | 阅读器保留的结果 |
| --- | --- |
| 首次加载或开始新访问 | 标题“正在加载…”，来源为空，不保留上篇作者或原文链接，时间为“未知发布时间” |
| 标题与来源 | 标题原样显示。业务层在订阅标题缺失或全为空白时已经回退到订阅 URL。共享规则保留快照提供的来源字符串，只有来源字段缺失才显示“未知来源” |
| 作者与时间 | 缺失或全为空白的作者不显示，其余保留首尾空白。宿主按原时区规则格式化发布时间，未得到文字时回退到“未知发布时间” |
| 文章 URL | 先借给正文清洗作为基址。仅 HTTP 和 HTTPS 的已解析地址提供“打开原文”，保留规范化后的路径、查询和片段。宿主继续决定打开方式，Web 仍用 `_blank` 与 `noopener noreferrer` |

加载命令维持现有回执字段。界面在开始加载时重置文章信息，标记写入和只读重读保留当前正文与文章信息。规则不访问时钟、路由或浏览器。

## 正文选择与生命周期

选择顺序如下。

1. `content_html` 经清洗函数返回 `Some` 时，使用该 HTML。
2. 依次检查 `content_text`、`summary`；看起来是 HTML 且清洗函数返回 `Some` 时，使用该 HTML。因此 HTML 摘要可能优先于普通文本字段。
3. 否则使用 `content_text.or(summary)`；仅两者均缺失时显示“暂无正文”。空字符串不自动等同于字段缺失。

HTML 先进行显示规范化，再检查树构建预算、清洗并约束公式；超预算时按既有规则转成转义文本段落，返回 `None` 才回退到下一候选。普通清洗分支按去除首尾空白后的字符串是否为空判断，不另外执行 DOM 可见性测量。顺序、URL 策略和预算见[处理契约](./reader-processing-budgets.md)，不能用关闭清洗来补偿候选渲染器能力不足。

页面装配继续先发出 `BeginLoading`，结果按文章 ID 和访问代次归属。正文载荷进入共享的不可变字符串；已读、收藏和只读重读只更新相应状态，不替换正在阅读的正文。图片本地化成功后写回供下一次打开使用，当前页面没有新的正文替换回执，以保留选区、图片焦点和位置。离页后标记写入与页面读取的不同归属见[Reader 规则边界](./native-ui-preparation.md#reader-规则与装配边界2026-10-30)。

## 阅读动作与访问归属

[动作规则](../../crates/rssr-presentation/src/reader/actions.rs)和[访问规则](../../crates/rssr-presentation/src/reader/visit.rs)使用默认特性。独立调用者可单独使用这些规则，无须启用 HTML 清洗。应用借用本次渲染的页面状态，事件回调只携带会话和路由句柄。实际执行时再次检查当前目标或标记。

| 操作 | 同步决定 | 宿主执行 |
| --- | --- | --- |
| 正文前后篇 | 只取当前订阅中对应方向的邻居。缺失时不提供按钮 | 按呈现的文章 ID 导航 |
| 底栏前后未读、K / J、左右方向键 | 只取对应方向的未读邻居。目标缺失时禁用按钮，按键沿用位置采集规则且不导航 | 同步过滤输入、采集位置并切换文章 |
| 已读 / 收藏按钮和 M / F | 仅当请求与已加载的文章一致且该项没有在途写入时，才返回当前显示值的反值。两种标记各自等待 | 先标记等待再发出写入，保留快捷键来源 |
| 加载中、失败后的重读 | 文章不符时忽略。正在加载时排到完成后。加载失败时只读恢复。已加载时仅读标记和邻居 | 启动或延后请求，恢复读取不重复本地化图片 |
| 请求回执 | 文章 ID 和加载代次共同标识访问。只读刷新还需匹配重读代次。已离页的写入回执转入全局 | 维护代次，检查挂载并发布结果、通知和重读 |

加载、路由、异步任务和用户界面仍由宿主驱动。阅读器没有为共享规则再保存一份页面状态。

## 消息、正文区域与回执

| 当前事实 | 屏幕与辅助技术 | 正文与操作区 |
| --- | --- | --- |
| 有加载错误，包括文章不存在 | 优先使用该错误的文字和语气，非空时可见并播报 | 隐藏正文、同订阅翻页和底栏 |
| 无加载错误，操作或重读的语气为 `error` 或 `unknown` | 原样显示并播报非空消息，结果未知保留独立措辞和样式 | 保留 |
| 其他状态 | 普通消息仅向辅助技术播报。空白不产生可见提示或新公告 | 保留 |

页面一直挂载同一个 `role=status`、`aria-live=polite`、`aria-atomic=true` 区域，普通消息与空区域使用 `sr-only`。宿主提供已生成的文案和语气，执行绘制、焦点处理、异步任务和系统通知。共享规则不复制正文或保存第二份会话。

离页后旧图片激活不得打开新访问的查看器。已受理的标记写入可以完成，只有原访问能接收页面回执和解除自己的等待状态。原访问失效时由宿主通知全局并发起重读。即使重新打开同一篇，新访问也只能通过读取取得存储中的标记。

只读重读的失败或缺失提示在有效读取恢复后清除；当前显示的写入失败、结果未知或其他操作提示不因读取成功而消失。提示来源属于现有页面状态，成功重读仍保留正文，所有回执继续受访问/请求代次约束。修复已通过 PR #57 合入 main `df531fcc`，复现及修复前后证据见[读取恢复交接](../handoffs/2026-10-31-reader-reread-recovery.md)，主线结果见[合并回执](../handoffs/2026-10-31-reader-recovery-merge.md)。

这些保留规则约束未来界面；现有 HTML 字符串本身仍不是可直接用于所有原生控件的富文本模型。

## 图片地址与资源所有权

- 业务正文可包含远端地址。当前 [BodyAssetLocalizer](../../crates/rssr-infra/src/fetch/client/body_asset_localizer.rs) 在预算内下载并生成 `data:<type>;base64,...`，失败或未处理的来源继续按既有流程保留。它不是独立图片文件 ID 服务。
- 浏览器负责 `picture/srcset` 的实际选择、图片解码和显示。打开图片时当前适配器读取 `img.currentSrc || img.src` 与 `alt`；图片状态只持有这些普通值。不能把此地址当作文章身份、缓存主键或未来原生资源句柄。
- 激活消息绑定正文的既有访问代次，以文本传输避免 JavaScript 数值精度损失；宿主把文本解析成 `u64`，解析失败时丢弃这条消息。共享的 [`ImageViewerState`](../../crates/rssr-presentation/src/reader/image.rs) 只接受正文已就绪、代次匹配且地址非空白的激活，保留原地址和替代文本。无效输入不替换当前图片。查看状态的副本共享图片载荷，关闭时仅首次消费返回动作。旧图片消息在切文后或返回同一文章的新访问中均不生效；这个短期消息身份不作为持久化资源 ID。
- 当前普通图片激活支持点击、Enter 和空格；修饰键、非主按钮和已有文本选择按原逻辑放行。打开后由 dialog 处理模态、焦点与滚动锁；关闭/卸载恢复已有 body 样式和滚动，原焦点节点仍连接时回焦。
- 内容指纹、陈旧缓存写回防护、预算及后台轮转继续归现有 infra/application 边界；详见[图片身份与预算](./reader-processing-budgets.md#候选与正文身份)。界面替换不增加另一份缓存状态或自行直接抓取正文。

未来宿主若使用自己的图片句柄，需要在所属适配器中完成地址到句柄的映射，并证明失败、取消和释放行为；本批没有定义这份接口或修改现有数据格式。

## 阅读锚点与坐标

当前保存位置仅属于本次运行。共享位置表记录页面 key、页码、绝对 y 和可选锚点/偏移，当前测量单位为 CSS 像素；恢复过程属于单次适配器生命周期，卸载清理表和监听。Reader 的 key 为 `reader:<entry_id>`。

DOM 适配器从正文中的 `p/h1/h2/h3/pre/li/blockquote` 选择块，用 `block:<序号>:<标签>:<前80个JS字符串代码单元>` 生成标识，并测量块相对视口的位置。Rust 控制器将锚点视为不透明字符串，不解析标签或文本。这个标识依赖 DOM 块顺序、标签和文本；它不是持久内容 ID，不承诺正文变化、换渲染器或跨运行后仍然有效。

当前恢复契约：

- 首次 Reader 访问没有保存值时从顶部开始；保存过的位置须匹配页面 key 和页码。
- 找得到锚点时用最新布局位置与原偏移计算目标；找不到时回退到保存的绝对 y，并限制在合法滚动范围内。
- 恢复校正限 2 秒，宿主每 100 ms 提供布局事实；用户输入、捕获或上下文切换可结束恢复。不能据此承诺任意延迟图片加载后永久保持锚点。
- 宿主按 visit/sequence 丢弃过期命令；等待后须重新确认当前页面，图片 dialog 锁定期间不采集临时正文坐标。
- 工具栏/快捷键仍同步采集离开前的位置；Android 系统返回最多等待 500 ms，采集失败仍继续原导航。具体取消、输入合并及宿主归属见[原生返回边界](./native-control-adapter-contracts.md)。

候选渲染器可以提供自身的布局锚点和逻辑坐标，但需明确单位与有效期，并以同一事件序列验证恢复规则。当前锚点不做静默跨宿主迁移；是否需要持久书签属于另外的产品与数据边界决策。

## 兼容面与验证证据

| 兼容面 | 现有依据 | 候选实现仍须证明 |
| --- | --- | --- |
| 内容选择、清洗与失败回退 | 通过共享接口运行原有 8 项正文规则测试；infra tokenizer/stress 与 `wasm_reader_html_contract_harness` | 同一夹具选出同样的内容；长文、表格、代码、MathML、危险 URL 和超预算降级不丢失政策 |
| 正文保留与异步归属 | Reader 纯 Rust 及 Dioxus 集成测试；现有宿主标记/切文回归 | 标记、重读、缓存完成、离页旧回执不销毁当前正文、选区和焦点 |
| 图片与位置 | `reader_host_scenarios.cjs`、`reader_shortcut_scenarios.cjs`、真实 Windows/Android/正式 Web 回执 | 地址选择、图片失败、布局变化、锚点失效、窗口变化及卸载均在真实候选宿主验证 |
| HTML/CSS 与主题 | [主题选择器契约](./theme-author-selector-reference.md)、[前端命令契约](./frontend-command-reference.md) | 既有 HTML 语义、官方主题与自定义 CSS 的支持边界；不能默认普通原生控件可解释 CSS，也不能静默删除兼容面 |
| 链接 | 原文 URL 只接受 HTTP(S)。[external_link](../../crates/rssr-app/src/bootstrap/external_link.rs) 区分 Web 新上下文与原生系统处理。[本地验收](../handoffs/2026-12-13-reader-native-verification.md)核对了正式 Web 弹出页与 macOS 默认浏览器打开回环 HTTP 原文 | 原文、正文链接、修饰键及各平台的窗口和系统处理保持语义 |
| 选择复制、IME、无障碍 | 当前 DOM 的选择、图片 alt/按钮角色、具名阅读区、live region 和焦点规则 | 实际文本选择/剪贴板、系统 IME、键盘与辅助技术；合成事件和普通 Rust 测试不能替代 |

历史证据按各自候选使用。PR #54 在 `465fead9` 将正文选择从页面移至命令的私有模块，见[正文选择交接](../handoffs/2026-10-31-reader-body-boundary.md)和[合并回执](../handoffs/2026-10-31-reader-body-merge.md)。读取恢复与宿主并发场景见[读取恢复交接](../handoffs/2026-10-31-reader-reread-recovery.md)和[并发修复交接](../handoffs/2026-10-30-reader-race-fixes.md)。

第 4 项以原命令轨迹、独立 Cargo 消费者、正式 Web 和隔离原生资料库比对。可访问性树与 live region 可验证公告渠道，实际听感须由读屏软件单独核对。共享库决定导航目标、标记切换和重读计划。文章信息和图片查看状态由共享库决定，宿主执行快捷键派发、资源任务和窗口操作。
