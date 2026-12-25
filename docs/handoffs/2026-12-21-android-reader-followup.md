# Android 离页、输入法与阅读范围

- 日期为 2026-12-21，执行者 Codex。
- 分支 `codex/android-reader-followup`，构建及矩阵验收提交 `c5a6ee57615f45eb0ec2d7b4a9ba6c003a26582e`。随后仅补测试取证 `a570c83ef27afe386351549e038f397a1ee2ea42`。本记录随证据单独提交。状态为 `draft`，重开白屏待查。
- 基线为 `v0.3.0` 对应的 `89d43a1ef83af7ef16575ea9826f75bd763f40e6`。原检出和其他工作树未动。本轮仅本地提交，没有推送、发版、更新 tag 或 PR。

## 工作摘要

先区分系统输入链路、页面事件和旧版证据，再调整轻点与未读范围。普通正文单击一次即可同时唤回两栏。手机上下栏直角贴边，正文保留原有留白。读者从一个来源进入或在来源筛选中勾选几个来源，底栏和快捷键都沿用该范围。

## 影响范围与关键变更

- `94917fcf` 将 Penpot 07 页画板 10、12 和行为约定对齐。390 × 844 下画板顶栏从 y=0 开始，底栏到 y=844，宽度均为 390，保留 10 ↔ 11 的轻点原型。旧画板留存。
- `398a4de2` 使 B07 首页按钮与导入按钮共用窗口就绪、实际触点命中、可信 click 和单次 Dioxus 响应核对。两次离页均须观察到文章列表。B05 仅对有离线证据的输入法只读查询进行 250、500、1000 ms 退避，重新检查同一序列号、PID、前台包及原 WebView。不会重复按键、粘贴、点按或重启 ADB。字体与输入法设置独立恢复，保留原始错误。B08 分别验证同篇非空与空查询，不记录输入值。
- `d861ce04` 通过阅读页局部样式对齐 ≤600 CSS px 两栏，保留安全区、手动折叠和桌面布局。受控反例中，2 px 的 pointermove 没有越过 8 px 阈值，随后单指 touchmove 却取消了轻点。另一个反例为多指移动后仍可能触发点击。两条用例在修改前失败、修改后通过。现在单指以位移和真实滚动判定，多指取消，保留长按、选区和交互控件保护。
- `ff1c17eb` 在列表离开时固定来源 ID。新路径 `/entries/:entry_id/from/:sources` 用点分隔 ID，直接打开旧路径仍为全部。共享命令的加载和回读均传递范围，正式 Web 的阅读请求携带可选 `feeds` 数组。SQLite 同一事务中只限制上下未读，空集或无可用项不扩大范围，文末同源导航仍可看已读。新来源集合建立独立阅读会话。工作区后端实现已补齐 `Backend::load_reader_entry_scoped`，独立实现此 trait 的调用方也需要实现该方法。未迁移数据。
- `c5a6ee57` 在浏览器回读时先检查真实服务器的响应，再原样转发。两次初跑在旧收藏回执到达后调用 CDP 读取已失效的响应体失败。新断言保留同次真实读请求、页面反馈、旧图归属和独立服务器读回。

## 验证与验收

### 基线与判定边界

