# 阅读工作区与操作反馈验收

- 日期为 2026-12-11，执行者为 Codex。
- 分支为 `codex/ui-experience-acceptance`，目标为 `main`。远端开工基线为 `9cb28cc3e192`，含 PR #84 的文章写入、偏好排队和回执归属改动。
- 已验产品与矩阵提交为 `aac1f7ccff3a`。本记录和截图在其后单独提交。验证状态为 `validated`，发布标签为 N/A。

## 工作摘要

两份评审共同关注阅读遮挡、手机信息密度和反馈可达性。先在最新主线上造库实测，再参考 RSS Reader 的 Penpot 工作区、浮层、阅读与设置画板。改动保留暖纸/墨青主题、72ch 正文、分隔列表与四个阅读操作。库中没有用户文章或凭据进入证据文件。

| 同一夹具与操作 | 主线基线 | 候选结果 |
| --- | --- | --- |
| 320px，进入有 72 篇的文章列表 | 计数只有 5.44px 可用宽度；第一行高 109px。[截图](../testing/evidence/2026-12-11-ui-feedback/entries-before.png) | 计数完整显示，可用宽度 29.77px；第一行高 97px，两个 44px 按钮并排。[截图](../testing/evidence/2026-12-11-ui-feedback/entries-after.png) |
| 1440px，在长文中段滚动 | 浮栏从 x=440 开始，叠在正文列上。[截图](../testing/evidence/2026-12-11-ui-feedback/reader-before.png) | 正文右界为 x=1093.23，工具区左界为 x=1268；窄屏保留吸底四项操作，文末链接可由 Tab 聚焦并命中。[截图](../testing/evidence/2026-12-11-ui-feedback/reader-after.png) |
| 320px，打开目录后尝试聚焦背景 | 焦点可以到达底下的“选择当前页” | 焦点留在具名原生模态目录；Esc、遮罩、关闭按钮可回到入口，跨到 1001px 时回到宽屏目录。[截图](../testing/evidence/2026-12-11-ui-feedback/directory.png) |
| 打开缺失文章；清空聚焦的数值字段 | 错误页仍显示“正在加载…”；字段没有错误描述关联 | 标题为“无法打开这篇文章”；原始输入保留，字段能读出错误、保存时沿用的值，整条提示在吸底保存区上方可见。[截图](../testing/evidence/2026-12-11-ui-feedback/field-error.png) |

## 影响范围与设计取舍

- `rssr-app` 与共用 CSS 负责阅读页、文章工作区、目录、设置以及各主题控件边界。`rssr-web` 的改动集中在登录/退出页样式与错误播报。Web 与原生共享相同的前端实现。
- 320px 工具栏使用“标题与计数 / 来源与状态 / 分组与命令”三行，保证按钮的 44px 命中区。桌面状态筛选有短标签，窄屏保留摘要和非颜色选中标记。侧栏及下拉刷新提示按导航实际高度避让。
- 虚拟行的测量缓存归文章页面所有。窄屏目录通过原生模态切换时，长目录的逻辑文章、手动位置及勾选可以恢复。阅读已读开关同步图形、文案与按下语义。键盘开始 Tab 导航时结束旧阅读位置校正。
- 设置数值框将尚未解析的文本和字段修订一起保留；保存继续沿用既有的最后有效值规则。错误关联、吸底区避让和极窄屏保存区重排得到自动验证。主题卡统一色板；内置 Amethyst CSS 内容保持既有身份。服务端登录沿用无脚本表单，WebDAV 密码显隐由设置页验证。
- “打开项目仓库”遇到浏览器阻止新窗口会显示失败原因。订阅和配置交换沿用原有命令与后端契约。本次增加了真实候选选择/取消、WebDAV 记住/停用、受保护深链登录等反馈验收。

## 验证与验收

