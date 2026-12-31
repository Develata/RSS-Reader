# 重复刷新写入优化与 Android 追加复验

- 日期：2026-12-31
- 作者 / Agent：Codex
- 分支：`codex/phase1-regression-reliability`，原检出，单一工作树
- 当前 HEAD：`ecfa1ea0f0e30a7ecae4afd20c6fa9e4895e7d58`（本文提交前）
- 相关 commit：接续 `0deda75738d846e0f5393ba9f9b7675fbd881fd5`，测量 `0876d192`，产品及回归 `6d3a1f2916ad0780c96f11c44226b227375da135`，模拟器准备 `ecfa1ea0`。本文随证据提交。
- 相关 tag / release：无新标签。远端 main 复核为 `8d3b18e565360f1317aa4c6d2a154f8a50898ff8`，v0.5.1 未动。
- 状态：`validated`（本地变更与下述已执行项）

## 工作摘要

沿用[上一轮](./2026-12-31-phase1-reliability.md)负载，先在隔离源码副本做四组对照，再改约定和共享存储实现。重复完整响应仍发布订阅状态，跳过无效文章写入。正式 Web 40/40、Android 模拟器 11/11。旧 QA 包真机另计。B08 严格窗口仍没有合格输入，两类历史崩溃未复现。完整资料库备份、恢复与合并只写[讨论稿](../design/library-backup-restore-discussion.md)。

## 影响范围

- 模块为 [SQL 刷新路径](../../crates/rssr-infra/src/store/refresh.rs)、共享 SQLite 契约、[混合测量夹具](../../crates/rssr-infra/tests/test_library_refresh_tickets/write_costs.rs)、UI 命令记录和专用模拟器准备脚本。
- 持久库与 Pages 内存库共用刷新逻辑。没有改表、删索引、增加依赖或改变刷新调度、网络、图片重试、UI 交互与退出顺序。未改工作流。
- 此次本地提交，未推送、开 PR、触发远端 CI 或发布。

## 关键变更

### 刷新

