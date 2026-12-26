# 目录渲染、刷新失败取名与测试初始化

- 日期：2026-12-26
- 作者 / Agent：Codex
- 分支：`codex/directory-refresh-costs`（仅本地）
- 当前 HEAD：`12f859a8d6b1312abdc55c346445edfdc571ae5d`（交接前的验收候选）
- 相关 commit：从 `origin/main@e35ff32c953e11bbbbb95047bb2255306e14a5a1` 分出，依次为 `079a7b20`、`f3074430`、`12f859a8`
- 相关 tag / release：v0.4.0 后的本地优化，未推送、未改标签或发布物
- 状态：`validated`（下述本地检查已完成，Android 真机专项仍待验）

## 工作摘要

目录窗口复用当前渲染的文章引用，刷新失败只取报告所需的订阅名称，目录测试每个场景只初始化一次。保留原有显示、选择、分页与失败回退。另用既有设备记录复查 B08 和两类退出信号。[构建摘要、测量和历史轨迹摘录](../testing/evidence/2026-12-26-directory-refresh-costs.json)分开记录本次候选与旧包。

## 影响范围

- `rssr-app` 目录虚拟窗口、`rssr-application` 查询端口与刷新结果、`rssr-infra` SQLite 实现和测试、Playwright 目录场景。
- 原生、正式 Web、Pages 共用相应路径。未修改公开 HTTP 接口、数据库结构、手势、系统设置或工作流。
- 规则见[目录跟随](../design/entries-directory-follow.md)和[原生 UI 准备](../design/native-ui-preparation.md)。

## 关键变更

- `079a7b20` 将归档过滤和双来源参数随首次初始化传入。监听实际请求并逐场景断言一次。对照服务器的建库和启动次数，八个场景各项均从 10 次降至 8 次。
- `f3074430` 的 `VirtualArticles` 按当前分支取一次切片。对单窗口，扫描 B 个分支、取 V 行的最坏工作量由 O(B·(V+1)) 降为 O(B+V)，限于这一步。保留边界检查、全局下标与文章 ID 校验、带 key 的行。只在挂载时构造适配脚本，不跨渲染缓存分支。双来源检查覆盖相同局部行号指向不同文章和目标页。
- `12f859a8` 的 `LibraryQueryPort::active_feed_titles` 允许原适配器经概览回答。实际 SQLite 库在一个读事务内复用单参数语句逐 ID 查有效订阅，沿用概览的名称优先级与长度上限。原顺序、重复项、缺失、删除后重新订阅、长中文标题及失败时保留原始明细都已覆盖。空批次不读库。

## 验证与验收

### 自动化验证

本机 macOS 27.2 arm64，原生 Rust 1.100.1，dev/test 调试信息关闭。以下分项与工作区有重叠。

- 基线 `cargo test --locked -p rssr-application --lib feeds_snapshot_service` 3/3，`cargo test --locked -p rssr-infra --test test_library_queries` 8/8，`cargo test --locked -p rssr-presentation --lib directory::` 20/20。
- 新回归在隔离内存库改名文章和设置表，旧实现因缺少 `app_settings` 失败。新实现库查询 9/9、服务 3/3。再改名订阅表验证读失败时整批保持原样。`cargo test --locked -p rssr-infra --lib store::query_plans` 5/5，取名只按 feeds 整数主键查找。`cargo test --locked -p rssr-infra --lib refresh_failures_carry_the_subscription_name` 1/1，`cargo test --locked -p rssr-presentation --test directory_navigation` 3/3。
- `cargo fmt --all --check`、`cargo clippy --workspace --all-targets --locked -- -D warnings`、`cargo test --locked --workspace --no-fail-fast` 通过。按 87 个测试程序及文档测试组的最后一条汇总计 1,460 通过、0 失败、8 默认忽略，排除一个子进程的重复通过。下述测量单独运行。
- `python3 scripts/check_rule_boundary.py entries entries_state feeds settings reader --target-dir target` 按各自依赖图独立编译，五组共 150 通过、0 失败、1 项手动性能测量忽略。`cargo run --locked -p rssr-presentation --example directory_navigation` 独立调用得到文章 101 位于第 3 页。
- Rust 1.101.0，`cargo clippy --locked -p rssr-app --target wasm32-unknown-unknown -- -D warnings` 及增加 `--features pages-demo` 均通过。相同目标对 `rssr-infra --features memory-store,http-backend --tests` 通过。`bash scripts/run_wasm_contract_harness.sh test_library_queries` 在 Chrome 的 SQLite 路径 9/9。
- `cargo check --locked -p rssr-app -p rssr-cli --target aarch64-linux-android` 与 `cargo clippy --locked -p rssr-app --target aarch64-linux-android --no-deps -- -D warnings` 通过，NDK 27.3.13750724 和 30.0.16248370。仍见既有的工作区 getrandom 清单提示、block 将来兼容性提示和 Android 依赖中 LOCAL_DATA_DIR_NAME 未使用警告。没有用交叉编译代替安装验收。

#### 取名测量

`cargo test --locked -p rssr-infra --test test_library_queries measure_refresh_failure_titles -- --ignored --nocapture`。同一内存 SQLite 夹具，200 个订阅，各组预热一次，取 11 次耗时中位数，单位 µs。旧实现仅加测量用例。排除建库、网络和绘制时间，不设机器相关的耗时门槛。

| 文章数 | 失败订阅数 | 旧实现 | 优化后 | 提交后复测 |
| ---: | ---: | ---: | ---: | ---: |
| 50,000 | 1 | 11,153 | 20 | 17 |
| 50,000 | 200 | 10,442 | 143 | 144 |
| 250,000 | 1 | 44,216 | 16 | 16 |
| 250,000 | 200 | 42,358 | 142 | 142 |

