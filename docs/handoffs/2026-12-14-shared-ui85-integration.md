# 共享逻辑与草稿 #85 的本地整合

- 日期：2026-12-14
- 作者 / Agent：Codex
- 分支：`codex/shared-ui85-integration`
- 当前 HEAD（代码候选）：`7e8c8b47b2a8fd617e43bb48296e475e85dc5fc9`
- 相关 commit：`1673cb2c` 本地双亲组合，`f0c6ded2` 契约与矩阵，`3330aa81` 订阅回归，`7e8c8b47` 正式 Web 场景
- 相关 tag / release：无
- 状态：`validated`（限下列本地范围，Windows 与人工项待验，Android 启动异常待查）

## 工作摘要

把[第 6 项第二批](./2026-12-14-subscription-exchange.md)与 [#85](https://github.com/Develata/RSS-Reader/pull/85) 的确切提交组合到独立本地分支。自动化 56/60 通过，余 4 项缺 Windows。人工 0/6 执行。Android 模拟器 11 次正文点按都收起工具栏，另见输入前进程退出。两件事分开记录。

[逐项证据与 SHA-256](../testing/evidence/2026-12-14-shared-ui85-integration.json)包含各宿主通过项、未执行项、负例判定、初次失败、逐次触点与启动事件。下文 `$R` 指本工作树的 `target/shared-ui85-20261214`。原始日志、截图、APK、额外诊断及打印件留在本地。

## 影响范围

- 共享侧 `codex/subscription-exchange@0ffe76bbac4d4676c4c85750b60889906a319e6e` 与远端 PR 头 `e605263ef1a8f17f1ee10b7fb02551263d3d4cc7` 均保留。以 `main@9cb28cc3e192769e950a8b9516ff87fe902bd7ec` 为共同基线，全分支重叠 19 个文件。上一批记录的 13 个仅统计该批。
- 本轮核对 `git ls-remote origin refs/heads/main refs/pull/85/head refs/pull/85/merge` 与 GitHub PR 元数据。#85 仍开放、Draft、未合并。远端试合 `7c2dc3498ca41c8043ca9bcf7e69b0529253cd9d` 的历史结果为 [CI 19/19](https://github.com/Develata/RSS-Reader/actions/runs/48980543156) 与 [Pages 成功](https://github.com/Develata/RSS-Reader/actions/runs/48980543158)。历史自动化 60/60 和前次模拟器记录均未计入本轮。
- 影响订阅页与 runtime 的装配和回归、正式 Web 验收与契约。沿用两侧已有 UI。未另改共享 API、后端、数据格式、Android 交互、打包策略或 CI 工作流。

## 关键变更

- 用 `git merge-tree --write-tree` 核对 11 处文件冲突。订阅页 7 个、runtime 3 个、工作区验收脚本 1 个。逐文件比较三方 blob，全部和上次试合相同。用独立索引复用已核实的冲突解法，和前次试合树相比仅补齐 3 份交接文件。双亲提交落在新分支，未更改两侧分支。
- [共享规则](../../crates/rssr-presentation/src/subscriptions.rs)继续持有确认、草稿版本与操作凭据。[宿主](../../crates/rssr-app/src/pages/feeds_page/session.rs)沿原页面回投。组合后与共享侧相比，订阅页与订阅运行时仅 [reducer 回归](../../crates/rssr-app/src/pages/feeds_page/reducer.rs)有差异。保留 #85 的在途占用约束，补齐删除和配置覆盖两类确认分别遇到地址、JSON、OPML 编辑时的撤销及新错误保护。
- 先更新[命令契约](../design/frontend-command-reference.md)和[矩阵](../testing/release-ui-coverage-matrix.md)，再接入[同源用例](../../scripts/browser/subscription_exchange.cjs)。旧清单已有 `subscriptionExchange`，另三项缺失。测试夹具把归档月份设成可回导的 120，不更改生产默认。试跑曾出现 Playwright 提前移除路由导致的二次处理，改为等待已挂起的放行与响应交付完成后再撤销拦截。

## 验证与验收

### 本地 CI 与独立调用

以下均以候选代码运行。可从 `$R/ci/receipts` 和同名脚本、日志复核。Rust 1.100.1、Dioxus CLI 0.7.9。忽略项单列，子集与重复运行不累加。

| 命令或范围 | 实际结果 |
| --- | --- |
| `cargo fmt --all --check`、`cargo clippy --workspace --all-targets --locked -- -D warnings`、`cargo test --workspace --locked --no-fail-fast` | macOS 临时 APFS 卷中测试 1,437 通过、6 忽略、0 失败。已卸载测试卷。已有 getrandom 未用与 block 0.1.6 未来兼容提示仍在。 |
| `python3 scripts/check_rule_boundary.py entries entries_state feeds settings reader --target-dir target`、`cargo test --locked -p rssr-presentation` | 五组 189 通过、1 忽略，订阅边界 44 项。共享库 98 通过。提交前应用专项 61 通过。 |
| 独立工作区 `$R/client` 内分别 `cargo run --locked --offline --bin subscription-exchange-client` 和 `--bin audit` | 仅直接依赖共享库。6 组通过。种子 0x20261214，2,048 组各 256 步。旧回执丢弃 55,912 次，编辑后导出失效 14,959 次，对照差异 0。有限采样。 |
| `bash scripts/run_ci_local_container.sh`、`scripts/test_prepare_linux_deb.sh`、`$R/ci/tools.sh` | Linux ARM64 八包逐包 Clippy、测试与 deb 检查通过。矩阵 31、汇总 4、Node 24 工具测试 20、release-ui 验收 27、打包与构建标识检查、actionlint 1.7.12 通过。 |
| `$R/ci/wasm.sh`、`bash scripts/run_wasm_contract_harness.sh` | 四组 wasm Clippy、正式 Web 排除 SQLite、演示版保留 SQLite 均通过。14 组浏览器契约 116 项通过。 |
| `cargo check --locked -p rssr-app -p rssr-cli --target aarch64-linux-android`、`dx bundle --platform android --package rssr-app --target aarch64-linux-android --release --locked --debug-symbols false`、`scripts/native_ui/android_package.py` | ARM64 构建、测试版本 9.87.65、包标识、图标与 ABI 检查通过。调试包、隔离包与临时签名的不可调试包内 libmain.so 摘要相同。未发布。 |

### 正式 Web 与原生宿主

正式 Web 用 `dx bundle --platform web --package rssr-app --release --locked`、release 版 rssr-web 与 SQLite 造库工具。Chrome 158.0.8127.109、Playwright 1.64.1、Node 22.24.0。用 `bash scripts/run_ui_workflows.sh web "$R/matrix"` 跑完 12 组工作区测试和 5 组服务回归。默认、Amethyst Glass、主题矩阵和订阅冒烟分别通过 419、198、3、6 条断言。`--suite acceptance --long` 通过 30 条路径、142 项检查。工作区 26 场景通过，下列四项另在 390×890 窗口通过。请求由真实后端处理，拦截仅控制时间，写入再经独立 GET 核验。

| 路径 | 观察与持久结果 |
| --- | --- |
| F05 · deleteAfterSnapshotChange | 先扣住 OPML 导入回执，再点删除进入确认。新快照到达后提示重新确认，下一次点击只进入确认。DELETE 0 次，来源增加 1，文章数不变。 |
| X01 · subscriptionExchange | 删除与配置覆盖互斥，编辑撤销旧确认。JSON、OPML 在途重复触发每种请求仅 1 次。旧导出未覆盖新文本，导入后新草稿仍在。 |
| X01 · configConflict | 另一标签先写设置，原标签沿旧指纹提交返回 409，显示未导入且草稿保留。重新点一次仍保留赢家设置和来源快照，二次确认才成功改写。 |
| E01 · configImportAfterReturn | 独立读回配置已写入，继续扣住响应。离页重开，填写新草稿并进入确认。放行旧响应后仅全局通知显示导入成功，新页文本和确认仍在。 |

原生应用均使用隔离资料库。`python3 scripts/check_ui_feedback_matrix.py --profile <宿主> --evidence <目录>` 分宿主判定。另用 `python3 "$R/regrade.py"` 重新读取原始证据，五份结果逐项一致。只在内存中依次移除上述四条工作区结果，对应 F05、X01、X01、E01 分别变为 `missing`，其余通过项不变。

| 宿主 | 本轮结果与证据目录（相对 `$R`） |
| --- | --- |
| Web | 40/40。见 `matrix/workflow-results.json` 和 `mobile-web/`。 |
| Pages | P01 通过。隔离源码目录构建了新快照，首跑从当前目录读取旧标题而报 invalid。指定构建所用 `PAGES_SNAPSHOT_PATH`，同一包重跑 `bash scripts/test_pages.sh`，两个来源、六篇文章通过。保留 `pages-results/` 和 `pages-pinned/`，未改仓库快照。Web 与 Pages 输出目录有增量构建残留，按实际入口和加载的 wasm 锁定摘要。 |
| macOS 27.2.1 ARM64 | P03、P04 通过。`python3 scripts/test_macos_ui_workflows.py` 与 `$R/ci/mac-exchange.sh` 使用同一二进制。实际窗口验证取消、撤销、删来源、OPML 恢复、再删及整包恢复。只读 SQLite 核对来源 6→5→6→5→6，文章 73→61→61→49→49。见 `mac/`、`wk/exchange/results.json`。 |
| Ubuntu 24.04 ARM64 容器 | G01、G02 通过。非特权桌面用户在 Xvfb 和 D-Bus 内执行 `bash scripts/native_ui/run_linux.sh`，运行 WebKitGTK 宿主。见 `desktop/`。 |
| Android 15 模拟器 | B01–B11 通过。`python3 scripts/native_ui/host.py android`，本机 API 35 default ARM64，CI 另用 Google APIs x86_64。avdmanager 报镜像 devices.xml 缺失，实际启动身份及屏幕参数已核对。六组原始报告在 `android/native/android/`，退出检查单独使用不可调试包。 |
| Windows | W01–W04 未执行。缺 Windows、WebView2 和系统文件面板环境。 |

### B08 与启动异常分账

- 本轮使用隔离测试包 `android/inputs/host.apk`，SHA-256 `90d1521147d45525117a47fbb8c886ea4966cc0ab7d8986035f9cbd0f2f1f019`。Android WebView 124.0.6367.219、LatinIME、1080×2340、440 dpi、视口宽 393 CSS px。固定 `reader:100` 第 9 个非空段，输入「j 阅读」后清空，Esc 关闭搜索，仅点一次。
- 正式 B08 1 次。另做 10 次，普通路径关闭动画与 1 倍动画各 2 次，先收输入法再 Esc 2 次，系统坐标 (541, 1140) 点按 2 次，1 倍动画下缩短自动化等待 2 次。最后一组在搜索框移除、回焦、段落命中后直接通过 CDP 发同一触点。10 次均额外检查命中与遮挡，按 PID 对齐 ImeTracker。提前两次按下分别早于 onHidden 260 和 53 ms，其余 8 次晚 30–151 ms。系统日志时间只反映回调先后。
- 11 次均通过 `android_ui_evidence.search_tap`。搜索按钮回焦，正文无选区，按下与抬起指针一致，可信 click 仅一次，焦点进阅读区，工具栏由显示转为隐藏且段落原位。异常 0/11，实体触摸 0 次，原因未知。原始 `android/native/android/reader/acceptance.json`、`android/emulator/ime.log` 及 `android/diagnosis/*/process-01/visit-*/trace.json` 可复核。
- 一次额外诊断的首次冷启动在 PID 复核时已退出，`android/diagnosis/normal/process-01/app.log` 有 `FORTIFY: pthread_mutex_lock called on a destroyed mutex`。未进入阅读操作，未计为点按。保留失败并用新模拟器补齐该组。
- 另用 6 个新模拟器做无触摸对照。设备启动完成且开机动画结束即开始准备，3 次中 1 次退出。该次 `startup-1-avd/boot.log` 依次记录 `wm_relaunch_resume_activity`（MainActivity，80000000）、`handleRelaunchActivity`、销毁、FORTIFY 和进程死亡。另两次系统桌面先重建。额外观察到桌面重建记录后再安装的 3 次，5 秒后 PID 都未变。仅能确认时序相关。第一次退出缺系统重建记录，不能断言原因相同。未给产品或 CI 加固定等待。

### 手工验收

下表共用文首源码 SHA。操作与预期见[实机签收单及上方六条路径](../testing/release-ui-coverage-matrix.md#实机签收单)。本地一页 A4 操作单在 `$R/output/pdf/rss-reader-7e8c8b47-devices.pdf`，已核对页数、SHA 和渲染。包摘要指可核对的自动化构建。六项均未获得现场操作、实听实触或人工录像，均无人工通过结论。

| 顺序 | 候选与操作 | 状态与缺口 |
| --- | --- | --- |
| H03 TalkBack | 上述 Android 隔离包。目录、来源、错误修正、沉浸阅读、双返重开 | 未执行。无实体手机、TalkBack 版本和录音。 |
| H05 实体屏幕边缘 | 同一手机同一包。最大字号、横竖屏、安全区、边缘关图与退出 | 未执行。缺手指落点与屏幕边缘录像。 |
| H01 VoiceOver | macOS 二进制 `c545d6e44db1…`。来源、目录、字段错误、阅读按下态 | 未执行。窗口操作已有自动化，缺真实读屏与人工顺序确认。 |
| H06 实体键盘和中文输入法 | 同一 macOS 构建。搜索与订阅编辑的组词、取消、提交，离开输入后 J 切篇 | 未执行。缺实体键盘、输入法版本及候选窗操作记录。 |
| H02 NVDA | Windows 包待构建。半选、弹层边界、错误与阅读 | 未执行。缺 Windows 环境与 Speech Viewer 顺序。 |
| H04 Orca | Linux 构建摘要 `636d2dc170ed…`。来源、错误、目录、文件取消与阅读 | 未执行。缺可听桌面与 Orca 语音记录，重新构建时另记摘要。 |

## 结果

本地整合候选可继续验证。证据提交只含交接、索引和 JSON。未推送、未合入主线或 PR、未转 Ready、未发布、未调整设置。未以本地结果推断远端 CI 或实机通过。

## 风险与后续事项

1. 在同一源码候选的 Windows 上按[矩阵命令](../testing/release-ui-coverage-matrix.md)运行 `python scripts/native_ui/host.py windows` 并按 `--profile windows` 重判 W01–W04。人工先在同一台实体手机做 H03、H05。
2. Android 冷启动单独复核。先保留首次启动前后的 events、crash 和进程日志，在 CI 对应镜像比对系统重建是否落入 MainActivity 生命周期，补原生栈后再选处理位置。不要把本机桌面事件设为通用启动条件。
3. B08 若再现，先留首次异常与同设备、同包、同文段、同输入顺序的一次成功记录。从 [observeSearchTap](../../scripts/browser/android_search_tap.cjs) 对照搜索与输入法、焦点、遮挡、触点与取消、click、两栏及滚动。固定最小失败用例后再改交互。

## 给下一位 Agent 的备注

工作树在 `/Users/develata/.codex/worktrees/reader-body-status/RSS-Reader`。主检出原有交接修改与 `.codegraph/`、#85 本地工作树 `f346f4f8`、历史 B08 工作树 `482dfe0d` 均保留。先核对两侧 HEAD、远端试合及矩阵差异。若发生变化，按受影响项重新验证，勿把旧回执贴到新候选上。