[主线 CI](https://github.com/Develata/RSS-Reader/actions/runs/50778595281) 首轮 B05 已复制并粘贴同一单词，随后 `dumpsys input_method` 失败，恢复设置时才有明确的 offline 记录。仅凭旧日志不能确定第一次读取失败的原因。B07 重复导入通过，随后从设置离页等待列表超时，缺少当时的点击回执。第二次 CI 通过。两者均保留为历史证据。

本轮取回该 CI 的原始 arm64 测试包，SHA-256 `b8e94472b51363e277e2708bb67548bb2fdcf60d6c863ddf14e122880fbd56e9`。在开发中间版驱动下 `probe1` 为 B01–B11 11/11，另一次 `probe2` 仅跑 input、files，B04–B07 4/4。后者已核对系统触点，两个离页分别 141 和 1251 ms。未把旧包成绩并入新候选。

### 候选自动化

- macOS arm64，Rust stable，Node 22.24.0、Playwright 1.64.1、dx 0.7.9。运行 `cargo fmt --all --check`、`cargo clippy --workspace --all-targets --locked -- -D warnings` 和 `cargo test --workspace --locked --no-fail-fast` 均通过。原临时目录及工作树内串行运行时 CLI 三个备份夹具在准备数据阶段出现 `padding: Interrupted`。改用隔离临时 APFS 卷，未改数据量、超时或断言，CLI 4/4、资料库 19/19 和整个工作区均通过。测试卷已卸载。工作区有 7 项 ignored，未计通过。Cargo 仍提示未使用的工作区依赖 getrandom 和 block 0.1.6 的未来兼容性。
- `python3 scripts/test_ui_feedback_matrix.py` 52/52。用 `node --test` 运行 android_task_state、reader_capture_probe、android_host_capture 共 30/30，reader_tap_timing 和 webview_listener_lifetime 共 39/39。包含模拟的离线、静默失败、恢复时换进程及异常回执。
- 用 CI 对应的 `dx bundle --platform web --package rssr-app --release --locked --debug-symbols false --out-dir target/web-dist` 生成正式 Web。早期带调试符号的临时构建曾报告 wasm-opt DWARF 错误，未采用该产物。用同一构建标识的 rssr-web 和隔离 SQLite 跑 `node scripts/browser/rssr_reader_host_acceptance.cjs`，Chromium 156.0.8078.4 两档 1280/390，16 项通过，页面和控制台无未预期错误。390 宽轻点前后段落位置均为 396.203125 px。额外导航回归实测单源 72 → 66 → 72，多源 72 → 70 → 66 → 70 → 72 → 66 → 70，直接打开 72 → 71。覆盖刷新、历史返回、按钮与快捷键。
- Android 15 API 35 arm64 模拟器，WebView 124.0.6367.219。用 `dx bundle --platform android --package rssr-app --target aarch64-linux-android --release --locked --debug-symbols false`、`scripts/prepare_android_bundle.py`、Gradle 和 `scripts/native_ui/android_package.py` 打包。隔离测试 APK 与正式包名的 R8 测试 APK 仅在此模拟器使用，后者使用临时签名，没有发布。

用 `python3 scripts/native_ui/host.py android --serial emulator-5588 --binary "$W/$FIXED-inputs" --fixture-bin target/debug/examples/browser_fixture_library --output "$W/candidate"` 驱动真实 Android 宿主。仅用本轮专属模拟器和测试资料库，已恢复输入法及动画设置，退出前核对包列表为空并关闭该模拟器。下文 `W` 为隔离工作树中的 `target/review`，`FIXED` 是开头的完整构建提交。

| 项目 | 当前结果 | 实测与边界 |
| --- | --- | --- |
| B01–B11 | 首轮 11/11，35 个断言 | `python3 scripts/check_ui_feedback_matrix.py --profile android --commit "$FIXED" --evidence "$W/candidate" --output "$W/candidate-recheck.json"` 独立重判与原 JSON 逐字节一致。追加压力测试另记 |
| B05 | 通过 | 选中与粘贴内容一致，未发生离线。重试只由自动化反例触发，尚未在线路真实中断时复验 |
| B07 | 11 个断言通过 | 在导入待完成及保存设置后各离页一次。实际点击坐标均约 (34.18, 30.18) CSS px，48 / 46 ms 观察到可信点击，各有一条 200 回执，552 / 63 ms 观察到列表。旧超时缺失这些证据，不能断定旧根因 |
| 工具栏与来源 | 通过 | Android 393 × 754 CSS px，两栏 x=0、宽约 393.09、圆角为零，顶栏 y=0，底栏下沿约 754.18。单源 99 → 93 → 99，选来源 2 和 4 后 99 → 97 → 93 → 97，默认 100 → 99 |

### B08 关闭搜索后单击正文

按每次搜索关闭后的首次有效正文点按计数。矩阵 2 次，补测 `more` 2 次和 `paired` 6 次，共 10/10 收栏，空查询和非空各 5 次。补测每次再点一下，8/8 同时唤回两栏。轻点保留约 280 ms 双击选字等待期。手动用箭头折叠顶部导航的状态独立。

- 矩阵的非空查询先回焦按钮，10.3 ms 后观察到搜索层移除，再过 24.9 ms 按下。两次矩阵点按交付时输入法均已隐藏。
- 8 次补测开启系统动画，按下交付比输入法完成隐藏早 151–184 ms。5 次非空共 5 条先回焦、后移除、正文命中的轨迹。按下时视口仍收缩的严格交集为 0。未复现有效点按后仍不收栏，不能证明 2 px 抖动就是历史 B08 的原因。
- `more` 另一次非空 Esc 时 `isComposing=true`，搜索仍开，等待关闭超时，没有发送点按。保留这条未完成记录，符合组词保护条件。测试以脚本填入查询，并未验收实体中文输入法。

### 退出与重开白屏

用 `node scripts/browser/android_release_exit_workflow.cjs "$ANDROID_SERIAL" "$W/$FIXED-inputs" "$W/exitN"` 对同包另跑四轮，分别通过、失败、通过、通过。连同矩阵，R8 全新安装首启 5/5，确认退出后重开 4/5。按 PID 独立核对已实际触发的 11 次退出（隔离包 2，R8 包 9），均为正常自退出，未见[两类旧 SIGSEGV](./2026-12-18-webview-exit-six-hosts.md) 的 RenderThread / destroyFunctor +76 或 Thread-6 / libwebviewchromium 特征。后续通过没有消除第 2 轮失败。

`exit2` 的 PID 14592 确认退出后，启动器冷启 PID 14927，任务 32。18 次采样中首次 2 节点，后 17 次 4 节点。末次采样结束约 45.96 秒，仍未见文章标题。最后一份 XML 中无 `resource-id="main"`，仅见空 TextView 的边界为 `[22,158][1061,158]`。首份层级后的帧与超时帧均在系统坐标 [0,1080) × [136,2208) 全部 2,237,760 像素纯白，同轮首按返回前对照有 1,205 种颜色。仅证明采到的帧。该进程仍在前台，crash 和 exit-info 为空，未发起连按退出。

同包 10 个进程的日志中，9 个正常进程都出现“本地资料库已打开”，白屏进程没有。此日志位于 `crates/rssr-app/src/bootstrap/native.rs` 的 `open_local_library().await` 成功之后，缺失不能证明开库失败。EGL 和 Chromium 缓存告警也出现在正常对照。未调整启动、退出或超时策略。

`a570c83e` 只补取证。旧逻辑已正确判失败，但漏记无标识的零高度节点。新用例先失败，再保留首次边界和 XML，拒绝混入其他包、带文字或多个 TextView 的层级。保持首页判据，未将匿名节点当成 main。重新执行 Android Node 测试 32/32、矩阵反例 52/52。分别以第 2 轮首份与超时 XML、第 3 轮正常 XML 离线重放，判定为未就绪、未就绪、就绪。未为该取证变更重打 APK。

## 结果与后续事项

- [结构化摘要、构建标识、两份 APK 与原始材料摘要](../testing/evidence/2026-12-21-android-reader-followup.json) 随交接提交。原始文件在隔离工作树 `target/review/` 的 `inputs`、`web-fixed`、`candidate`、`more`、`paired`、`exit1` 至 `exit4`、`pid-check`。原始 APK、日志、系统帧和测试库未入库。
- 首先对照 `exit2/release-relaunch-failure.png`、`exit2/release-relaunch.xml` 及同 PID 日志。下一轮先记录 Dioxus 首次渲染、首次派发、开库开始和完成的单调时标，使用空库同包重复确认退出后冷启。在未就绪的同一 PID 留存线程及渲染进程状态。另按故障线程、任务和退出记录追踪两条 SIGSEGV。
- B08 下次从 `scripts/browser/android_search_tap.cjs` 和 `scripts/android_search_timing.py` 入手。优先在物理设备争取非空查询先回焦、层已移除、视口仍收缩的原段按下、抬起、click 及两栏状态完整轨迹。
- 人工实机 H01–H06 按用户要求保留待验，0/6。本轮未复验真机、Pages、Windows、macOS 和 Linux 原生交互，也未跑全套正式 Web 或远端 CI。历史六端结果不移用于本次提交。
