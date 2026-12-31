# 第一阶段回归与 Android 设备复验

- 日期：2026-12-31（Mac，UTC+8）
- 作者 / Agent：Codex
- 分支：`codex/phase1-regression-reliability`，复用原工作树
- 当前 HEAD：`09bdb460178b08e1ee1eeb89ddfc5d15bbd66a1a`（交接文档提交前）
- 相关 commit：`bf27d113` 筛选、`1153f904` 备份夹具、`0bc466b8` 刷新测量。`09bdb460` Android 判定用例。本文随文档提交。
- 相关 tag / release：基于 `main@8d3b18e565360f1317aa4c6d2a154f8a50898ff8`，v0.5.1 后只有发布文档与证据更新
- 状态：`validated`（仅下列本地范围）

## 工作摘要

复现来源筛选空样本和 macOS 备份测试在建库阶段超时，修正测试，保留产品行为。分别复验主线 Android 模拟器和已安装的旧版真机 QA 包。没有重现正文点按漏收栏或两类 SIGSEGV，严格窗口仍缺合格输入。

## 影响范围

- 测试涉及正式 Web 的 CSS 外壳验收、CLI 与 infra 备份夹具、刷新开销测量和 Android 时序反例。
- 更新[维护状态](../current-status.md)、[待办](../maintenance-backlog.md)与设计索引。Scoop 只核对清单。未改产品、计时器、发布流程、判分器、版本或数据库迁移。
- 未执行全平台发布验收。以下结果分别绑定各自的构建与设备。

## 关键变更

### 大量来源筛选

旧样本先保存 123 个 URL，随后 `serve_feeds_from` 改写夹具地址。正式 Web 实读按钮“已选 123 个”，总数 0、卡片 0，旧布局检查 48 组仍通过。新样本在 124 个实际来源中用复选框取消 Alpha 和 Extra 124，再勾回 Alpha。先核对 72 → 60 → 72 篇、122 → 123 个来源、第一页 50 张卡片且首张可见，再检查布局。这也排除了始终显示全部文章的假通过。

[筛选用例](../../scripts/browser/css_shell/filter_layout.cjs)共 53 组。大量来源在 20 px 下检查 1200、390、320，32 px 下检查 1440、320、375、390、601、1024 CSS px。核对计数单行、箭头与四个图标不重叠、工具栏和页面无横向溢出。单独运行 CSS 外壳 19/19。

### 备份测试中断

macOS 27.3 arm64 默认临时目录，原 CLI 1/4，3 次 `padding: Interrupted`，套件 60.57 秒。原 infra 16/19，3 次在 `Library::seed` 超时，套件 60.72 秒。CLI 的复制进程尚未启动，infra 也停在准备库。进程采样落在 SQLite WAL 写入，接近 [60 秒事务时限](../../crates/rssr-infra/src/store/options.rs)。同一批旧测试二进制在独立 APFS 稀疏磁盘映像上两轮均 23/23。可定位到夹具对单次大事务吞吐的依赖，尚不能确定默认卷为何变慢。

[CLI](../../crates/rssr-cli/tests/test_backup_process.rs) 仍写 65,536 行，每行 1 KiB 随机内容，每批 2,048 行，显式关闭库后再起子进程。[infra](../../crates/rssr-infra/tests/test_library_backup.rs) 仍通过生产刷新接口写入，每批最多 500 篇，核对 5,000 篇和全部正文长度。复制时强杀、取消、并发发布、清理和超时断言保持有效。

| 修正后 | CLI 4/4 | infra 19/19 |
| --- | ---: | ---: |
| 默认临时目录第一轮 | 106.67 s | 31.53 s |
| 默认临时目录第二轮 | 93.71 s | 26.70 s |
| 独立 APFS 第一轮 | 4.54 s | 1.86 s |
| 独立 APFS 第二轮 | 3.47 s | 2.52 s |

[刷新写入测量](../testing/evidence/2026-12-31-refresh-writes/README.md)另列两轮原始样本与口径。不能拿较快的测试卷预测日用磁盘耗时。

### Android 真机

Windows 端 2026-12-30 记录，Xiaomi 2201123C，Android 15 / API 35，WebView 157.0.8103.50。先前后台页面 CDP 超时的尝试未发送输入。设备端核对隔离数据副本、WAL 和 6 源 100 篇合成夹具，恢复原任务到前台后连接成功。只操作已有 QA 包，未安装或修改系统设置。

