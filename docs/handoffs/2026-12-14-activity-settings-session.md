# Android 资源重建退出与共享设置会话

- 日期：2026-12-14
- 作者 / Agent：Codex
- 分支：`codex/activity-settings-session`
- 当前 HEAD（验收逻辑）：`c37fac668186a8d7735efd70c65d8f69275031fc`
- 应用构建候选：`0a796d955bf5466c13795e8c45c55706afeef420`
- 相关 commit：`a43b08bd` Android 打包，`aef3ab7f` 设置契约，`66edebdb` 字段补丁，`64d789e6` 共享会话，`0a796d95` 应用接入，`c37fac66` 输入组和离线判定
- 相关 tag / release：无
- 状态：`validated`（限下列本地验证，缺 Windows 和人工实机）

## 工作摘要

延续[第 6 项与 #85 的本地组合](./2026-12-14-shared-ui85-integration.md)。锁定了 Android 系统资源路径变更触发 Activity 重建、导致当前宿主退出的路径。旧包 4 次切换均退出，本次构建 4 次均保持同一前台进程。第 7 项设置草稿、回填和保存规则已由现有应用与独立 Rust 程序共用。沿用原有界面、提示和交互。

[逐项证据、输入与 SHA-256](../testing/evidence/2026-12-14-activity-settings-session.json)记录 56/60 自动化通过、W01–W04 未执行、人工 0/6 执行。下文 `$R` 指本工作树的 `target/activity-settings-20261214`。保留本地包、截图、日志、失败报告和独立工程。文档提交不改变构建候选。

## 影响范围

- 起点为隔离工作树 `/Users/develata/.codex/worktrees/reader-body-status/RSS-Reader` 的 `d1e88322ea018d93110f7fa9c9148b315767108e`。该组合已含 #85。主检出原有交接修改和 `.codegraph/`、#85 原工作树及独立 B08 分支不动。
- 开始及交接前核对远端，`main@9cb28cc3e192769e950a8b9516ff87fe902bd7ec`。[#85](https://github.com/Develata/RSS-Reader/pull/85) 仍是开放草稿，HEAD `e605263ef1a8f17f1ee10b7fb02551263d3d4cc7`，远端试合 `7c2dc3498ca41c8043ca9bcf7e69b0529253cd9d`。其 [CI](https://github.com/Develata/RSS-Reader/actions/runs/48980543156) 和 [Pages](https://github.com/Develata/RSS-Reader/actions/runs/48980543158) 已通过，仅作历史记录。没有推送、合并、转 Ready、发布或修改远端设置。
- 改动涉及 Android 打包与验收、domain 设置值、application 原路径再导出、presentation、Dioxus 设置页和契约。无依赖、数据库、传输协议或工作流变化。

## 关键变更

### Android

[矩阵中的定位步骤](../testing/release-ui-coverage-matrix.md#系统资源变更与-activity-生命周期)对应[打包准备](../../scripts/prepare_android_bundle.py)和[专用模拟器检查](../../scripts/browser/android_asset_paths.cjs)。Android 将 [CONFIG_ASSETS_PATHS](https://developer.android.com/reference/android/content/pm/ActivityInfo#CONFIG_ASSETS_PATHS) 定义为 `0x80000000`。旧包的 MainActivity 未处理该变化。系统要求重建后，Wry 的销毁回调进入 Tao 的窗口销毁路径，Dioxus 最后一个窗口关闭后结束运行。记录中有已销毁互斥量的 FORTIFY 警告，系统归类为 `EXIT_SELF`、状态 0。没有足以定位具体锁的原生栈。上轮另一次缺重建事件的退出仍不能归因。

SDK 34 的 aapt2 在本机拒绝符号名及直接字面值。沿用生成的方向、键盘、屏幕与字号标记，通过整数资源仅补这一位。未知标记使打包报错，其他 Activity 不变。用 `aapt dump xmltree` 和 `dump --values resources` 确认掩码从 `0x400005a0` 变为 `0xc00005a0`。未添加启动等待或改动触摸处理。

### 共享设置会话

先更新[清单第 7 项](../design/native-shared-logic-inventory.md)和[设置边界](../design/native-ui-preparation.md#settings-草稿与回填边界2026-12-14)，再接入[SettingsSession](../../crates/rssr-presentation/src/settings.rs)。[SettingsPatch](../../crates/rssr-domain/src/settings_patch.rs) 随设置模型放在 domain，保留原有 application 两个导入路径。只依赖默认共享库的程序无需链接应用服务或运行时。

- 已存值、提交中的字段和后续编辑依次叠加。数值解析失败保留上次有效值，按字段退役提示。页大小 0 只规范化发出的补丁。旧密度字段不恢复。
- 同一会话的保存和实际下载互斥。每次请求用独立的 Arc 身份，避免离页后两个会话的首次请求撞号。旧凭据不能释放新写入。成功只清除本批，失败或结果未知时恢复，后改的值优先。暂存读取释放时再核对全局版本。
- [页面](../../crates/rssr-app/src/pages/settings_page/session.rs)保留 Signal、焦点、预览、文件、后台任务和 Shell 通知。下载离页后由原有 Shell 路径接收。主题文件与 WebDAV 其余规则留在第 8、9 项。

## 验证与验收

### 本地 CI 与规则对照

实际命令见 `$R/ci/*.sh`，原始状态见 `$R/ci/receipts`。Rust 1.100.1、dx 0.7.9。下列范围有交集，不相加。

| 检查 | 结果 |
| --- | --- |
| 起点 `$R/ci/baseline.sh` | 设置页与 runtime 85、独立边界 23、应用服务 6、共享库 98 通过。 |
| `cargo test --locked -p rssr-app --bin rssr-app -- settings_page runtime::settings`、`python3 scripts/check_rule_boundary.py settings --target-dir target`、`cargo test --locked -p rssr-presentation` | 68、6、118 通过。原先两处各编译的 17 个用例移入共享库，新增 3 个跨会话及回执用例。 |
| `cargo fmt --all --check`、`cargo clippy --workspace --all-targets --locked -- -D warnings`、`cargo test --workspace --locked --no-fail-fast` | macOS 临时 APFS 卷中 1,423 通过、6 忽略、0 失败，卷已卸载。五组规则边界 172 通过、1 忽略。原有 getrandom 未用与 block 未来兼容提示仍在。 |
| `$R/ci/client.sh` 与 `$R/ci/replay.sh` | 独立 client 仅直接依赖 rssr-presentation，普通依赖树无 Tokio、Dioxus、SQLite、API、application 或 infra。另一个 replay 工程从起点提取原规则，与新会话并排比较，种子 0x2026121407，2,048 组各 256 步，13,755 次保存准入、6,594 次失败、31,829 次额外回执重放，未发现差异。该有限采样不覆盖异步宿主。 |
| `bash scripts/run_ci_local_container.sh`、`$R/ci/tools.sh`、`$R/ci/wasm.sh`、`$R/ci/wasm-contract.sh` | Ubuntu ARM64 八包逐包 Clippy、测试、deb 通过。Node 24 工具 20、release-ui 验收 27、actionlint 1.7.12、四组 wasm Clippy、14 组浏览器契约 116 项通过。正式 Web 无 SQLite，Pages 有 SQLite。 |
| `$R/ci/android.sh` | ARM64 app 与 CLI check、dx bundle、Gradle、临时版本 9.87.65、图标、ABI 与包标识检查通过。调试、隔离和临时签名不可调试 APK 的 libmain.so 摘要均为 `ee2526a40dfa…`。 |

### Android 对照与异常

专用模拟器 Android 15 API 35 default ARM64、Pixel 5、1080×2340、440 dpi、LatinIME、WebView 124.0.6367.219。avdmanager 提示镜像缺 devices.xml，启动后核对实际系统和设备参数。与 CI 的 x86_64 Google APIs 镜像、实体手机分开记录。

| 输入与方法 | 实际观测 |
| --- | --- |
| `$R/overlay.py`，无变化、启用、撤销 `com.android.theme.font.notoserifsource` | 旧包 `7e8c8b47` 的隔离版与不可调试版无变化时存活，4 次切换全部退出。临时工程仅调整掩码，共用原 libmain.so `e76a43d6f6ca…`，4 次均存活。临时隔离包首轮 ADB 中断，未切换，核对包后重测。新构建 `0a796d95` 两包的 PID 4726、4974 各保持两次，4/4 在前台。见 original、release-base、experiment-probe2、experiment-release、final-host、final-release。 |
| `$R/ci/startup.sh` | 三个全新模拟器，冷启动后无触摸，5 秒后 PID 一致，3/3。三次系统重建都先落在桌面。用上面的主动切换判断修复效果。 |
| `python3 scripts/native_ui/host.py android` 与 `--suite input` | 首次输入组在剪贴板用例后仍处于搜索导航，设置链接未挂载，超时。脚本通过导航按钮收起搜索，原 APK 全套复测。附加检查当时未登记，命令返回 0 但出现 evidenceErrors。补齐登记、连续编辑证据与负例，单跑 input 组，PID 2313、Activity dc3028d、资源序号 4→6→7，原输入框保持未保存，73→74→75。 |
| `bash "$R/ci/regrade.sh"` | 单跑 input 的完整分级命令因缺其他组返回 1，B04–B06 原始检查均通过。保留所有报告，对相同 SHA、同一 APK 的 input-only/input 与 recheck 其余五组用只读链接汇集。旧缺字段报告验证返回非零。新判定器重读全部五端报告，无 evidenceErrors。矩阵测试 32、汇总 4、打包 3 通过。 |
| B08 搜索关闭后点正文 | 本轮 2/2 成功，异常 0/2。两轮均在 393 CSS 像素宽、reader:100、滚动 1316，Esc 后 246.8 和 123.5 ms 在约 (196.55, 365.20) 按下。焦点在搜索按钮，段落获得一次可信 click，焦点转阅读区，两栏只切换一次。首轮其他组失败不计作整套通过。上次 11 次属旧候选。 |

### 正式 Web 与原生窗口

- `bash scripts/run_ui_workflows.sh web "$R/matrix"` 连接本次 release 页面、rssr-web 与隔离 SQLite。Chrome 158.0.8127.109、Playwright 1.64.1。Web 40 项通过。工作区 26 场景，默认、Amethyst Glass、主题与订阅冒烟各 419、198、3、6 条断言，长验收 30 条路径、142 项检查。增量构建目录有历史文件，按 index.html 实际引用的 JS 与 wasm 记录摘要。Pages 独立快照两源六篇，P01 通过。
- `native_preparation/acceptance.json` 去掉构建标识后与旧包相同，含 13 项和 16 份 PATCH。另跑 `$R/ci/extra-web.sh` 对照两包在 1536 与 390 宽度的真实请求。201 被拒，读回 8。发出 80，确认服务器写入后仅截断返回给页面的 JSON，期间改成 81。页面提示结果未知、保留 81，独立 GET 读回 80。手动保存后 GET 和重开均为 81。请求只有 201、80、81 三次，未自动重试。
- macOS 27.2.1 ARM64，`python3 scripts/test_macos_ui_workflows.py` P03、P04 通过。实际 WKWebView 预览不写库，保存及重开一致。附加数字操作首轮未聚焦，AX 赋值未生效，仍为 50。另开隔离资料库，在聚焦后用 `$R/mac-number-focus.py` 操作同一构建，以 lsof 核实唯一本地库并只读查询。201 失败保留 50，输入 81 后清空，出现沿用提示，保存和重开为 81。输入 0 显示回退并存为 100。
- Linux ARM64，原容器缺工作树 Git 元数据，独立检出后窗口用户的所有权检查又阻止启动。仅调整专用容器内测试检出的归属，保留两个失败记录。Xvfb、D-Bus、WebKitGTK 实窗用 `scripts/native_ui/run_linux.sh` 通过 G01、G02。专用模拟器与临时窗口容器均已结束。

### 手工验收

均未执行。按[一页步骤与签收单](../testing/release-ui-coverage-matrix.md#原生-ci-与实机留证)建立独立资料库并留设备、系统、输入法、辅助技术版本、包摘要、按键和反馈。H01–H04 还需按同页完成沉浸阅读实听。

| 顺序 | 状态与最短路径 |
| --- | --- |
| H03 TalkBack | 缺实体手机与录音。隔离 APK `3ccbf9082cc0…`，听目录、来源、错误与修正、阅读按下态、首页双返回和重开。 |
| H05 物理边缘 | 缺手势手机。同机同包，最大字号，横竖屏滑动、四项操作、安全区、边缘关图和退出。 |
| H01 VoiceOver | 缺人工实听。macOS `e38cf5bcc039…`，来源数量、目录回焦、字段错误与阅读。 |
| H06 实体键盘与中文输入法 | 缺实体输入记录。搜索与订阅编辑中组词、取消、提交，离开编辑后 J 切篇。 |
| H02 NVDA | 缺 Windows 宿主。半选、焦点与浏览模式、弹层、字段及阅读，留 Speech Viewer 顺序。 |
| H04 Orca | 缺人工实听。Linux `ee1626c44242…`，来源、无效值修正、目录回焦、文件取消和阅读。 |

## 结果

本地完成第 7 项接入和 Android 已复现路径的修复。脚本提交仅改验收与文稿。应用仍以 `0a796d95` 为构建身份。未得出真机通过或发布就绪结论。

## 风险与后续事项

- Windows 缺 W01–W04。先按矩阵运行 `python scripts/native_ui/host.py windows`。实机优先 H03、H05。系统资源变更另在其他 Android 版本、厂商系统及 CI 镜像核验，关注系统资源是否及时更新。
- B08 偶发未复现。若出现首个失败，保留同包同文章成功与异常的 `searchTap.events`、对应 PID 的 ImeTracker、焦点、遮挡和触点轨迹，再提取失败用例。没有证据前保持交互。

## 给下一位 Agent 的备注

从[设置会话测试](../../crates/rssr-presentation/tests/settings.rs)与[主题文件宿主](../../crates/rssr-app/src/pages/settings_page/themes/theme_io.rs)继续第 8 项。先锁定预览归属、迟到文件回执及导出内容，沿用当前文件选择器和 CSS 呈现。接手时先复核远端及工作树，后续提交重新记录包摘要。
