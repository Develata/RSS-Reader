# 刷新、列表与阅读图片的对照验收

- 日期：2026-12-31
- 作者 / Agent：Codex
- 分支：`codex/phase1-regression-reliability`，在原检出工作
- 当前 HEAD：`736e143eeb65474c523b19f3cd442356ed7dcb2e`（交接提交前）
- 相关 commit：从 `195113d2dd3412e9979b41397b3024590397ab5e` 开始，下述验收固定 `3138ee42747d5b59beb464fca66c2f138b1440e1`，测量归档 `09ce2643`
- 相关 tag / release：无。已发布版本仍为 v0.5.1
- 状态：`validated`（下列已执行项，自动化 58/60）

## 工作摘要

接续[重复写入对照](./2026-12-31-refresh-unchanged.md)，减少刷新、列表重绘和阅读图片处理中的重复工作。修正预算回退阻塞重试、旧地址结果写回、测试夹具失去进程归属等问题。发布版本和这里的本地候选分开计算。[后续订阅容量调整](./2026-12-31-feed-response-budget.md)另有候选与实测。

## 影响范围

- 模块：`rssr-infra` 的 SQLite 写入及图片处理、`rssr-presentation` 目录规则、`rssr-app` 列表输入、正式 Web 测试与规则边界脚本。
- 平台：本地原生、正式 Web 及 Pages。未修改界面布局、交互、用户配置和资料库 schema。
- 额外影响：移除未使用的工作区依赖声明，五份特性树未变。没有修改现有标签、推送或触发远端工作流。

## 关键变更

- `434a6d20` 在事务内按实际新增计数，包括先确认 GUID 提升。去掉两次订阅总数扫描，正文相同时省去大字段绑定。哈希、票据及最后成功时间仍按刷新结果处理。
- `5974cccb`、`424c40d2`、`f75c646f`、`ae5b6200` 共享文章顺序和来源数据，只为可见目录和打开的筛选器创建所需标签。一次查询触发只采一次时钟，复用未变化的查询和位置输入。`e54f6e74` 清理依赖声明。
- `890c79bc` 至 `cd9735b7` 的显示预处理只记录与图片选择和改写有关的标签。输入改变后重取偏移，保留正文清洗。先计量转义后的替换输出再写入。同图多处嵌入仍受总量约束。图片事务只读必要字段，可以排除图片请求时推迟读取哈希。改写超预算时保留原始正文，允许以后重试。
- `3138ee42` 修复只改文章 URL 且响应省略正文时的图片归属。旧任务尚未开始请求时就跳过，已在途的后台和阅读按需任务都在写入事务中复核当前地址、代次、文章身份及来源正文。没有追溯重建历史缓存。
- `2b663776` 将大库夹具准备与浏览器导航分别计时，由宿主负责关闭准备进程。旧流程在 30 秒处超时。新流程慢盘对照用时约 180.54 秒，26/26 通过。暂停准备进程再取消后，没有晚到的服务进程。`d144cdad` 修复规则检查中跨特性编译产物被覆盖导致的 E0463，依次完成各特性组。

## 验证与验收

### 自动化验证

以下均为 `3138ee42`，对照组各自的提交见[样本说明](../testing/evidence/2026-12-31-refresh-directory/README.md)。主机 Apple M6、32 GiB、macOS 27.3，Rust 1.101.0，dx 0.7.9。