- 旧 QA 应用 `e9f5c31b7b85222f8c277b5b4437ae831eca8399`，versionCode 98769。探针 `78b485d1a2c9a74adbd5914d7e7ca5b2f5d1400b`。这批结果不能用于当前主线签名升级或主线真机验收。
- Tap SHA-256 `c11fc8ef716cce5ff31d902c13031ec672205eeaa668c4be33646dfce6ef198e`，Cold SHA-256 `7eaf8d7349b554c1c8cfe1f15c7d71970f894e2eaf42dbec316bfb0be6b7772e`。
- 私人回执 `RSS-Reader-78b485d1-field-98769.zip`，70,004 字节，SHA-256 `f3441cc54d6aed9c58cf48be27e57e10fd07077655e31f44e7ae0f79e815b54a`。Mac 逐文件核对 38/38，分别用 `android_installed_relaunch.verify` 和 `scripts/android_search_timing.py` 重算 4 轮退出和 8 次点按，与原始结果一致。原始系统全量日志不在包中。

Tap 同一进程 15008，使用 CDP 插入非空查询，按 Esc，先回焦再移除搜索层，再发一次触摸。八次输入法均在隐藏，移层时视口高 520，按下回调均为 818.18 CSS px。按下、抬起和 click 均命中原段，遮挡为空、滚动差 0，每次双栏同步收起，click 后观察 855.3–1079.2 ms。下表单位均为 ms，恢复列取第一次观察到恢复的事件，相同时间轴从移层起算。

| 轨迹 | 输入 | 回焦至移层 | 移层至首次恢复通知 | 移层至按下时间戳 | 按下至回调 |
| --- | --- | ---: | ---: | ---: | ---: |
| V1 | 中文 | 53.6 | 4.0 | 6.7 | 21.3 |
| V2 | 英文 | 57.9 | 5.0 | 4.1 | 11.7 |
| V3 | 中文 | 52.0 | 2.8 | 5.8 | 13.3 |
| V4 | 英文 | 49.5 | 3.0 | 6.0 | 5.4 |
| V5 | 中文 | 46.7 | 2.1 | 5.9 | 16.0 |
| V6 | 英文 | 48.5 | 3.3 | 2.8 | 13.5 |
| V7 | 中文 | 50.2 | 11.9 | 8.8 | 6.7 |
| V8 | 英文 | 48.5 | 3.7 | 3.0 | 5.6 |

V2、V6、V7、V8 的按下时间戳早于恢复通知，回调晚于通知。全部轨迹的回调都比通知晚 3.6–24.0 ms。主机收到门禁通知到发出触摸只用了 0.028–0.129 ms。常规 8/8，严格输入 0/8，未出现合格输入下漏收栏。扩充[时序反例](../../scripts/test_ui_feedback_matrix.py)覆盖通知在按下时间戳前后两种顺序，均须拒绝严格输入。不能据此反推视口实际恢复帧。

Cold 直接退出 PID 20910、29268，后台恢复后退出 PID 29694、22198。后两次均在原任务、原进程 HOT 恢复。四轮均为 `EXIT_SELF 0`，1,505–1,508 ms 后再查退出记录一致，同 PID 崩溃缓冲为空。

### Android 模拟器

主线 `8d3b18e5`，独立 Android 15 ARM64 AVD，WebView 124.0.6367.219，393 CSS px。使用 JDK 21 完成打包，初次 JDK 25 构建在 Gradle lint 阶段中断。测试版本号由 `prepare_android_bundle.py --release-tag v9.87.65` 生成。调试测试 APK 与本地非调试 R8 APK 的 SHA-256 分别为 `2e0869cac2476f611fdd8a2fed8a7d9e9374201cd80b7a08c7606c0a6f504a1f`、`5190a60465a5cdb85553e334ffd73dc516d286e8a49cb4a60666c4216df03e0b`。

- `scripts/native_ui/host.py android` 全量 B01–B11 通过。另在系统动画倍率 1 下只跑 reader 和 release-exit，两份专项回执均通过。第二轮的整表命令因未选其他组返回 1，仅计专项。
- 两轮各 1 次空查询和 1 次非空查询，4 次均命中并收起双栏，按下时视口均已恢复。开启动画后的非空查询仍在 IME 隐藏过程中，回焦至移层 12.7 ms、移层至按下 19.8 ms。严格非空 0/2。
- 两轮 R8 的退出进程 6091、6432、7116、7464 均为 `EXIT_SELF 0`。没有发现与两个历史信号匹配的崩溃。独立 AVD 已停止并移除。

## 验证与验收

### 自动化验证