- [存储约定](../design/v0.2-architecture.md#存储)和[命令说明](../design/frontend-command-reference.md)区分订阅抓取时间、文章更新时间、正文记录更新时间。每篇在原事务内按订阅和去重键匹配有效索引，复用写入绑定。链接和日期缺失保留旧值，作者与摘要可清空，标题和折叠搜索键都要匹配。
- 内容哈希继续覆盖标题、源链接、HTML 和文本。仅正文变化时写正文并推进文章时间，不重写其他索引字段。旧 GUID 身份提升独立推进时间。原有本地化结果保留、失败图片重试、刷新票据和新增数断言保持有效。
- 相同内容不再推进 `EntryRecord.updated_at`。完全匹配的索引不再消耗自增号，旧编号不会被重写。删除 Feed B 再添加的 UI 记录中，新文章由 14 变为 6（原 ID 为 4，此前已分配至 5）。对比记录只有该数字改变，未读、未收藏、可见内容和归属相同。ID 仍不承诺连续。
- [对照原始数据与复跑命令](../testing/evidence/2026-12-31-refresh-unchanged/README.md)含 280 行固定库和 84 行混合负载。首批补测两份可执行文件因共用构建产物而摘要相同，整批剔除。重建并核对摘要和 SQL 差异后，按相反顺序完成两轮。25 万篇库刷新 400 篇相同文章，WAL 中位数从 2,336,072 / 2,348,432 降至 32,992 / 32,992 字节。仅正文变化降至 564,472 字节。全改标题与全新增多一次查询，耗时方向不稳定。

### Android 模拟器准备

首轮 API 35 空白模拟器出现真实的就绪误判。03:38:35.992 桌面请求焦点，03:38:36.658 系统报告锁屏，03:38:39.502 焦点进入 NotificationShade。应用任务在前台但不拥有输入，六组驱动失败，未发出 B08 正文触点。记录保留，不计入点按次数。

[准备脚本](../../scripts/native_ui/prepare_android_emulator.py)仍先核对模拟器、AVD 名和用户 0。要求桌面焦点、系统设置与明确未锁屏连续三次成立，遇到迟到的锁屏最多补一次原有的系统关闭锁屏操作。未知锁屏状态不放行。没有把该逻辑接入实体手机。

## 验证与验收

### 自动化验证

macOS 27.3 arm64，Rust 1.101.0，dx 0.7.9，Node 24.24.0，Playwright 1.64.1，Chrome 159.0.8154.113，Android 打包用 JDK 21。

- [新增契约](../../crates/rssr-infra/tests/test_library_refresh_contract_harness/entry_writes.rs)最先三项在原实现均失败。首轮全量另有两项失败，即上述编号记录，以及新测试误将标题和链接当成不参与内容哈希。根据 [content_identity](../../crates/rssr-application/src/content_identity.rs)拆分验证，单改外部 ID 和源时间时禁止重写正文，单改 URL 或展示标题时要求索引与哈希同步变化。未改哈希规则。强制文章时间写入失败时正文与票据一起回滚。
- `cargo fmt --all --check`、`cargo clippy --workspace --all-targets --locked -- -D warnings`、`cargo clippy --locked -p rssr-infra --target wasm32-unknown-unknown --features memory-store,http-backend --tests -- -D warnings` 及 `cargo clippy --locked -p rssr-app --target aarch64-linux-android --no-deps -- -D warnings` 通过。保留已有 workspace getrandom、block 未来兼容和 Android 依赖 LOCAL_DATA_DIR_NAME 未使用提示。
- 独立 APFS 测试卷设置 `TMPDIR`，`RUST_TEST_THREADS=3 cargo test --workspace --locked --no-fail-fast -j 5` 最终 1,489 通过、0 失败、10 忽略。两项显式性能实验另计。测试卷已卸载。
- `bash scripts/run_wasm_contract_harness.sh test_library_refresh_contract_harness test_library_refresh_tickets test_library_contracts test_library_application_refresh_store_adapter test_library_entry_state_and_search` 浏览器内存 SQLite 57/57。
- `python3 scripts/test_ui_feedback_matrix.py` 62/62，`python3 scripts/native_ui/test_android_field.py` 新增迟到、持续、未知锁屏反例先失败，改后 17/17。`node --test --test-concurrency=2 --test-timeout=30000 scripts/browser/android_task_state.test.cjs scripts/browser/reader_tap_timing.test.cjs` 60/60。
- 正式 Web 和两套模拟器应用均固定产品 `6d3a1f29`。重放用 `python3 scripts/check_ui_feedback_matrix.py --profile <web 或 android> --evidence <目录> --commit 6d3a1f2916ad0780c96f11c44226b227375da135 --output <新文件>`，两个完整汇总都与重判逐字节一致。后续提交未改变产品或评分。

### 正式 Web

`dx bundle --platform web --package rssr-app --release --locked --debug-symbols false`，同候选 release 的 rssr-web 与 browser_fixture_library。按 CI 运行 `scripts/run_ui_workflows.sh workspace` 与 `scripts/run_server_web_regression.sh` 的五组。首轮 35/40，amethyst-glass 两个大图布局断言通过后等候 `Input.dispatchTouchEvent#589` 超时，浏览器控制台错误为空。其后的 theme-matrix 和 feed-smoke 未启动。未锁定超时原因。换端口和空目录，三组串行复跑通过。保留首轮 workspace、default、acceptance --long 和三组复跑原件，使用未编辑的回执重新判分 40/40。汇总 SHA-256 为 `9b55670175ee6a66f61303faaaa4931b93a96c89d91ff8285eac86e436b449f1`。

### Android 候选模拟器

`dx bundle --platform android --package rssr-app --target aarch64-linux-android --release --locked --debug-symbols false`，按 CI 用 `prepare_android_bundle.py --release-tag v9.87.65` 设置测试版本，Gradle assembleDebug 和 `scripts/native_ui/android_package.py` 生成独立调试测试 APK 与本地非调试 R8 APK。SHA-256 分别为 `e95af06bb2c0dd2dbfa5f78552fddf08638aa212d6182b21b9d05878a538e2aa` 和 `c2de95a64323fe903d741d7f9221240e5da47efe4af77f41d218d74dc0549dc6`。两台均为 Android 15 ARM64、WebView 124.0.6367.219、独立合成库。

- 第一台 412 CSS px，重新准备并连续复核桌面与锁屏，动画 1 倍。`python3 scripts/native_ui/host.py android` 全量 11/11。汇总 SHA-256 为 `1bd4f19b779eec1930205f26ee289c5de3a83a6469a81975402c5b88583f5ed7`。该次全量使用原准备脚本和额外核验。
- 第二台 393 CSS px，全新建库，使用改后的准备脚本，动画关闭。准备结束后额外 5 次读回均为桌面焦点且未锁。仅跑 `--suite reader --suite release-exit`，ANDROIDREADER、ANDROIDREL 均通过。未选的四组缺失，整表命令返回 1，只计专项。
- 在第二台休眠 1 秒和 7 秒后唤醒都未诱发锁屏。第一台在脚本第一次确认解锁后，单独注入休眠 6 秒再唤醒，真实系统读数依次为未锁、锁屏、未锁、未锁、未锁。脚本补一次关闭锁屏，重新取得三个连续样本才返回。两台临时 AVD 已停止并移除。
- `scripts/android_search_timing.py` 分别读取空查询与 `--nonempty`，按进程配对 IME 日志。共 4/4 正确命中并收栏。两次非空均先回焦，回焦至移层分别 13.6、91.2 ms，移层至按下 38.7、67.7 ms，移层时视口已恢复。首台 IME 仍在隐藏，次台已隐藏。严格非空 0/2。
- 测试 APK 退出 PID 4554、4836。两台 R8 分别为 7534、7877 和 2832、3170。六个均为 `EXIT_SELF 0`，追加按 PID 读取的崩溃缓冲均为空，主日志可读，未发现两类信号或目标图形异常标记。

### 旧 QA 包真机追加回执

Windows 端记录日期 2026-12-30。小米 2201123C，API 35，WebView 157.0.8103.50。[与上一轮相同的 Tap、Cold 包](./2026-12-31-phase1-reliability.md)版本码 98769，应用源码 `e9f5c31b7b85222f8c277b5b4437ae831eca8399`，探针 `78b485d1a2c9a74adbd5914d7e7ca5b2f5d1400b`。使用预热的单一连接，四次非空查询。未安装应用、改手机设置或接触日用资料。私人回执 `RSS-Reader-78b485d1-98769-replication.zip` 共 47,052 字节，SHA-256 `509bebebe839dcd8064baeebc10730133c1aef47db6c26100f680d8610562c93`。Mac 核验 34/34 文件，按原件逐轮重算触摸和退出，复核延迟记录与进程、任务归属。

| 输入 | 回焦至移层 ms | 移层至原始按下 ms | 移层至首次观测恢复 ms | 按下至回调 ms |
| --- | ---: | ---: | ---: | ---: |
| V1 中文 | 38.8 | 11.7 | 21.1 | 16.6 |
| V2 拉丁 | 48.4 | 3.7 | 3.9 | 15.8 |
| V3 中文 | 41.9 | 6.8 | 1.8 | 13.1 |
| V4 拉丁 | 46.5 | 4.8 | 1.2 | 7.2 |

4 次搜索层移除时视口高 520 CSS px，触点回调均为约 818.18 CSS px，IME 仍在隐藏。均先回焦、移层后按下、可信触摸和 click 命中原段、双栏收起。V1 和 V2 的输入时间早于首次观测到恢复，不能证明回调时仍收缩。普通 4/4，严格输入 0/4。此前 8 次单独保留。

Cold 直接退出 22937、23943，后台恢复再退出 24589、11630。后两轮均为同任务、同 PID 的 HOT 恢复。四轮 `EXIT_SELF 0`，1,506–1,510 ms 复查一致。每组返回后另等约 6.5–6.9 秒按 PID 复核，未见崩溃或目标图形标记。

### 手工验收

H01 VoiceOver、H02 NVDA、H03 TalkBack、H04 Orca、H05 物理边缘手势、H06 实体键盘和中文输入法均未执行，0/6。

## 结果

本地刷新优化完成。正式 Web 与 Android 的证据限于上述候选与组合。未跑当前版本的实体手机、三桌面原生界面、独立 Pages 演示、六端整表或远端 CI。真机旧包不计入候选。此记录不作为发布批准。

## 风险与后续事项

- B08 无合格严格窗口输入，不能判为已修。下一步在另一套已隔离的 WebView 上复用同一非空查询、原段和指针轨迹，继续保留移层、原生时间、回调高度、IME、点击与双栏变化。若有合格漏收栏，先保留成功对照和最小失败用例。
- [历史信号](./2026-12-27-android-input-feedback.md)继续分开看。PID 20213 的 RenderThread / libhwui / destroyFunctor+76 / 0x40 在 +149 ms，图形标记来自旁线程。PID 3187 的 Thread-6 / libwebviewchromium / 0x0 在 +915 ms，标记来自故障线程。下次按同一 PID、TID、模块、地址和退出后时间比对，不能用 EGL 警告单独归因。
- 备份首要场景确定为 Android 与桌面 CLI 互通，已有资料需要合并。冲突处理、恢复切换和回退须先讨论，未增加产品代码。

## 给下一位 Agent 的备注

本机忽略目录 `target/refresh-0deda757/` 下，`pairs/` 放时间原件，`workspace-final.log`、`wasm-final.log` 放全量结果。Web 看 `web-verified/`、`web-retry/`、`web-combined/sources.txt`。Android 首轮看 `avd-test/focus.log`、`avd-test/lock.txt`，其后看 `avd-verified/`、`avd-cold/`、`keyguard-first-avd.log` 和私有的 `field-replay/`。不要把后续测试脚本提交当成 APK 或网页构建 SHA。
