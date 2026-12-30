# 全文订阅容量、内存与失败恢复

- 日期：2026-12-31
- 作者 / Agent：Codex
- 分支：`codex/phase1-regression-reliability`，原检出单工作树
- 当前 HEAD：`736e143eeb65474c523b19f3cd442356ed7dcb2e`（本文提交前的产品与测试候选）
- 相关 commit：对照 `3138ee42747d5b59beb464fca66c2f138b1440e1`，中间 `09ce2643` 仅记录上一轮实测
- 相关 tag / release：远端 `main@8d3b18e565360f1317aa4c6d2a154f8a50898ff8`，v0.5.1 指向 `43fc2aa1295c90f28c51a483d75bc3f67a5d0df9`，未改动
- 状态：`validated`（本地已执行项，六端自动化 58/60）

## 工作摘要

正常的 144 篇历史全文订阅解压后为 8,424,086 字节，超过旧上限 35,478 字节。先在隔离测试中复现，再把添加和刷新共用的响应上限改到 32 MiB。超过 8 MiB 分批处理。网页发现和图片队列保留各自限制。见[容量对照、场景及证据摘要](../testing/evidence/2026-12-31-feed-response/README.md)和[上一阶段](./2026-12-31-refresh-directory-quality.md)。

## 影响范围

- 模块：`rssr-infra` 内的 `feed_body`、订阅探测、刷新适配器、HTTP 客户端和归一化。只调整传输与处理预算，不更换应用层的订阅流程。
- 平台：桌面、Android、CLI 和正式 Web 服务器。Pages 沿用预抓取快照和共享归一化。
- 额外影响：中英文 README、用户指南、前端命令说明与[资源预算](../design/reader-processing-budgets.md)。无数据迁移、依赖变更、可见布局调整或部署变更。

## 关键变更

1. 先更新约定。旧实现对合成 144 篇全文样本报告新增 0 篇，新增回归用例先失败。公开历史全文也在旧版 CLI 和正式 Web 上复现。另用只放宽到 64 MiB 的对照副本测四源内存。
2. 解压后与转为 UTF-8 后各自检查，已知长度提前拒绝，实际字节持续计量。有效 UTF-8 移交原缓冲，其他编码分块转换。保持 BOM、响应头和 XML 声明的优先级。归一化移动已有正文，避免再复制一份。
3. 进程内只有一份大响应能继续越过 8 MiB。名额与正文一并交给添加及刷新适配器，解析完毕释放。在取得解析名额前等候，直接复用请求起始时刻的 120 秒期限，取消和错误也释放。成功解析的旧式订阅可以使用错误标注的 HTML 类型，真正扫描网页时仍限 8 MiB。
4. 图片队列 256 KiB 只计每个订阅任务的候选元数据。该样本 144 条直接入队计费 48,528 字节。后台图片文件单张 3 MiB，阅读按需单张 6 MiB。未改图片限制、地址策略、重定向策略、HTML 清洗或解析结构检查。

## 验证与验收

### 自动化验证

- `cargo fmt --all --check`、`cargo clippy --workspace --all-targets --locked -- -D warnings`、`cargo test --workspace --locked --no-fail-fast` 与 `cargo test --workspace --release --locked --no-fail-fast` 均通过。Debug 和 release 各 1,518 项通过，另忽略 14 项。排除一个子进程重复打印的测试。八个包分开测试及 Clippy 均通过。Android ARM64 应用及 CLI 交叉检查、应用 Clippy、正式 wasm 与 Pages 组合检查通过。
- `cargo test --locked -p rssr-infra --lib feed_body::` 9/9。`cargo test --locked -p rssr-infra --test test_feed_response_limits --test test_library_feed_response_limits --test test_library_subscription_discovery --test test_subscription_discovery` 16/16。覆盖等于上限、多一个字节、提前拒绝、分块、压缩、转码、等待与取消、错误 MIME、超限后的正文与历史保留。Windows 对这 25 项也独立通过。
- `python3 scripts/check_rule_boundary.py entries entries_state reader feeds settings --target-dir target` 154 项通过、忽略 1 项。Python 100 项、Node 65 项、wasm runner 10 项、release-ui 4 项和 27 个黑盒用例通过。Chrome 159 跑完 14 组 wasm 契约共 125 项。
- `python3 docs/testing/evidence/2026-12-31-feed-response/verify.py` 校验 74 条 CLI、38 条操作、10 条 Android 边界和 5 条队列样本。隔离副本中分别改动 CLI 篇数、超限后的内容摘要、恢复时的提示、总篇数和成功时间、Android 新增提示、队列计费。即使重算文件摘要，七个反例也都被拒绝。
- 两组证据通过目录内 `.gitattributes` 固定 CSV 为 LF。Mac 使用临时 Git 索引和 `core.autocrlf=true` 重新检出，22 份 CSV 均为 LF，两份 `verify.py` 转为 CRLF 后仍可用 `python3 -O` 独立通过。回收临时测试磁盘后再分别重判 `3138ee42` 和 `736e143e`，两组矩阵均与各自原件逐字节一致。
- `scripts/run_ui_workflows.sh workspace` 以及 `scripts/run_server_web_regression.sh` 的默认回归、指定主题、长验收、主题矩阵、订阅冒烟均通过。使用固定 release 构建、回环 HTTP、独立账号及资料库。新增场景分别从近期源、历史全文和三源组合开始。旧版三源复现“没有新文章，部分订阅失败”。新版在同样输入下新增 130 篇，再次刷新没有重复文章。超限后读回内容、已读、收藏和上次成功时间未变，恢复后能再次成功和阅读。
- Android 在同一隔离原生测试包完成相同的近期到全文操作。Web 与 Android 的 144 条文章和标记摘要、重开文章的可见正文摘要均相同。另用 1 个和 4 个各 32 MiB 的源测试，两轮后停进程，按源读回 SQLite，每源 588 篇，`quick_check` 均为 `ok`。
- 四源混合试验包含暂停传输、gzip 解压超限、正常短源及正常全文源。约 0.75 秒已从库中读到短源新增文章。整轮约 30 秒结束，成功源共新增 131 篇，失败源保留旧记录。下轮四源全部成功。