- `cargo fmt --all --check`、`cargo clippy --workspace --all-targets --locked -j 4 -- -D warnings` 通过。仍有已存在的工作区 `getrandom` 未用和 `block 0.1.6` 未来兼容提示。
- `cargo test --locked -p rssr-cli --test test_backup_process`、`cargo test --locked -p rssr-infra --test test_library_backup` 对应的测试二进制用 `--nocapture` 逐轮独立运行，见上表。全工作区在隔离 APFS 卷指定 `TMPDIR` 和 `RUST_TEST_THREADS=3`，`cargo test --workspace --locked --no-fail-fast -j 4` 共 1,485 通过、0 失败、9 忽略，单独测量项另计。测试卷已卸载。
- `node --test --test-concurrency=2 --test-timeout=30000 scripts/browser/*.test.cjs scripts/browser/*.test.mjs` 109/109。`scripts/test_ui_feedback_matrix.py` 62/62、`scripts/test_ui_matrix_summary.py` 7/7、`scripts/native_ui/test_android_field.py` 15/15。矩阵静态核对 66 条定义、89 个入口。
- 正式 Web 使用 Node 24.24.0、Playwright 1.64.1、Chrome 159.0.8154.113、dx 0.7.9。首轮误设发布包构建标识 `git-8d3b18e5…`，本地矩阵按约定拒绝，未改回执。固定 `0bc466b8518fcebc6be5603019f01ccf9fe3aaa6` 后取消该环境变量，用 `dx bundle --platform web --package rssr-app --release --locked --debug-symbols false` 和 `cargo build --release --locked` 重建同一版本的页面、服务器和夹具。按 CI 分独立端口运行 `scripts/run_ui_workflows.sh workspace` 与 `scripts/run_server_web_regression.sh` 的 default、amethyst-glass、theme-matrix、feed-smoke、acceptance --long 五组。首次并发启动器碰到 zsh 只读变量，废弃其输出，用 Bash 新建目录复跑。
- `python3 scripts/check_ui_feedback_matrix.py` 分别以 Web 和 Android 的完整构建 SHA 重判，正式 Web 40/40、主线模拟器 11/11，与各自原始汇总逐字节一致。Web 回执 SHA-256 为 `ea2f2dd56bfdac91438da34d560b777e49780013ca535a8b36788e7956b0ea1e`，模拟器回执为 `1d1a34dd5d3bf5438fda81189767e9f4fdce8910050ec575a3a4837aecc1fc05`。

### 手工验收

H01 VoiceOver、H02 NVDA、H03 TalkBack、H04 Orca、H05 手机边缘操作、H06 实体键盘与中文输入法均未执行。CDP 插入文字不能证明系统输入法组词、候选窗或实体按键行为。

## 结果

本地测试与证据交接。未推送、合并、发版或触发远端工作流。Pages、macOS/Windows/Linux 原生 UI 及 Android 正式包真机覆盖升级本轮未验。未操作真机日用资料库。

## 风险与后续事项

- B08 按[同一轨迹准入条件](../testing/android-field-packages.md#重判非空搜索)保留非空输入、按钮回焦、移层、无阻挡、按下视口、IME 区间、直至 click 的原段命中和双栏变化。下次优先固定同一候选与输入，对照不同现有 WebView 环境的回调交付延迟。若严格输入成立而双栏未隐藏，立即保留首份样本和同条件成功对照，再缩减失败用例。
- [旧 SIGSEGV 证据](./2026-12-27-android-input-feedback.md)中，PID 20213 的 RenderThread 在 `libhwui.so destroyFunctor+76` 访问 0x40，销毁后约 149 ms 收到信号，图形异常记录在另一线程。PID 3187 的 Thread-6 在 `libwebviewchromium.so` 访问 0x0，约 915 ms 后收到信号，图形异常在同线程。两个根因均未确认。出现新信号时分别对齐 PID、TID、系统退出记录、销毁事件、主日志和崩溃缓冲，保留首个失败与同包正常退出样本。
- 完整资料库备份与恢复仅讨论范围。不要将本次测试准备改进扩大为图形界面或覆盖恢复已上线。

## 给下一位 Agent 的备注

Mac 保留本轮局部回执于忽略目录 `target/phase1/`。正式 Web 看 `web-verified/`，主线 AVD 看 `avd-test1/`、`avd-motion/`，真机复核看 `field-replay/`，备份用例看 `base.time`、`apfs.time`、`batch.time`、`confirm.time` 和 `newapfs.time`。复验时向判分器显式传入各构建完整 SHA，不能用后续文档提交代替。
