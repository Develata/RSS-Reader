# 共享逻辑第 12 项 · 命令执行与页面结果分派

- 日期 2026-12-15
- 作者 Codex
- 分支 `codex/command-session`
- 代码 HEAD `2fc076bc81398614c8fa3f8002adc1965c024000`
- 相关提交 `e8ac7e41` 先定契约、`a1d79bb8` 在迁移前固定调用顺序、`8de9f764` 共享执行与接口测试、`2fc076bc` 应用接入与订阅启动回归。交接、调用示例和证据索引另提交。
- 相关 tag / release 无
- 状态 `validated`（仅本地已测范围）

## 工作摘要

[第 12 项](../design/native-shared-logic-inventory.md)已接入现有应用，独立 Rust 程序也能调用同一执行入口。全局、列表、阅读、订阅、设置五类命令共用后端调用与结果分派。逐条固定七个重读命令的后端轨迹，未发生写入或任务启动。正式 Web 在两种宽度下恢复上次订阅、收藏、重读、重开，前后结果一致。

## 影响范围

- **起点** 沿用[上一批](./2026-12-15-shell-session.md)隔离树 `/Users/develata/.codex/worktrees/reader-body-status/RSS-Reader`，从 `codex/shell-session@fb8eb0f3dac5d4573d0efd3afc1d57a4773c33ff` 分支。`git diff --exit-code` 核对起点与旧构建 `78e1a80762fb2d01c4b8b84dd2090b11182ec6cf` 的 crates、工作流、资源、脚本及依赖相同。旧构建只用于本轮重新执行的对照。
- **当前远端** 开工和交接前分别核对 `git ls-remote origin refs/heads/main refs/pull/85/head refs/pull/85/merge` 与 [PR #85](https://github.com/Develata/RSS-Reader/pull/85)。主线 `9cb28cc3`、草稿 HEAD `e605263e`、合并候选 `7c2dc349` 均未变。PR 仍开放、未合并，起点已包含其 HEAD。主检出的在途文稿与 `.codegraph/`、#85 和 B08 工作树保持原状。
- **与 #85 交集** `ci.yml`、`feeds_page/intent.rs`、`ui/runtime/characterization.transcript`、`ui/runtime/failure_classes.rs`、`ui/shell.rs`、`tests/settings_rules.rs`、`native-ui-preparation.md`。#85 的 [CI 19/19](https://github.com/Develata/RSS-Reader/actions/runs/48980543156) 和 [Pages 构建](https://github.com/Develata/RSS-Reader/actions/runs/48980543158)是旧证据，不计入本轮。
- **边界** 改动涉及 `rssr-presentation`、`rssr-app`、规则边界脚本、Linux CI 和文稿。沿用现有界面、交互、文案、HTML 清洗、存储及 `Backend`。未修改 Penpot、CLI 命令、HTTP 路径或公开协议。旧交接中的五处文档随文件移动更新链接，旧结论保持原样。

## 关键变更

- [命令和回执](../../crates/rssr-presentation/src/commands/mod.rs)可用 `command-types` 单独启用。`commands` 增加[执行入口](../../crates/rssr-presentation/src/commands/runtime/mod.rs)和 `reader-html`。原生完整执行器会编译现有 infra、SQLite 和 HTTP 依赖。默认特性仍无 GUI、API、application、infra、Tokio、SQLite 或 HTTP 客户端。锁文件增加两个内部依赖关系，无新增包。
- [应用适配](../../crates/rssr-app/src/ui/runtime/mod.rs)每次只取一次后端。`execute` 借用 `&dyn Backend` 或接收原始开库错误，宿主持有后端直到等待结束。单次调用用 `FnOnce` 返回同一借用期内的 future，省去额外装箱与克隆。宿主负责本地偏移、路由、锁、任务、图片失败日志、通知和回执归属。[分派](../../crates/rssr-presentation/src/commands/snapshot.rs)按序交付，只投影到调用页。静默失败仍能触发全局恢复。
- [启动](../../crates/rssr-presentation/src/commands/runtime/shell.rs)开库失败不确认自动刷新。确已启动时，确认在设置读取结果之前。解析失败先报错再回全部文章，订阅成功保留 ID。[宿主](../../crates/rssr-app/src/ui/shell.rs)将 `Destination` 转成 `AppRoute`。[同步清除](../../crates/rssr-presentation/src/commands/runtime/settings.rs)成功才读回，读回失败不重发。
- [边界检查](../../scripts/check_rule_boundary.py)按所需特性编译，拒绝渲染器以及轻量路径不应引入的依赖。[Linux 工作流](../../.github/workflows/ci.yml)增加 `commands` 的 Clippy、库内测试和[四个接口用例](../../crates/rssr-presentation/tests/commands.rs)，避免只测默认特性漏掉迁移的用例。
- [独立调用示例](../design/ui-shell-bus-page-facade.md#runtime)说明如何对齐根清单的本地补丁。[跨宿主边界](../design/native-ui-preparation.md#命令执行与回执2026-12-15)记载各层职责。

## 验证与验收

[证据索引](../testing/evidence/2026-12-15-command-session.json)记录候选、分步提交、构建和安装包摘要、原始报告与日志摘要、失败和更正。下面用 `$R` 指本树 `target/command-session-20261215`，临时程序、截图、日志与隔离资料库在本地。脚本各自固定构建及输出目录。复验时使用对应阶段的版本与新目录。

### 自动化验证

| 命令或入口 | 本轮结果 |
| --- | --- |
| `bash "$R/ci/baseline.sh"`、`order.sh`、`shared.sh`、`boundary.sh` | 起点应用定向 45、默认共享库 169、规则边界 172 通过。迁移前先验证命令轨迹与重读 6/6。接入后同范围应用 40 通过，8 项移入共享库，新增 3 项宿主用例。共享库 `commands` 全套 189 通过，其中库内 100、命令接口 4。另测 `command-types` 库内 93 通过。分组存在重叠。 |
| `cargo test --locked -p rssr-app --bin rssr-app -- ui::runtime::reread ui::runtime::characterization` | [重读](../../crates/rssr-app/src/ui/runtime/reread.rs)逐项仅调用 `load_settings`、`bootstrap_entries`、`list_entries`、`load_feeds_snapshot`、`load_settings`、`load_remote_sync`、`load_reader_entry`。开库、设置读取、清除与读回失败均走过，未知写入不报成功、不重试。 |
| `cargo test --locked -p rssr-presentation --features commands --lib --test commands` | 宿主接入后 104/104。验证请求 ID、文章 ID、订阅与编辑代次保留、专属回执隔离、共享状态投影、静默的未知结果与重登并存。 |
| `cargo fmt --all --check`、`cargo clippy --workspace --all-targets --locked -- -D warnings`、`cargo test --workspace --locked --no-fail-fast` | macOS 27.2.1 ARM64、Rust 1.100.1，工作区 1,449 通过、6 忽略。`python3 scripts/check_rule_boundary.py entries entries_state feeds settings reader --target-dir target` 另有 168 通过、1 忽略。四个独立测试壳不再重复编译已迁入共享库的同一错误分类测试。 |
| `bash scripts/run_ci_local_container.sh`（参数见 `$R/ci/linux.sh`）、`wasm.sh`、`wasm-contract.sh` | Linux ARM64 八包 Clippy、测试、五组边界、命令特性及 deb 打包通过。计入特性和边界的累计执行为 1,702 通过、7 忽略。macOS 与 Linux 各扣除时区子进程的重复打印。四组 wasm Clippy、正式与 Pages 依赖检查通过。14 组 wasm 浏览器契约 116 项通过。 |
| `bash "$R/ci/tools.sh"`、`tools-volume.sh` | 矩阵 32、汇总 4、Node 24 工具 20、actionlint、打包及运行器通过。隔离 APFS 卷内 `release-ui` 27/27。保留 Cargo 对未用的工作区依赖 `getrandom` 和 `block 0.1.6` 后续兼容性的警告。 |

[68 段命令轨迹](../../crates/rssr-app/src/ui/runtime/characterization.transcript)按字节比较，仅两行 `StartupRouteResolved(StartupRouteSnapshot { route: EntriesPage })` 变为 `StartupRouteResolved(Entries)`。旧场景 `startup route, last feed` 在导入配置后实际回到全部文章。另加[真实订阅回归](../../crates/rssr-app/src/ui/runtime/characterization.rs)，用本地 HTTP 加入两个源，记住第二个并启用上次订阅，核对后端、共享目的地和宿主路由中的同一 ID。

### 独立 Rust 调用

- `bash "$R/ci/client-check.sh"` 在独立 Cargo 工作区离线锁定构建，依赖树没有 Dioxus 或 `rssr-app`。两次独立进程打开同一隔离 SQLite。首进程校验上次订阅 1、列表两篇、HTML、UTC+05:45、订阅统计、首次收藏、重复收藏、缺失文章、只读复核、设置先值后提示、OPML 导出和注入开库失败的原错误与回退。次进程确认列表和阅读页都已收藏、每页 50 改为 37。`bash "$R/ci/example.sh"` 单独编译运行文稿示例并核对失败次序与请求 ID。
- 保留了三次测试准备失败。外部工作区未继承补丁，两次离线解析都尝试从注册表取 `html5ever 0.39.0`，仅复制锁文件仍失败。补齐 `url` 和 `html5ever` 两个路径补丁后，首次运行的预期误写为“当前文章本来就已收藏。”。依据迁移前快照改测“当前文章已在收藏中。”，新建隔离库重跑，应用文案未变。

### 正式 Web 与原生宿主

- `bash "$R/ci/journey-toolbar.sh"` 在 Chrome 159.0.8154.59、Playwright 1.64.1 下运行前后两版正式 release 页面与各自 `rssr-web`。1536、390 px 下，从 `/` 启动只读一次目标，进入 `/feeds/1/entries`，点开文章 1 均显示 `Demo Entry One body.`。点收藏只发一次 PUT，HTTP 200。连续派发 focus、visibilitychange、online 后 1,150 ms 内只 GET 文章与设置各一次。整页重载后同文且已收藏。首次旧版探针误在正文容器内查找工具栏，超时后改为定位同级导航，双方用新库重跑。
- `bash "$R/ci/compare.sh"` 在相同宽度和构建对照列表。三个前台事件触发设置、列表引导、列表各读一次，零写入。挂起真实 HTTP RSS，点首页三次只发一次刷新，返回后提示“新增 1 篇文章。”。另拦截畸形 202 回执验证结果未知，旧计时器未误清新提示，未自动重发。状态区为 `role=status`、`aria-live=polite`，未实听。
- `bash "$R/ci/web.sh"` 执行 `scripts/run_ui_workflows.sh workspace` 及 `scripts/run_server_web_regression.sh`。默认、Amethyst Glass、主题矩阵、订阅冒烟各通过 419、198、3、6 项。`--suite acceptance --long` 通过 30 场景、142 检查。`pages.sh` 新抓取 2 源 6 篇并通过演示检查。
- `mac-window.sh` 在 macOS 实窗通过 P03、P04。`gtk-build.sh` 在 Linux ARM64 容器私有 X11、D-Bus、WebKitGTK 实窗通过 G01、G02。`mac-feed.sh`、`gtk-feed.sh` 对两个版本和两个宿主各用独立资料库。等启动 304 和抓取时间落库，挂起刷新再点一次，仍只请求一次。放行 200 后出现新增提示与 `Shell Receipt 873`，下一次返回 400，错误提示跨过旧期限后仍在，到期消失。只读查询对应标题数均为 0 → 1 → 1。
- `android.sh` 打包样例、测试 APK 和本地临时签名 release APK 内 `libmain.so` 摘要相同。`android-stable.sh` 在 Pixel 5 AVD、Android 15 / API 35、ARM64、440 dpi、LatinIME、WebView 124.0.6367.219 上通过。无物理设备签收。
- `bash "$R/ci/verify-matrix.sh"` 用 `scripts/check_ui_feedback_matrix.py` 对代码 SHA 重新判分，五份报告无证据错误。**自动化 56/60**，Web 40、Pages 1、macOS 2、Linux 2、Android 模拟器 11。Windows W01–W04 缺宿主，未执行。

### Android 正文轻触 B08

本候选自动化 **1 次，未复现**，物理触摸 0 次。`android/stable/android/reader/acceptance.json` 记录 `reader:100`、393 CSS px、动画倍率 0。Esc 时焦点在搜索框，随后回搜索按钮。108.2 ms 时按下正文段落 (196.55, 365.20)，搜索已关。125.0 ms 抬起，127.0 ms 时一次可信 click，焦点在正文，无选区、无滚动差。410.5 ms 时工具栏仅一次转为隐藏。该 PID 的 IME 日志有两次显示和两次隐藏。未对齐两个时钟，未独立记录全程覆盖层，没有异常配对样本。

### 手工验收

**0/6，以下各项均未执行、阻塞。** 本轮缺真机实操、实体输入或人工实听。按[矩阵](../testing/release-ui-coverage-matrix.md#原生-ci-与实机留证)固定同一代码 SHA、安装包 SHA-256、设备、系统、WebView、读屏或输入法版本。逐项记操作、可听可见反馈、录音录像时间点与结论。

| 顺序与状态 | 最短操作和预期 |
| --- | --- |
| H03 TalkBack 未执行 | 实体 Android 单指浏览并双击开目录，系统返回听回焦。选来源听名称、选中与摘要。清空刷新间隔并修正，听错误和新值。做共用阅读，再验首页双返。 |
| H05 物理边缘未执行 | 同机关读屏，手势导航和最大字号，横竖屏各从长文中部滑到两端。聚焦文末链接，逐点上一未读、已读、收藏、下一未读，核对落点、文字、焦点和安全区。大图边缘返回只关图并留在原段，再验首页双返。 |
| H01 VoiceOver 未执行 | macOS 选两个来源，听名称、状态和数量。走目录首尾，Esc 回焦。清空刷新间隔，修正后旧错误消失。做共用阅读。 |
| H06 实体键盘与中文输入法未执行 | 搜索和订阅编辑中拼音组词、左右选词、Esc 取消，查询与文章不变。重输选词提交，核对汉字与结果。关闭编辑后阅读页按 J 只切一篇。 |
| H02 NVDA 未执行 | Windows 用 Tab、Shift+Tab、空格选一行，回全选听半选。两种模式核对来源、窄屏目录边界和 Esc 回焦，修正刷新间隔错误。做共用阅读，留语音查看器记录。 |
| H04 Orca 未执行 | Linux 桌面切换阅读和焦点模式，听来源、目录、Esc 回焦、字段错误与修正。取消主题文件选择，听反馈并确认草稿保留。做共用阅读。 |

H01–H04 共用阅读为轻点收起两栏，按顺序找到已读与收藏，听名称和按下状态，各激活一次只切一次，再回原段续读。H03、H05 在干净首页返回，听到或看到“再按一次返回键退出”，5 秒内再次返回，最近任务无卡片，启动器重开回首页、无旧提示、收藏仍在。完成后恢复系统设置。

## 结果

第 12 项已完成本地接入与上述范围验收。未推送、合并、转 Ready、发布、修改仓库设置或触发远端工作流。

## 风险与后续事项

- 未覆盖 Windows、其他 Android ABI、物理触摸、实体输入和人工实听。未用自动化补签。跨版本旧证据不计入本次分数。
- B08 根因未明，未修改触摸交互。下次从[触点脚本](../../scripts/browser/android_search_tap.cjs)和 `$R/android/emulator3/ime.log` 的记录格式出发，同包同机同一段落固定搜索、输入法、焦点、覆盖层、选区、触点、取消、click 和工具栏变更，先配对成功与异常，再保留最小失败测试。

## 给下一位 Agent 的备注

建议接续[第 13 项](../design/native-shared-logic-inventory.md)。先固定 [GUI](../../crates/rssr-presentation/src/commands/runtime/mod.rs) 与 [CLI](../../crates/rssr-cli/src/main.rs) 的新增篇数、单条刷新失败和配置导入摘要。共享相同的格式逻辑，保留各自的失败条数、换行、输出流和退出状态。避免 CLI 为三个字符串启用完整命令执行器。