| 层次 | 实际执行与结果 |
| --- | --- |
| 流程与入口 | `python3 scripts/check_ui_feedback_matrix.py` 通过。33 条端到端流程关联 17 个可执行来源，覆盖 80 个静态公开入口名称，动态来源目录和系统手势另外列出。每行均写明前置、动作、反馈、最终状态和场景。[用户流程矩阵](../testing/release-ui-coverage-matrix.md) |
| 新增浏览器反馈 | `node scripts/browser/rssr_ui_feedback_acceptance.cjs` 通过。默认/Amethyst × 浅/深 × 六档视口 × 两档字号共 48 个列表单元；另跑十组阅读几何、目录键盘闭环、错误字段、登录、订阅发现及外链。四种配色的勾/半选/输入边界，在 Chrome 实际合成图像上的最低对比分别为 5.03、5.43、5.72∶1。[逐格测量](../testing/evidence/2026-12-11-ui-feedback/feedback.json) |
| 正式 Web | `run_server_web_regression.sh` 的默认 / Amethyst 两组 regression 通过 412 / 197 条断言，主题矩阵、feed-smoke 通过。`--suite acceptance --long` 全部 30 个场景通过，包括任务离页、未知写入、登录/构建恢复和后台时限。Chrome 158.0.8127.109，真实同源服务器、隔离 SQLite，页面与服务构建标识为 `dev-aac1f7ccff3a`。[套件与场景结果](../testing/evidence/2026-12-11-ui-feedback/run-summary.json) |
| 工作区与宿主适配 | 按 CI 的 workspace、entries_lifecycle、三组虚拟目录、directory_page_order、native_preparation、reader_host、transport 和 response_probe 顺序执行，通过。覆盖 600 项目录尾部及多分支的隐藏/重开、5000 篇跨页身份、读写乱序、后续草稿、WebDAV 本地 HTTP 往返；native_preparation 的 11 个设置场景通过。 |
| Rust 与工具链 | `cargo fmt --all --check`、工作区全目标 Clippy（警告视为错误）、`cargo test --workspace --locked`、五组 `check_rule_boundary.py`、CI 的四种 wasm Clippy 配置通过。锁文件对应的 wasm-bindgen-test-runner 0.2.128 在浏览器执行全部 14 个共享契约目标，共 116 项通过。矩阵守卫、actionlint 1.7.12、Node 探针 17 项及 release-ui runner 的 27 项验收通过。 |
| Pages 演示 | 独立 `pages-demo` 包通过 `scripts/test_pages.sh`，含 2 个 feed、6 篇文章、真实公式图像、深链、刷新重置与网络操作受限。macOS 上使用具备 wasm32 后端的 Clang 和匹配的 llvm-ar。一次公网公式图片未在默认等待时间内加载，`PAGES_IMAGE_TIMEOUT_MS=30000` 下取得完整页面和图像断言。 |
| 原生设备 | macOS 27.2.1 arm64，实际 Dioxus/WKWebView 可执行文件与独立资料库。通过系统辅助功能树在 720px 打开具名目录、收起、进入设置、预览 Amethyst、显式保存，查询 SQLite 后重进核对选中。Android aarch64 的 app/CLI 通过 `cargo check`。 |

## 结果与边界

本地候选通过上述验证。屏幕阅读器实际朗读、Windows WebView2、Android 系统返回/软键盘及文件选择器、物理安全区仍需对应宿主核验。根字号 200% 与 macOS 辅助功能树的证据分别用于布局和语义。WebDAV 往返使用环回测试服务，第三方部署的登录及系统密码管理器按部署环境验收。

工作树为独立的 `ui-experience-acceptance/RSS-Reader`，便于与主检出同时工作。原始服务器日志、原生树和临时资料库位于本工作树忽略的 `target/ui-ux/`；可共享的测量、截图和逐套件结果随本记录保存在仓库。后续新增操作时，先在矩阵中给出用户能观察到的结果和重进后的状态，再将对应断言接入列出的套件。