- `cargo fmt --all --check`、`cargo clippy --workspace --all-targets --locked -- -D warnings`、`cargo test --workspace --locked --no-fail-fast` 及 release 测试通过。Debug 和 release 各 1,512 项，另忽略 14 项。排除测试子进程的重复输出。八个包分开执行测试和 Clippy 也通过。
- Android ARM64 应用及 CLI 检查、应用 Clippy、正式 wasm、Pages 及独立 infra 组合通过。正式 wasm 不含 SQLite，Pages 使用内存仓储。`python3 scripts/check_rule_boundary.py entries entries_state reader feeds settings --target-dir target` 通过 154 项，忽略 1 项。独立程序比对 2,240 组目录和 3,402 组显示输出，一致。
- Python 100 项、Node 65 项、wasm runner 10 项、release-ui 4 项和 27 个黑盒用例通过。Chrome 159 上 14 组 wasm 契约 125 项通过。
- `scripts/run_ui_workflows.sh workspace` 和 `scripts/run_server_web_regression.sh` 覆盖工作区、长验收、默认及指定主题、主题矩阵、订阅冒烟。正式 Web 40/40，含目录顺序 26/26。Pages 新快照含 2 个订阅、6 篇文章，本地构建和浏览器冒烟 1/1。
- Debian 12、Rust 1.100.1、WebKitGTK 2.50.6，在容器内非 root 运行真实 Linux 应用，G01、G02 通过，相关 Rust 测试 623 项通过、9 项忽略。
- Windows 11 26H2、WebView2 159.0.4402.78，W01–W04 共 21/21，图片本地化 21/21。EXE SHA-256 `c5a9f4af2cc17e8a1707066f808383174dd953748d35266b88d2950ac6b498e3`。私有回执包 SHA-256 `e5c676032bedd045705360fe8d0c2b9e339f61d78819b3787cdd549e7a2fbc5e`。Mac 复核 58 个文件及判分，规范化换行后与 Windows 相同。
- W03 标准反斜线路径在英文 0809 和中文 0804 布局下均可选择、保存并重开。额外正斜线试验两种布局均超时。中文系统错误框保留了完整的 `/` 并称名称无效，未观察到 `、`，英文失败时的实际文本不确定。布局已回到中文，英文负例结束后无法确认前台窗口恢复。这个额外试验独立记录。
- Android API 35、WebView 124，隔离应用 11/11。API 36、WebView 133 补测阅读、首启及退出。见[触摸](../testing/evidence/2026-12-31-refresh-directory/android-taps.csv)和[退出](../testing/evidence/2026-12-31-refresh-directory/android-exits.csv)的独立记录。
- `python3 scripts/summarize_ui_matrix.py` 以同一提交重判 58/60。macOS 会话锁屏，P03、P04 未执行。模拟器、无界面测试和已有版本的成功记录不填补这两项。

### 手工验收

人工 H01–H06 均未执行。中文键盘布局切换不计为实体输入法验收。此次没有在实体 Android 上安装新构建。

## 结果

- 同一订阅已有 25 万篇、返回 100 篇旧文时，事务中位耗时从 21.911 ms 降到 0.699 ms。5,000 篇时间目录构造的峰值增量由 1,986,375 降到 421,742 字节。分项数据不含用户完整操作耗时。
- 512 字节正文改写中位数 0.4755 → 0.5325 ms。4 MiB 文本加图片 404 的进程峰值 18.63 → 23.28 MiB。后置哈希读取涉及多个连接的缓存，保留必要的身份核对。尚未调整全局 SQLite 缓存。
- 7 组空与非空查询共 14 次正文点按，14 次命中原段且各只收起一次工具栏。7 次非空查询均先回焦，严格窗口命中 0 次。8 个退出 PID 均为 `EXIT_SELF`、状态 0，延迟日志未见两种历史 SIGSEGV。未据此判定根因或修复。

## 风险与后续事项

- 两个模拟器可见键盘时网页视口已约为 754.18 CSS px，接近 `innerHeight = 754`。系统 IME 区域可见不代表网页视口仍收缩。API 36 四个隐藏请求缺少同令牌完成事件且后续超时，保留未知。真机仍需捕获非空查询先回焦、搜索层移除后在收缩视口按下、原段准确命中、唯一 click 与两栏变化的同轨迹。
- 分开保留 RenderThread 与 WebView 工作线程的崩溃线索，按设备、WebView、PID、退出原因和延迟崩溃日志关联。历史真机、旧版本及本次材料不可互代。完整资料库备份与合并仍在[讨论](../design/library-backup-restore-discussion.md)。
- 当前结果不代表已合并或已发布。后续版本应以新候选重判。

## 给下一位 Agent 的备注

本机证据在 `target/quality-195113d2/` 及 `target/quality-3138ee42/`，后者含 `matrix-summary.json`、`standalone/`、`windows-qa/` 和各宿主回执。归档可执行 `python3 docs/testing/evidence/2026-12-31-refresh-directory/verify.py`。运行原生宿主时使用新隔离库，保留现有检出与用户资料。