### 同一候选的矩阵

`python3 scripts/summarize_ui_matrix.py --commit 736e143eeb65474c523b19f3cd442356ed7dcb2e` 在 Mac 汇总五端回执。矩阵因缺 macOS 两项返回非零。以下只计标准驱动取得的回执，专项操作另列。

| 平台 | 结果 | 证据与边界 |
| --- | ---: | --- |
| 正式 Web | 40/40 | Chrome 159.0.8154.113，含目录顺序 26/26。独立重判一致 |
| Pages | 1/1 | 2 个真实源、6 篇快照，阅读、深链、刷新重置和禁用写入检查通过。未部署 |
| Linux | 2/2 | Debian 12、WebKitGTK 2.50.6、Rust 1.100.1，容器内非 root 原生窗口。相关 Rust 测试 643 项通过，9 项忽略 |
| Windows | 4/4 | Windows 11 26H2、WebView2 159.0.4402.78，21/21 断言。Mac 校验 48 个文件，标准及中文 W03 补测重判在规范换行后与原回执相同 |
| Android | 11/11 | ARM64 API 35 隔离模拟器、WebView 124.0.6367.219，原生测试与退出包分别核验。首次返回前的首页 OCR 识别到单个标题和空库提示 |
| macOS | 0/2 | 会话锁屏，P03 目录浮层、P04 主题持久化未执行。仅核对候选构建和 6 源 72 篇的隔离库、设置读回及 SQLite 快速检查 |

### 手工验收

H01 VoiceOver、H02 NVDA、H03 TalkBack、H04 Orca、H05 实体边缘手势和 H06 实体键盘与中文输入法均按计划保留待验。此轮未安装或操作实体手机。

## 结果

- 四个 32 MiB 源的独立对照中，进程峰值中位数由 467.20 降至 348.61 MiB，耗时由 2.21 增至 2.43 秒。四个 64 MiB 源仅改上限时两次峰值均超过 825 MiB。32 MiB 是当前采用的折中。局部限额无法保证对任意输入的总内存或判定链接是否恶意。
- 本地可继续审阅。尚未推送、开 PR、合并、打标签、触发远端工作流或部署。线上效果须等服务器实际更新后另验。

## 风险与后续事项

- Windows W03 使用标准路径。英文 0809、中文 0804 的 Unicode 路径逐字读回、保存和重开均通过。中文补测有一次辅助聚焦失败，原记录保留，正式驱动通过，结束后前台和初始中文布局均已复原。上一候选的正斜线负例未在本轮重做。
- 自编 Web 专项首次使用含符号链接的临时目录，认证库无法打开。改为真实路径。第二次等待自动已读超时，改用明确的已读和收藏操作。Android 专项首轮直接通过 CDP 截图时连接断开，尚未请求订阅。该 PID 崩溃缓冲为空，事件记录显示由夹具停止。改用仓库的 `captureAndroidScreen` 在系统截图前后核对同一 PID 和 WebView，再从空库完整重跑。两类失败均未计为通过。
- B08 标准组和开动画的独立诊断组各测非空、空搜索一次。4/4 命中并收起一次，2 次非空均先回焦。诊断组非空搜索在按下后 102 ms 收到 IME 隐藏完成，但按下时视口未收缩。严格窗口 0 次。该组只选阅读套件，B08 本项通过，其他项缺失造成整体返回非零，未混入正式矩阵。
- 首页和退出包各 2 个 PID，均 `EXIT_SELF`、状态 0，两次复查崩溃缓冲和延迟日志无历史特征。追加场景的测试停止独立记录。两类 SIGSEGV 和 B08 的根因均未确认，真机仍需以同一轨迹对齐回焦、移除、视口、按下、命中、click 和两栏变化。低内存真机资源占用也待测。
- 既有提示仍在，涉及 Android 下未用常量 `LOCAL_DATA_DIR_NAME`、裸 wasm 组合的依赖提示和 `block 0.1.6` 的未来兼容性。未为本次调整屏蔽警告。

## 给下一位 Agent 的备注

- 本机 `target/quality-736e143e/` 下的 `matrix-summary.json`、`local-ci/`、`host-pins/`、`linux-qa/`、`windows-qa/`、`avd-verified/`、`avd-frame/`、`feed-ui-*/`、`feed-android-*/`、`limit-*/`、`mixed-progress/` 和 `macos-preflight/` 保留原始记录。`reproduction/` 下有 45 份测试源文件及 SHA-256 清单。对照输入、命令行及专项脚本在 `target/quality-3138ee42/feed-size/`。样本与构建身份见 [samples.json](../testing/evidence/2026-12-31-feed-response/samples.json)。
- 在同一候选的干净源码副本中，桌面解锁且没有日用实例占用时，按 `.github/workflows/ci.yml` 的 macOS 步骤运行 `python3 scripts/test_macos_ui_workflows.py --output target/ci-native-ui/macos`，再用 `check_ui_feedback_matrix.py --profile macos` 及 `summarize_ui_matrix.py` 重判。不要把不同提交的回执拼在一起。
