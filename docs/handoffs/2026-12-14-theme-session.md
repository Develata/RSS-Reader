# 共享逻辑第 8 项 · 主题预览、预设与文件操作

- 日期：2026-12-14
- 作者 / Agent：Codex
- 分支：`codex/theme-session`
- 当前代码 HEAD：`8df9e66782811740e8a70ffa0095f821ea007418`
- 相关 commit：`3e04ad70` 契约、`f16b72d1` 共享规则与测试、`8df9e667` 应用接入、`c3bc544a` B08 离线验收与反例。交接和证据另提交，构建仍指向代码 HEAD。
- 相关 tag / release：无
- 状态：`validated`（本地已列范围）

## 工作摘要

沿用[第 7 项设置会话](./2026-12-14-activity-settings-session.md)。主题规则已由现有应用和独立 Rust 程序共用。先锁定实际行为和文稿，再迁移代码。保持卡片、按钮、可访问名称、反馈、主题原文、显式保存及离页撤销预览。没有可见设计变更，未调整 Penpot。

## 影响范围

- 本轮基于 `codex/activity-settings-session@1ec122c7effe6e00e12052d3ffad6064e56655ae`，使用已有隔离工作树 `/Users/develata/.codex/worktrees/reader-body-status/RSS-Reader`。主检出原有交接修改、`.codegraph/`、#85 本地工作树与 B08 分支原样保留。
- 复核 `git ls-remote origin refs/heads/main refs/pull/85/head refs/pull/85/merge` 和 [PR #85](https://github.com/Develata/RSS-Reader/pull/85)。`main@9cb28cc3`，草稿未合并，远端 HEAD `e605263e`，合并候选 `7c2dc349`。本轮起点已包含该 PR HEAD，保留其设置页与验收改动。历史 PR 的 CI、Pages、人工结果没有计入本轮。
- 影响 `rssr-presentation`、`rssr-app`、设置边界用例与设计文稿。无新依赖、数据库、配置格式、后端命令或工作流变更。没有推送、转 Ready、合并或发布。

## 关键变更

- [主题规则](../../crates/rssr-presentation/src/theme.rs)区分存储值、编辑器和已应用的预览。每次打开页面持有新的预览身份。旧窗口不能更新或关闭新预览。用独立的 `Arc` 身份区分首次挂载，不建全局编号。内联呈现只跳过一个首 BOM，字号越界使用存储值。
- [预设](../../crates/rssr-presentation/src/theme/preset.rs)复用当前 CSS、5 份历史快照和 10 份下线快照。比较时忽略首尾空白与回车，旧版仍按原文显示、导出、保存。只在重新选择卡片时替换成当前样式。按草稿缓存识别结果，卡片属性不再分别克隆整份草稿并扫描 CSS。
- [设置会话](../../crates/rssr-presentation/src/settings/theme.rs)在打开选择器时签发凭据，处理匹配回执时先消费身份。新选择、预览尝试、等值或无效输入、明确保存、已获准的下载和实际改变 CSS 的回填都会使旧读取失效。导出捕获点击时原文，包括无效草稿。回执只通知发起页。保存和预览都用已有 domain 格式检查。
- [应用适配](../../crates/rssr-app/src/pages/settings_page/themes/theme_io.rs)保留平台选择器、异步读写及取消、页面任务、编辑器重建和主题发布。Web 导入去一个首 BOM，原生保留。键入时不换编辑器，不隐式应用 CSS。详见[规则边界](../design/native-ui-preparation.md#主题预览与文件归属2026-12-14)与[第 8 项](../design/native-shared-logic-inventory.md)。

## 验证与验收

[本轮证据索引](../testing/evidence/2026-12-14-theme-session.json)记录完整 SHA、实测文件摘要、判定与触点明细。下文 `$R` 为本工作树的 `target/theme-session-20261214`，运行脚本、安装包、截图与原始日志保留在本机。可长期复跑的共享接口用例见[主题测试](../../crates/rssr-presentation/tests/theme.rs)。

### 自动化验证

| 命令或入口 | 结果 |
| --- | --- |
| `cargo test --locked -p rssr-app --bin rssr-app -- pages::settings_page theme:: runtime::settings`、`python3 scripts/check_rule_boundary.py settings --target-dir target`、`cargo test --locked -p rssr-presentation` | 基线 70、6、118。接入后 62、6、132。应用 8 项迁入共享库，新增 6 项公开接口回归。边界用例直接链接共享库，保留跨页验证。 |
| `bash "$R/ci/client.sh"` | 独立 Cargo 工程仅直接依赖 `rssr-presentation`，离线验证预览身份、预设、乱序导入、首 BOM、冻结导出、无效草稿和保存回执。普通依赖树无 Dioxus、Tokio、SQLite、API、application 或 infra。 |
| `cargo fmt --all --check`、`cargo clippy --workspace --all-targets --locked -- -D warnings`、`cargo test --workspace --locked --no-fail-fast` | macOS Rust 1.100.1，测试在独立 APFS 临时卷通过 1,429 项，原标记忽略 6 项。五组规则边界另通过 172 项，忽略 1 项。各组有重叠，计数不相加。 |
| `bash scripts/run_ci_local_container.sh`、`$R/ci/tools.sh`、`$R/ci/wasm.sh`、`$R/ci/wasm-contract.sh` | Linux ARM64 八包逐包 Clippy、测试、规则检查与 deb 通过。Node 24 工具 20 项、release-ui 27 项、actionlint、打包与矩阵判定测试通过。四组 wasm Clippy、正式版和演示依赖检查、12 组浏览器契约 116 项通过。既有 `getrandom` 未用依赖和 `block` 未来兼容警告保留。 |

### 正式 Web 对照

- 旧对照仅用上轮构建 `0a796d955bf5466c13795e8c45c55706afeef420`，核对与本轮起点的应用、资源一致。两端都使用各自配套的 release 页面、`rssr-web` 和隔离 SQLite，Chrome 158.0.8127.109、Playwright 1.64.1。首次准备旧环境时导航超时，未进入首项检查。换用同一测试库的 `openSeed`，保留 `prior` 失败日志，实际基线为 `prior2`。
- `$R/ci/compare-web.sh` 与 `$R/ci/overlap.sh` 在 1536 和 390 两种宽度各检查 13 个主题场景、8 个交错场景。42 个记录去掉构建号后逐项相同，核对编辑框、实际样式、服务端读回、提示与语气、卡片按钮和 PATCH。下载逐字节断言。旧版、下线、无效 CSS 和内部 BOM 都保持原文。Web 可预览 65,537 字节，明确保存才拒绝，已存值不变。桌面沿用原保存路径，未单独实测超限导入。
- 持有 FileReader 后让新错误、无效预览、等值输入、明确保存或离页先发生。晚到的结果没有覆盖新值或反馈，等值输入保留原编辑器和选区。导出不作废读取。暂停保存的 PATCH 时导入新文件，前次保存仅写入第一份，第二份须再次保存。仓库 `native_preparation` 另有 13 场景和 16 个 PATCH，与上轮构建记录相同。
- `bash scripts/run_ui_workflows.sh web "$R/matrix"` 通过。工作区 26 场景，默认、Amethyst Glass、主题矩阵、订阅冒烟各 419、198、3、6 条断言，长验收 30 场景、142 条检查。增量目录按 HTML 实际引用的 JS 和 wasm 计算摘要。`$R/ci/pages.sh` 另验两源六篇快照，P01 通过。

### 原生宿主与 Android 模拟器

- macOS 27.2.1 ARM64，`python3 scripts/test_macos_ui_workflows.py`，真实 WKWebView 和隔离资料库通过 P03、P04。预览后库不变，保存及重开后与预设一致。以窗口回执中的 `2d3532d43872…` 为准，另按同一构建命令锁定在 `$R/mac/tested/rssr-app`。
- Linux ARM64，独立容器内 `scripts/native_ui/run_linux.sh`，Xvfb、D-Bus、WebKitGTK 实窗 G01、G02 通过。`$R/ci/gtk-extra.sh` 用同一 `19f9ffc4a503…` 和另一份临时资料库复验系统弹窗。取消导入及导出均不改库。含首 BOM、内部 BOM、中文、CRLF 的文件导入后控件显示 LF，导出再读与原文件 SHA-256 同为 `a74a8e647963…`。保存前库未变，明确保存后只读查询得到完整原文。
- `$R/ci/android.sh`、`$R/ci/android-ui.sh` 使用 Android 15 API 35 default ARM64 专用 Pixel 5 AVD，1080×2340、440 dpi、LatinIME、WebView 124.0.6367.219。镜像提示缺少 `devices.xml`，启动后核对实际参数。宿主测试包 `539df5303caa…`、临时签名非调试包 `90289a97185f…` 和本地打包检查 APK 的 `libmain.so` 均为 `effbad285d41…`。独立包与资料库运行 B01–B11。B07 的系统 DocumentsUI 与测试文档提供程序共 10 项通过，含取消、编码、格式、读取失败、65,536 字节可导入、超限拒绝、读取期间改稿、离页释放后重试和明确保存重开。
- `bash "$R/ci/verify-matrix.sh"` 对同一代码提交分别复核 Web 40、Pages 1、macOS 2、Linux 2、Android 11。自动化合计 **56/60**，缺 Windows W01–W04。原生窗口自动化和模拟器不计入人工验收。

### B08 补充观察

**同一 APK 共 12 次，出现 1 次可信 click 后未收栏。** 符合当前轻点时限的 11 次全部收起。失败输入的事件间隔超过上限。尚未复现时限内漏收栏，真机偶发原因未知。搜索、焦点、手势与工具栏的产品代码均未改动。

- `$R/ci/android-ui.sh` 的正式 B08 为 1 次。`$R/ci/b08-observe.sh` 在关闭动画时补普通操作、先收输入法、系统坐标 (541, 1140) 各 2 次。`$R/ci/b08-animated.sh` 在 1 倍动画下普通操作 2 次成功，提前点按第 1 次失败，当组中止，未发生的第 2 次不计入。`$R/ci/b08-compare.sh` 又以相同设置独立执行提前点按 2 次。均在 393 CSS 像素宽的 `reader:100` 第 9 个非空段。标准操作滚动位置 1284，其余为 1316。只计本轮实际完成的操作，不用追加成功覆盖失败。
- 首次失败文件夹 `$R/android/diagnosis/early/process-01/visit-01/` 保存 `trace.json`（`8c5780f23135…`）、页面和系统截图。旁边的 `identity.json`、`ime.log`、`system-ime.txt` 和 `app.log` 与计划、截图一起用 `$R/repro/sha256` 核对。两个对照在 `early-repeat-1` 和 `early-repeat-2`。同一 APK 和诊断脚本、1 倍动画、Esc 后搜索框移除、焦点回到按钮，均点中 (196.55, 365.20) 处的正文段落，无覆盖、选区或取消，焦点转至阅读区。每次均恰有一次可信 click，原段位置不变。
- 追加诊断按进程对齐搜索框获焦至观察结束的 ImeTracker 记录。初版固定回看 2.2 秒漏掉先收输入法组的两次 onShown，保留原脚本并按实际获焦区间复核。下表的正负号表示监听器记录按下相对同 PID 的 onHidden 回调晚或早，不能证明键盘在屏幕上的实际位置。

| 提前点按 | 按下相对 onHidden | 按下至 click 的事件时间差 | 回调时间差 | 结果 |
| --- | ---: | ---: | ---: | --- |
| PID 2694 | −471 ms | 738.1 ms | 478.9 ms | 5 秒超时，两栏仍可见，状态变化 0 次 |
| PID 2321 | 0 ms | 219.4 ms | 81.2 ms | 两栏收起 1 次 |
| PID 2652 | −218 ms | 31.3 ms | 36.3 ms | 两栏收起 1 次 |

- [生产监听器](../../crates/rssr-app/src/pages/reader_page/webview/reading_controls.js)按 `click.timeStamp - pointerdown.timeStamp` 判断。失败记录 47,692.0 → 48,430.1 ms，超过 450 ms。两次 CDP 命令顺序发送，不能把这个时间差解释为手指实际按住这么久。`node "$R/repro/controls.cjs"` 在 Chrome 用原脚本及受控事件回放，738.1 和 450.1 ms 均不安排切换，450 和 219.4 ms 均安排 280 ms 后收栏。该实验用于隔离判定分支，未计入设备触摸次数。
- 另发现旧离线判定会接受超时输入加伪造的收栏结果。先在 [矩阵负例](../../scripts/test_ui_feedback_matrix.py)固定 5 个反例，改前 5 个都被误判通过。`c3bc544a` 只调整[原始事件检查](../../scripts/android_ui_evidence.py)、测试和验收说明。改后 `python3 scripts/test_ui_feedback_matrix.py` 32 项、`python3 scripts/test_ui_matrix_summary.py` 4 项通过。原始构建脚本的干净工作树检查在脚本改动时停止。提交后 `bash "$R/ci/recheck.sh"` 核对产品输入相同，按 `8df9e667` 原始构建复算，五份矩阵报告与原报告逐字节一致。额外诊断中的失败仍单列。

### 手工验收

**0/6，六项均未执行。** 缺少实体手机、人工实听和实体输入记录，Windows 宿主也不可用。依照[矩阵与签收单](../testing/release-ui-coverage-matrix.md#原生-ci-与实机留证)保留设备、系统、包摘要、版本、实际操作、可听可见反馈与录音录像时间点。

| 优先顺序 | 最短复核路径 |
| --- | --- |
| H03 TalkBack | 在实体 Android 听目录名和系统返回回焦、来源选中与摘要、刷新间隔错误与修正。完成共用阅读，再听首页首次返回提示，5 秒内再返回，核对最近任务、重开和收藏。 |
| H05 物理边缘 | 关读屏，开手势与最大字号。横竖屏在长文、文末链接和四个操作检查安全区、可读性及手指落点。大图边缘返回只关图，再验首页双返、最近任务和重开。 |
| H01 VoiceOver | 在同一 macOS 构建听两项来源名、数量、目录首尾及 Esc 回焦、刷新间隔报错和修正，再做共用阅读。 |
| H06 实体键盘与中文输入法 | 搜索与订阅编辑中拼音组词，左右键、Esc 只作用于候选。重输并提交完整汉字，退出编辑后 J 只切一篇。 |
| H02 NVDA | 先补 Windows 构建。听半选，切换浏览和焦点模式核对来源、窄屏目录边界与回焦、字段错误修正和共用阅读。 |
| H04 Orca | 在 Linux 桌面实听来源、字段修正、目录回焦、主题文件取消后保留草稿和共用阅读。 |

H01–H04 共用阅读为收起两栏，顺序找到已读与收藏，听名称和按下状态，激活一次只切换一次，回到原段继续听。完成后恢复系统设置。

## 结果

第 8 项已完成本地接入和上述范围验收。没有用历史 CI、未跑平台或读屏树替代当前结果。未判定可发布。

## 风险与后续事项

- Windows 文件选择、WebView2、CI 的 x86_64 Android 镜像、厂商真机与人工无障碍仍待补验。系统选择器的退出和已经发生的物理写入由各宿主决定。
- 若再遇 B08 漏点击，先冻结同包、同设备、同文段、同输入顺序的一次成功与首次异常。对齐 [searchTap.events](../../scripts/browser/android_search_tap.cjs)、同 PID 的 ImeTracker、搜索、焦点、遮挡、选区、触点与取消、click 和两栏变化，形成最小失败用例再改交互。

## 给下一位 Agent 的备注

下一批按[共享清单第 9 项](../design/native-shared-logic-inventory.md)从 [WebDAV 状态](../../crates/rssr-app/src/pages/settings_page/sync/state.rs)和[会话](../../crates/rssr-app/src/pages/settings_page/sync/session.rs)继续。优先锁定换地址后的下载确认失效、保存与下载互斥、离页传输回执及重读。保留现有密码处理边界、同步用例与宿主执行方式。