#### 正式 Web

- 先用旧构建 `dev-e00c8fec7070` 对照，已核对其 crates 与主线基点相同。只加请求计数时两个场景报重复初始化，修正后 8/8。最初的新断言要求屏外分支也有挂载行，旧版即失败。改成各分支可见时核对行目标，重开后另核对两个窗口都在，旧版通过。
- dx 0.7.9、Node 24.24.0、Playwright 1.64.1、Chrome 159.0.8154.113。`dx bundle --platform web --package rssr-app --release --locked --debug-symbols false --out-dir "$L/dist"`、`cargo build --release --locked -p rssr-web`、`cargo build --release --locked -p rssr-infra --example browser_fixture_library`。用同次构建的入口和所引用的资源、真实服务器、独立 SQLite 夹具。五组服务日志只见 `dev-12f859a8d6b1`。
- 每组单独设 `ARTIFACT_DIR`。执行 `node scripts/browser/rssr_directory_<组名>.cjs`，其中 `window_review` 8/8、`window_boundaries` 11/11、`window_acceptance` 26/26、`page_order_acceptance` 26/26。覆盖选择、焦点、双来源、窄屏重开及 5,000 行跨页顺序。
- `node scripts/browser/rssr_directory_transport_acceptance.cjs --offline-fixture true --artifact-dir "$ARTIFACT_DIR"` 5/5，损坏输入被拒绝，下一请求有效。首次调用时 zsh 的 options 变量使参数缺失，在启动前报错，显式传参复跑。五组共 76/76 目录检查，不计为六端矩阵。

### 手工验收

按要求 H01–H06 全部未执行。没有将浏览器、交叉编译或旧记录记为本次人工或真机操作。

## 结果

三项优化本地验证通过。未重跑六端发布矩阵。Windows 新会话没有可确认的送达或执行回执，本机 ADB 无设备，回传位置只见续测包。本次新增真机尝试 0。旧记录未证明有效点按后仍未收栏，问题保留待验。

## 风险与后续事项

### Android 诊断脚本与历史证据重判

独立使用本地 `codex/android-strict-window` 的脚本 `1608c2e4`，与本次产品候选分开。该树本轮复跑 `node --test scripts/browser/android*.test.cjs scripts/browser/reader_tap_timing.test.cjs` 69/69、`python3 scripts/test_ui_feedback_matrix.py` 56/56、`python3 scripts/native_ui/test_android_field.py` 10/10。续测包内 `shasum -a 256 -c SHA256SUMS.txt` 通过。自该树根目录执行 `node target/strict-field/windows/check-arm.cjs`，16 个离线场景重判与随包 JSON 一致，未向设备发输入。

历史真机为小米 2201123C，Android 15、WebView 157.0.8103.50。

- 核对[非空输入](../testing/evidence/2026-12-20-android-nonempty.json)和[先回焦](../testing/evidence/2026-12-20-android-focus-first.json)的 8 个旧归档摘要及包、观察器身份，逐条用 `android_search_timing.py` 中的 `search_timing` 重判。旧包 `ce7818ea` 的 D1–D3、F1–F8、E1–E6 共 17 条，`strictFocusFirst` 为 0/17。D1 和 F8 同文章、同目标、同触点，前者编辑查询、后者沿用查询，不能作完全相同输入的因果对照。
- D1 全程命中原段，但先移层 3.7 ms 才回焦。F8 回焦领先移层 30.1 ms，按下事件在移层后 13.8 ms。按下和抬起回调视口高 520 px 且命中，3.3 ms 后 click 时高约 818 px，偏移从 298.18 归零，已偏离原段。resize 通知又晚 8.1 ms。故不能只用 resize 顺序判断命中。
- 另一隔离包 `3231b623` 的 Q1–Q8 都先回焦且命中。移层时收缩，按下回调已恢复，严格窗口 0/8。不同记录不能拼接。
- 从原始模拟器归档核对 8 个事件和信号文件，重放 `android_native_fault.cjs`，错误任务均未配对。PID 20213 的 RenderThread 在 destroy 后 149 ms 报 `libhwui.so destroyFunctor+76 / 0x40`，缺图形日志。PID 3187 的 Thread-6 在 destroy 后 915 ms 报 `libwebviewchromium.so / 0x0`，同线程出现 EGL_BAD_ACCESS 和 Skia 上下文丢失。两组仅有时序证据，根因与真机发生率均未知。

### 下一步

先取 Windows 已有回执并核验，避免重复调度。若尚未开始，沿用已装 Tap 与 Cold，校验包、签名、设备和前台。Tap 以文章 100 同一行、已提交中英文非空查询各最多四次，要求同次可信回焦、移层、收缩时按下、完整命中、同 PID 输入法隐藏记录及双栏变化。首个有效漏点即停止并保留原始轨迹。Cold 分别验证直接退出和回桌面恢复再退出，保留任务、PID、延迟复核和故障首帧。未取得新证据前不改交互或销毁顺序。

## 给下一位 Agent 的备注

原检出及其他分支未改。隔离树 `rssr-directory-refresh/RSS-Reader` 的 `target/review/` 保留对照失败、测量、正式 Web 回执、`recheck_phone.py`、`old-phone.json`、`replayed-timing.json`、`faults.json` 和摘要生成器 `record.py`。Android 专项树交接提交 `941b3b9b`，其 `target/strict-field/` 保留 `verify-old.py`、`replay-faults.cjs` 及续测包。原始设备文件、构建缓存与私人传输信息不入库。
