# v0.5.3 合并候选审阅与六端验收

- 日期：2027-01-02
- 作者 / Agent：Codex
- 分支：`codex/release-v0.5.3`
- 当前 HEAD：`b180c9859c7452b305d05707d9a9ec5832aebff0`（记录提交前）
- 相关 commit：`cac9c444`（#96 合入主线）、`c5b92e71`（Android 验收）、`13763d66`（版本）、`96b2a64b`（#97 测试合并提交）
- 相关 tag / release：对照 [v0.5.2](../releases/v0.5.2.md)，[v0.5.3](../releases/v0.5.3.md) 尚未打标签
- 状态：`validated`（候选自动化）

## 工作摘要

将 [#96](https://github.com/Develata/RSS-Reader/pull/96) 转为 Ready 并合并，在合入后的 `origin/main` 上整合 Android 验收修复与 v0.5.3 准备，推送独立分支并开出[草稿 #97](https://github.com/Develata/RSS-Reader/pull/97)。[核验数据](../testing/evidence/2027-01-02-v053-review.json)分别固定主线和 PR 的提交、文件树、工作流轮次、归档摘要与实测值。

## 影响范围

- 产品相对 v0.5.2 的变化集中在 [#95 缩窗时列表释放侧栏](./2027-01-01-directory-resize-review.md)和 [#96 Android 窗口变化时保持 Activity](./2027-01-01-android-window-resize.md)。明确要求固定侧栏的主题仍可使用侧栏。系统因内存不足收回进程仍属独立情形。
- #97 相对主线只涉及版本、锁文件、Android 自动化驱动、测试、CI 接线及文档。八个工作区包统一为 0.5.3。对照 v0.5.2，外部依赖、八个 crate 的源码、迁移、签名与发布工作流未变。覆盖正式 Web、Pages、macOS、Linux、Windows、Android，Docker 仅验 #96 合入后的主线。

## 关键变更

- #96 合并前复核基线 `afa17d81`、分支头 `7625d60f` 与合并候选 `fb98065a`。实际合并提交 `cac9c444e1f42dd5239328581b077d94a80ca6ab` 的父提交与预期一致，文件树与原候选相同。原 PR 前两轮 B05、B02 的失败保留在[上轮记录](./2027-01-02-android-acceptance-stability.md)。
- 从该主线合入本地准备提交 `2d04551d`，两条历史完整保留。#97 测试提交 `96b2a64bfa4fc5ff35ec2922a4b818aca5fdc964` 的父提交依次为 `cac9c444` 和 `b180c985`，文件树 `4329d714d57b1c325a6d7a693cbd1b53021ad87f` 与送审分支头一致。
- B02 仅在有效前台清单暂缺恢复中的 Activity 时，间隔 100、200 ms 补读。恢复后校验原进程、前台与焦点窗口。三连按只派发一组。B05 丢弃失败的部分输出，静默退出码 1 或 255 须另行证实设备离线，重读前检查原进程、前台和 WebView 焦点。两条路径都不重放输入或设置写入。旧候选故障注入仅用于解释测试设计，未折入本轮成绩。

## 验证与验收

### 自动化验证

- 本地 `b180c985` 使用 Rust 1.101.0、Dioxus CLI 0.7.9、Node 22.24.0 和 Playwright 1.64.1。执行 `cargo fmt --all --check`、`cargo metadata --locked --no-deps --format-version 1`、`cargo clippy --workspace --all-targets --locked -- -D warnings`、`cargo test --workspace --locked --no-fail-fast`，原生与分包 23 组、Android 和 Wasm 21 组、工具 22 组通过。工作区忽略项未计入通过。对比锁文件只更新 8 个内部版本，Android 版本码从 502 增至 503。
- `node --test scripts/browser/android_{input_guard,task_state,installed_relaunch,host_capture}.test.cjs scripts/browser/reader_capture_probe.test.cjs` 49/49（含新增 8 项），触摸与生命周期 46/46。执行 `scripts/test_prepare_android_bundle.py`、`scripts/test_ui_feedback_matrix.py`、`scripts/test_ui_matrix_summary.py` 和 `scripts/native_ui/test_android_field.py`，均通过。
- 主线 `cac9c444` 的 [CI](https://github.com/Develata/RSS-Reader/actions/runs/53199632574) 19/19，[Pages](https://github.com/Develata/RSS-Reader/actions/runs/53199632584) 构建与部署通过。线上入口与 Wasm 均返回 200，摘要与部署原件相同。[Docker](https://github.com/Develata/RSS-Reader/actions/runs/53199632585) 4 个任务通过，条件任务 `build-package / native` 跳过。主线独立重判 60/60。
- #97 的 [CI](https://github.com/Develata/RSS-Reader/actions/runs/53202654953) 在同一候选上首轮 17/19，第二轮只复跑失败的 Android 与汇总任务，终态 19/19。[Pages](https://github.com/Develata/RSS-Reader/actions/runs/53202654926) 首轮构建和冒烟通过，部署按 PR 条件跳过。
- 下载每轮归档，比对工作流 ID、分支 SHA、大小、SHA-256 与回执中的构建提交。使用各提交的 `python3 scripts/summarize_ui_matrix.py --ci --commit <sha> --evidence <dir> --output <json>`，用 `cmp` 比对远端汇总，再去掉 `--ci` 并加 `--pages <run-dir>`。#97 两轮 CI 重判 57/59 和 59/59，均与当轮原件逐字节相同。含 Pages 分别为 58/60 和 60/60。全量结果按宿主取同一 SHA 的完整回执。

| #97 自动化 | 通过 | 实际见证 |
| --- | ---: | --- |
| 正式 Web | 40/40 | CSS 19 项、筛选布局 53 个样本。390 px 首次回调仍报告 rail 时，侧栏预留与横向溢出均为 0 px，稳定后为抽屉。另验强制侧栏 |
| Pages | 1/1 | 同 SHA 静态包冒烟 |
| macOS | 2/2 | 26.7.3 ARM64 WKWebView，目录开合与回焦，重进读回新主题，其他设置不变 |
| Linux | 2/2 | x86_64 WebKitGTK，键盘、浮层、阅读与两次文件面板 |
| Windows | 4/4 | 同一 EXE 21 条断言通过，返回和阅读覆盖 1280、390 CSS px。文件面板布局 0409，选中含中文、空格和括号的路径并重开核对 |
| Android | 11/11 | API 35 Google APIs x86_64，WebView 124.0.6367.219。整组采用第二轮。B02 三连按只采集一次，811.3 ms 回到列表。B05 选区和粘贴均为 Reading，未触发离线重读 |

### 首轮 B01、B02 的失败边界

[首轮 Android 任务](https://github.com/Develata/RSS-Reader/actions/runs/53202654953/job/164755308093) 的返回套件在编辑保存保护通过后、首次采集发键前终止。PID 2818 仍在，前台为 `com.android.systemui/.logcat.LogAccessDialogActivity`。同套件 B01、B02 均按失败计，不能推断发生了两次产品故障。将记录的前台行与 PID 代入 `sendSystemBack` 重放，普通返回和三连按均只查询 PID 与 Activity，未等待、未发键。没有自动点击系统确认框或放宽输入归属。

该轮 SQLite 写锁助手输出 `LOCKED`、`RELEASED`，返回 0，标准错误中含 `FORTIFY: pthread_mutex_lock called on a destroyed mutex`。应用 PID 的 crash 缓冲为空。现有回执不含弹窗请求方、助手线程栈或对应的进程退出详情，无法确定两者的因果关系。[第二轮](https://github.com/Develata/RSS-Reader/actions/runs/53202654953/job/164758657655) 的脚本摘要相同，使用同一构建产物，助手标准错误为空。

在第三台隔离 ARM64 模拟器上，安装测试包后保持应用进程未启动。用同一份 100 篇文章的夹具和本地 ARM64 助手，通过 `adb shell -T run-as` 重复锁定和释放 120 次。120 次返回 0，均无标准错误，资料库 SHA-256 不变。该试验未覆盖 x86_64、应用并发保存或系统弹窗触发条件。

### 同一候选的 ARM64 补验

- 在独立检出 `96b2a64b` 运行 `dx bundle --platform android --package rssr-app --target aarch64-linux-android --release --locked --debug-symbols false`，用 `scripts/prepare_android_bundle.py --release-tag v0.5.3`、`scripts/native_ui/android_package.py` 制备两包。`aapt` 读回 0.5.3、503 及 Manifest 引用的 `0xc0000da0`，`apksigner verify` 通过。仅用隔离模拟器和测试签名。
- Android 15 ARM64、WebView 124.0.6367.219。空库 R8 包从 1200×1600 缩至 390×1600，前后均显示文章入口，PID 2395 不变，无对应 Activity 重建或异常退出。测试宿主用隔离资料库与 20 px 根字号，宽度从 1200 依次切换到 390、1200、320、1200、1000、1001、720、1200。每次窄屏首次及稳定布局均无溢出。搜索词 `Directory 72` 和文章 `Directory 72 Alpha 09/02` 分别往返 390 与 1200，PID 2761 与页面标记均不变。
- 在另一台全新模拟器运行 `python3 scripts/native_ui/host.py android` 完整 11/11，不计入远端分数。B02 一次采集、651.4 ms，B05 选区和粘贴一致。B07 期间系统界面树三次返回空根节点，驱动重新采样后，重复导入、离页旧结果、重试和保存重进均通过。创建 AVD 时工具报告无法加载系统镜像中的 `devices.xml`，随后均通过系统就绪和目标身份检查。
- 用 `scripts/android_search_timing.py` 加载各轮原始事件及 IME 日志。#97 远端两轮和本地 ARM64 三组各有空、非空查询各一次，6 次正文点按均成功。非空查询均先回焦，搜索层移除至按下分别 676.6、481.7、491.5 ms，视口均已恢复，严格窗口 0/3。三组测试各核对 4 个退出记录，均为 `EXIT_SELF`、状态 0。未捕获两类历史 SIGSEGV，未新增实体手机证据。

### 手工验收

按用户要求暂缓，[H01–H06](../testing/release-ui-coverage-matrix.md) 共 0/6。H01 VoiceOver、H02 NVDA、H03 TalkBack、H04 Orca、H05 实体边缘手势与安全区、H06 实体键盘与中文输入法均未执行。

## 结果

候选审阅未发现阻塞 #97 合并的产品问题。发布门槛尚未全部满足。远端 #97 保持草稿，尚未打 v0.5.3 标签。最新正式版本仍为 v0.5.2。

## 风险与后续事项

1. 合并前复核分支、主线、合并候选和未解决审阅。获准合并后核对实际主线的父提交与文件树，等待主线 CI、Pages、Docker 并重判六端。若候选变化，重新确定受影响的验收范围。
2. 再遇日志访问框，记录弹窗的请求包、时间与助手 PID、退出详情，保留应用与助手各自的崩溃缓冲。禁止向未知前台发键。真机 B08 严格时间窗口及两类历史崩溃继续单列，出现可复现的触摸丢失、异常退出、重开白屏或数据损失时重新审阅。
3. 打标签与发布需另行授权。正式产物生成后核对各平台附件、签名连续性、v0.5.2 覆盖升级和资料保留。当前主线部署仅覆盖 #96。

## 给下一位 Agent 的备注

- 先核对 [#97](https://github.com/Develata/RSS-Reader/pull/97) 的远端引用。本文和核验数据留在本地记录提交，不属于送审 SHA。PR 说明已同步复跑结果。临时检出与本次三个 AVD 均已回收，保留原工作树。
- 本机 `target/v053-integration-0102/` 下的 `main/`、`pr-attempt1/`、`pr/` 各自保留归档、汇总和重判结果，`arm-android/`、`resize-native-*/`、`r8-*/` 保留独立 ARM64 实测。复算先看 `replay.sh`、`audit.py`、`details.py` 和 `more.py`，其中 `--ci` 要指定对应的 `GITHUB_RUN_ID`。不要将临时 APK 当成正式包。
