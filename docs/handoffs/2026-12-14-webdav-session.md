# 共享逻辑第 9 项 · WebDAV 设置与同步交互

- 日期 2026-12-14
- 作者 Codex
- 分支 `codex/webdav-session`
- 代码 HEAD `b0367b4a19725f17b29621514559787cd6678e6d`
- 相关提交 `e51eb10e` 契约、`67191dd0` 共享规则与测试、`b0367b4a` 应用接入。交接和证据另提交。
- 相关 tag / release 无
- 状态 `validated`（限下述本地范围）

## 工作摘要

[第 9 项](../design/native-shared-logic-inventory.md)已由现有应用和独立 Rust 程序共同使用。先锁定基线和[交互契约](../design/webdav-auto-sync.md#设置页会话与回执)，再迁移规则。对照验证了重新确认、保存与下载互斥、档案读写、离页后回执和全局重读。保持原界面、文案和操作，未调整 Penpot。

## 影响范围

- 沿用[第 8 项](./2026-12-14-theme-session.md)所在的隔离工作树 `/Users/develata/.codex/worktrees/reader-body-status/RSS-Reader`，从 `codex/theme-session@3b6751b66cc9209bdad74296337b84c7d927ef15` 分出。主检出的在途交接、`.codegraph/`、#85 和 B08 工作树原样保留。
- 开工和交接前核对 `git ls-remote origin refs/heads/main refs/pull/85/head refs/pull/85/merge` 和 [PR #85](https://github.com/Develata/RSS-Reader/pull/85)。`main@9cb28cc3`，草稿开放、未合并，远端 HEAD `e605263e`，合并候选 `7c2dc349`。起点已包含该 HEAD。重叠处为设置页 `facade.rs`、`session.rs` 和命令参考。保留已有页面与验收改动，未将远端 CI 算入本轮。
- 只改 `rssr-presentation`、`rssr-app` 和文稿。原有同步用例、自动同步保护、数据库、HTTP 接口、依赖、资源及工作流保持不变。没有推送、转 Ready、合并或发布。

## 关键变更

- [共享设置会话](../../crates/rssr-presentation/src/settings/webdav.rs)持有本次打开期间的三栏输入和下载确认。用 `Target<'_>` 短借输入或已保存地址与路径，宿主在借用结束前构造拥有数据的目标。编辑任一栏、改变已保存目标、接受上传或实际下载都撤销确认。密码显隐和同一目标的进度变化保持确认。输入不进重登草稿，调试输出遮蔽三栏。
- 首次下载先校验再提示。再次点击才申请与保存共用的写入位置。占用时保留确认和在途主题导入，准入后才使导入失效。记住与停用另行互斥，写入替代先前读取，过期回复不能发提示或释放下一笔写入。同步中最多挂一个两秒定时器，到期复核页面归属、同步状态和写入。
- 每次打开页面的身份由独立的 `Arc` 标识。`TransferTicket::finish` 消费自身，明确交给发起页或全局外壳。原页已关时仍应用实际落库设置，让外壳报告结果。重开同一路由不会收到旧提示或丢失新确认。成功、失败、未知和远端缺失都触发一次全局重读。
- [应用适配](../../crates/rssr-app/src/pages/settings_page/sync/adapter.rs)沿用原地址转换、配置文件名、后端类型与时间显示。[宿主](../../crates/rssr-app/src/pages/settings_page/sync/session.rs)负责绘制、计时、异步任务、通知和重读。渲染卡片时借用输入，复制其他控件的 facade 不再连带复制密码。

## 验证与验收

[证据索引](../testing/evidence/2026-12-14-webdav-session.json)含完整 SHA、安装包与二进制摘要、各平台条目、首轮失败和补跑记录。下文 `$R` 指本工作树的 `target/webdav-session-20261214`。临时脚本、截图、日志和隔离库仅在本机。长期用例见[共享接口测试](../../crates/rssr-presentation/tests/webdav.rs)及宿主测试。

### 自动化验证

| 命令或入口 | 已执行结果 |
| --- | --- |
| `cargo test --locked -p rssr-app --bin rssr-app -- pages::settings_page runtime::settings remote_sync`、`python3 scripts/check_rule_boundary.py settings --target-dir target`、`cargo test --locked -p rssr-presentation` | 基线 63、6、132。接入后 61、6、138。原页面状态模块 6 项由共享接口 6 项与适配器 2 项覆盖，另加 2 项宿主测试，验证迟到的档案错误与上传结果未知。 |
| `cargo test --locked -p rssr-infra --test test_library_remote_sync --test test_library_persistence_atomicity` | 基线 25 项通过，包括旧文章和标记保留到明确下载。application 过滤命中 0 项。`rssr-web` 首次误用 `--lib`，改用 `--bin rssr-web -- the_saved_endpoint_through_the_client` 后 1 项通过。 |
| `bash "$R/ci/client.sh"` | 离线独立 Cargo 工程直接依赖共享库。验证输入与脱敏、目标和确认、写入占用、档案过期、跟读、离页和重开。普通依赖树未含 Dioxus、Tokio、rusqlite、API、application、infra。 |
| `cargo fmt --all --check`、`cargo clippy --workspace --all-targets --locked -- -D warnings`、`cargo test --workspace --locked --no-fail-fast` | macOS，Rust 1.100.1。隔离 APFS 临时目录内工作区通过 1,432 项，忽略 6 项。五组规则边界另通过 172 项，忽略 1 项。 |
| `bash scripts/run_ci_local_container.sh`、`$R/ci/wasm.sh`、`$R/ci/wasm-contract.sh` | Linux ARM64 八包 Clippy、测试、规则边界和 deb 通过，含边界共 1,598 项，忽略 7 项。四组 wasm Clippy、正式与演示依赖检查通过。14 组浏览器契约 116 项通过。各组有重叠，计数不累加。 |
| `$R/ci/tools.sh`、`$R/ci/tools-volume.sh` | 矩阵 32 项、汇总 4 项、Node 24 工具 20 项、actionlint、打包与运行器测试通过。release-ui 首轮 1 失败、3 错误，涉及空 PID、取消等待和 25 秒超时。原测试换独立 APFS 临时卷后 27/27。保留原日志，未确定首轮根因。 |

### 正式 Web 与旧版对照

旧版仅作对照。核对 `8df9e66782811740e8a70ffa0095f821ea007418` 与起点的 `crates`、`assets` 和 Cargo 清单、锁文件相同。各自使用配套 release 页面与 `rssr-web`、隔离 SQLite、回环 WebDAV 测试服务。未访问真实同步目录。Chrome 158.0.8127.109，Playwright 1.64.1。

- `SAMPLE=before` 和 `SAMPLE=current` 分别运行 `bash "$R/ci/compare-web.sh"`。1536 和 390 宽度各 13 项，去掉构建号后结果逐项一致。每种宽度只有一次上传、一次保存、一次下载，远端各一次 PUT 和 GET。挂起保存时下载受阻且确认保留，挂起下载时保存受阻。回复前离开再重开，密码为空，新地址与确认保持，全局出现下载回执，页面和独立读取的每页数量从 11 变为 8。
- `bash "$R/ci/swap.sh"` 在第一标签页拦住已确认的 A 请求，第二页切换到 B。恢复旧请求后提示端点已更改，两个目录都未收到请求。新确认后只向 B 发一次 GET。404 呈现“远端配置不存在。”，每页数量保持 8。两版一致。
- `bash scripts/run_ui_workflows.sh web "$R/matrix"` 的五组正式回归分别通过 419、198、3、6 项和长验收 30 场景 142 个检查。`native_preparation` 13 项、16 个补丁与旧版一致，含上传拒绝后重试和冲突后明确解决。
- 首轮总命令失败。`workspace` 在文章写入场景准备时导航超时，`directory_page_order` 在首项前超时，再试仍等不到启动刷新。`bash "$R/ci/web-volume.sh"` 用同一构建和原时限，在独立 APFS 临时卷只重跑两组，各 26 项通过。`$R/assembled` 链接两份复跑报告和其余原始报告，保留 `matrix`、`replay1`、`replay2`。

### 隔离原生宿主和矩阵

- `$R/ci/mac-window.sh`、`mac-lock.sh`、`mac-live.sh` 在 macOS 27.2.1 ARM64 运行实际 WKWebView。P03、P04 通过。新旧版预置隔离档案后 6 步一致，涵盖上传撤销确认、下载中重开、外壳回执与停用。分开记录启动 GET、PUT 与手动 PUT、GET。页面和 SQLite 的每页数量均从 50 变为 17。旧版自动填写未写入字段，另一次读到提示后，第二次快照未再找到“知道了”。对照改为一次快照读取提示。macOS 直接输入仍待验。
- `$R/ci/gtk-build.sh`、`gtk-paced.sh` 在 Linux ARM64 容器独立 X11 会话运行实际 WebKitGTK。G01、G02 通过。另以 165 ms 输入间隔走完 7 步，含记住、停用、单次 PUT 和 GET、重开、外壳反馈及 SQLite 50 → 17。
- Linux 最初通过 `xdotool type` 快速自动输入出现地址缺字。`$R/ci/gtk-compare.sh` 补齐首次遗漏的夹具后，让两个二进制在同一环境输入同一个本机地址。每版默认速度 3 次均缺字，70 和 165 ms 各 2 次均完整。未提交这些地址，资料库未变。观察到旧版本已有该现象，未确认物理键盘表现或根因，未改输入行为。
- `$R/ci/android.sh` 构建 ARM64。首次全套在阅读器列表就绪前超时，单跑阅读器在首张截图时连接关闭，两次都未到 B08 触摸。`$R/ci/android-stable.sh` 用同包、新 AVD，启动就绪后多等 15 秒，原成组脚本 11/11 通过。测试包和临时本地签名包的 `libmain.so` 摘要一致。未动已有设备或真实资料库。
- 本轮 B08 有效自动触摸 **1 次，未复现**。Android 15 API 35、WebView 124.0.6367.219、LatinIME、393 CSS px、动画关闭。`reader:100` 按 Esc 后焦点回搜索按钮，85.2 ms 后命中正文 P，搜索已关、无选区。事件时间从按下到 click 为 4.0 ms，可信 click 一次，焦点进阅读快捷键区。Esc 后 384.3 ms 两栏收起一次，滚动变化 0。原始轨迹在 `$R/android/stable/android/reader/acceptance.json`，同 PID 2694 的输入法日志在 `$R/android/emulator3/ime.log`。未跨时钟推断输入法相对触点时间，也无独立覆盖层快照。上一候选的超时事件仅见[旧记录](./2026-12-14-theme-session.md)。
- `bash "$R/ci/verify-matrix.sh"` 按代码 SHA 再判定，无证据错误。**自动化 56/60**，Web 40、Pages 1、macOS 2、Linux 2、Android 模拟器 11。Pages 仅测演示，2 个订阅、6 篇文章。Windows W01–W04 无宿主，未执行。

### 手工验收

**0/6，以下逐项均为未执行、阻塞。** 缺实体设备、对应系统或人工实听与实体输入记录。按[实机签收单](../testing/release-ui-coverage-matrix.md#原生-ci-与实机留证)记录代码 SHA、安装包摘要、设备与系统、辅助软件版本、逐步操作、可见和可听反馈及录音录像时间点。

| 顺序与状态 | 最短复核路径 |
| --- | --- |
| H03 TalkBack 未执行 | 实体 Android 听目录与系统返回回焦、来源选择及摘要、刷新间隔报错与修正。完成共用阅读，再听首页返回提示，5 秒内再返，核对最近任务、重开和收藏。 |
| H05 物理边缘未执行 | 关读屏，用手势导航和最大字号。横竖屏滚到文末，检查链接、四个操作的可读性与落点。大图边缘返回只关图，再验首页双返与重开。 |
| H01 VoiceOver 未执行 | 听两项来源名、选中与数量、目录首尾及 Esc 回焦、刷新间隔报错与修正，再做共用阅读。 |
| H06 实体键盘和中文输入法未执行 | 搜索和订阅编辑中拼音组词，左右与 Esc 只操作候选，重输并提交完整汉字。退出输入后 J 只切一篇。 |
| H02 NVDA 未执行 | 补 Windows 宿主。听半选，切换浏览和焦点模式核对来源、目录边界与回焦、字段修正和共用阅读。 |
| H04 Orca 未执行 | Linux 桌面听来源、目录回焦、字段错误与修正、系统文件取消后保留草稿，再做共用阅读。 |

H01–H04 共用阅读为收起两栏后顺序找到已读和收藏，听名称与按下状态，各激活一次只切一次，回原段续读。完成后恢复系统设置。

## 结果

第 9 项已完成本地接入和上述范围的验收。首轮失败和同候选补验均保留。未判定发布就绪。

## 风险与后续事项

- 待补 Windows、x86_64 Android、各厂商真机、人工无障碍和实体输入。Linux 缺字可先对齐实际输入事件、页面回填与最终字段，区分自动注入和物理输入。
- B08 若再出现漏点击，先对齐同包同设备同段落的成功与失败，保留[搜索触点事件](../../scripts/browser/android_search_tap.cjs)、IME、焦点、遮挡、选区、触点取消、click 与两栏变化。形成最小失败用例再改交互。

## 给下一位 Agent 的备注

下一批按[第 10 项](../design/native-shared-logic-inventory.md)从[导航状态](../../crates/rssr-presentation/src/navigation.rs)、[启动路由](../../crates/rssr-presentation/src/commands/runtime/shell.rs)与[移动返回](../../crates/rssr-app/src/hooks/use_mobile_back_navigation.rs)追踪。先固定首页刷新与跨订阅返回、搜索首帧恢复和弹层返回优先级，再抽取无路由器依赖的同步规则。保留宿主的历史、路由执行与系统退出能力。
