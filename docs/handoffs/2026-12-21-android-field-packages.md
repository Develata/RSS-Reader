# Android 固定真机包、阅读器输入跳位与退出复核

- 日期为 2026-12-21，Codex，分支 `codex/android-stable-field-packages`。从 `be0abf05` 接续，包含 `origin/main` 的 `89d43a1ef83af7ef16575ea9826f75bd763f40e6`。
- 构建和验收 HEAD 为 `3231b623afc468486e51793d2f2c4d7fb96df1f5`，树 `63c3e372d117a6e4e5c4f035e6f55feac3ba3839`。交接单独提交。状态 `validated` 仅指下列自动化，未打 tag 或发布。
- [验收摘要和指纹](../testing/evidence/2026-12-21-android-field-packages.json) 包括安装包、源提交、回执 SHA-256、事件重判和退出归属。私有原始回执保存在验收工作树 `target/phone-d1f21be0/`，目录沿用起始基线的名字，以内部的源码字段为准。

## 工作摘要

[上一轮](2026-12-21-android-search-position.md) 修正了展开搜索框时跳位。小米复验发现另一个问题，键盘已稳定，第一次输入文字时原段落仍会移动。先固定原始事件及对照，再补失败用例和局部样式修复。搜索后的单次点按另行判定。

## 影响范围与关键变更

- `1ad0a901` 增加[隔离包构建和部署](../testing/android-field-packages.md)，复用矩阵原生库和 R8 检查。`scripts/native_ui/android_field_apks.py` 固定两种角色，`android_field_device.py` 校验授权设备状态和安装前后摘要。同包直接复用，更新必须匹配旧摘要、固定证书且版本递增。初装和保留数据的更新分开，失败不自动重试。CI 增加无设备回归。
- Tap 沿用 `io.github.develata.rssreader.tap1a0c` 与原调试签名。旧 Cold 1A 用的是临时证书，保留原安装和数据。为不可调试的 R8 包单独使用 `io.github.develata.rssreader.cold0a01` 和长期 QA 签名。两套密钥仅留在签名机，不随 APK、源码和验收回执传输。未使用生产签名、日用资料库、系统设置变更或许可代点。
- [已安装空库包复测](../testing/android-installed-relaunch.md)在首次确认进程退出后至少等待 1500 ms，再核对同一任务、PID、退出记录和崩溃缓冲区。补了前后两次采样任一出现 SIGSEGV、FORTIFY、延迟不足或归属不符的拒绝用例。
- `7c692caf` 先更新前端契约和 Android 阅读器用例。在重新定位前直接向已聚焦输入框插入中文、清空，分别检查同一段落位置，容差 1 CSS px。`3231b623` 仅在阅读器搜索输入框聚焦时取消根元素上方的滚动预留，失焦恢复。没有修改菜单栏样式、点按逻辑、退出路径或评分条件。

## 验证与验收

### 小米真机自动化

Windows 连接小米 2201123C，Android 15，WebView 157.0.8103.50。应用隔离夹具的输入由 CDP 投递，不代表实体键盘或中文输入法人工验收。

- **旧候选** `d1f21be08760313aafeae2683096e71f7843a965`。Tap 98765 → 98766 原位更新，资料库、WAL、标记和文件身份核对通过。D0 在 Escape 前因原段移动 49.09 CSS px 停止，未发送正文点按。第九段空查询 N1 无移动，N2 在 `beforeinput` 到 `input` 间由 203.96 移到 253.05，滚动位置从 1387.27 变为 1338.18，视口高度仍为 520。没有复现之前单独聚焦时的大幅跳位。
- **旧候选 B08** 顶部非空中英文 U1–U8 用 `scripts/android_search_timing.py` 重判。8/8 先回焦再移除搜索层，按下、松开、click 同段并收栏。IME 仍在收起，按下回调时视口已恢复。严格窗口 0/8。回执中重复附带的 D0 没有重复计数。
- **本轮候选** Tap 98766 → 98768 保留数据更新。两次真机原位更新均未观察到安装确认，隔离资料库、WAL、标记、文件身份再次一致。验收进程 PID 26206，原文第九段 C1 空查询、C2 直接输入中文及清空、Escape 回焦，两组连续读数分别 21 和 34 个。段落顶边 203.96、滚动位置 1387.27 CSS px，全程零位移。上方预留 64 → 0 → 64，最终焦点均归搜索按钮。这两组没有点正文。
- **本轮候选 B08** Q1–Q8 在原文顶部测非空中英文，直接按键以及按帧回执后目标延时 0、4、8 ms，每种各两次。8/8 无滚动，查询非空、先回焦、搜索层移除、按下松开和 click 同段、两栏一次收起，均对应同令牌 IME 收起区间。视口在移除搜索层时为 520，按下回调时均为 818.18，严格窗口 0/8。双端核对原始 ZIP、内含清单和评分器，用本地评分器逐条独立重判。
- Q1、Q5、Q8 的触摸时间戳早于 resize 通知。Q8 以搜索层移除为零点，按下时间戳为 +6.4 ms，按下回调为 +14.4 ms，resize 通知为 +25.1 ms。触摸回调比通知早 10.7 ms 时，直接读出的视口也已恢复。新增 `test_late_resize_notification_does_not_prove_a_contracted_press` 正反对照，用例单独提交于 `4a407c26`，评分器未变。
- **Cold QA** 初次请求安装时，系统安装器显示约 11.65 秒，返回 `INSTALL_FAILED_USER_RESTRICTED`。后续经机主授权单次重试，已安装并复验，详见下节。旧 Cold 1A 回执属于其他签名和旧构建，不并入。
- **缩短采集延迟的补测** M1 在移除搜索层时被本轮实验脚本的组合保护条件拦截。原始轨迹显示按钮先回焦，50.2 ms 后层移除，再过 4.1 ms 收到视口恢复通知。没有发出正文触摸，无法从 `unsafe removal` 推断具体失败项，未做 M2–M4。该次没有加入 8 条点击判定。
- 诊断 D1 对 43 项保护条件分别留证，先回焦 43.4 ms，搜索移除后 1.6 ms 收到视口恢复通知。检查时视口高 520，原段、行框和命中点未变。仅 `bodyMutationPending` 触发，目标段外 IMG 的 `tabindex`、`role`、`data-action`、`aria-label` 各有 4 条待处理记录。正文触摸为 0，未计为成功或漏收栏。该实验专用检查不属于常规矩阵。不把 D1 的原因倒推给 M1。设备已回到桌面，测试搜索草稿可能保留。
- **独立离线对照**。Windows 复用候选 `image_events.js` 开启图片初始化后，同样顺序的 16 条记录阻止了触发，关闭该初始化时两版检查均放行。Mac 用 `node probe-images.cjs` 和实际脚本，在 Chromium 156 的隔离 DOM 移除固定定位表单。0、1、4 张图片分别产生 0、4、16 条待处理属性记录，前后值相等，原段未移动。监听阅读器子树的图片初始化会在搜索表单移除时再次设置这些属性。真机 D1 未采集属性旧值，不能直接据此断言每次写入都同值。
- Mac 另用本地 `node attribute-guard.cjs` 做 11 组离线对照，只有目标外图片的四种同值重复写入通过。真实改值、改后还原、改 src、改文字、插入节点、目标段内图片、几何变化、遮挡、失焦和移除节点均被拦下。两个临时脚本位于上述证据目录。未对手机应用、判分器或系统做这种改动。

### Cold QA 机主确认后的首装与重开

在交接 `00a6a9cd` 后继续验收同一候选。Windows 侧只执行一次授权的 `adb install -R --user 0`，由机主在 MIUI 确认。安装前无同名包或保留数据，安装后核对包名、已装 APK、非调试标记、用户和启动状态。首启前 `stopped`、`notLaunched` 均为真，无进程及任务。没有重装 Tap、操作旧 Cold、清空数据或修改系统设置。结束时回到桌面，新包保留供复用。尚未实测 Cold QA 的下一版本原位更新。

| 同一 APK 的运行顺序 | PID / 任务 | 空库首页 | 退出复查 |
| --- | --- | --- | --- |
| 全新安装首启 | 27739 / 7028 | 通过，首次返回后有提示 | 两次观察完成时间相距 3357 ms |
| 第一次冷重开 | 16254 / 7029 | 通过，无旧提示 | 等待 1511 ms 后复查 |
| 第二次冷重开 | 27666 / 7030 | 通过，无旧提示 | 等待 1501 ms 后复查 |

- 三轮均为 COLD。首页显示 0 篇和完整空库提示。首次启动两次返回间隔 2364 ms。三轮任务都从活动栈和最近任务移除，初查与复查均为同一 PID 正常自退出，未见 SIGSEGV、FORTIFY 或 ANR。两个重开轮次未独立截图确认第一次返回的提示。
- Windows 端检查首启 1008–1361 ms 采集的画面时，首页内容已经完整。三轮首份系统树都只有 2 个节点，后续均为 33 个，最终的应用 XML 字节一致。五份首页应用区域的解码像素摘要相同。首份树缺少节点不能单独证明白屏，采样之间仍可能有短暂异常。
- Mac 核验私有回传 ZIP 的 SHA-256、全部 28 项清单、原失败记录、五份脚本指纹与构建身份。通过 `python3 -B "$RUN/recheck.py"` 调用仓库 `android_ui_evidence.active_task`、`removed` 和 `android_installed_relaunch.verify` 对照首启和两次重开。原始回执在 `target/phone-d1f21be0/xiaomi-owner-receipt/`，本次本地复核目录 `$RUN` 为 `target/phone-d1f21be0/cold-owner-98768/`。仅核对了 Windows 端的像素摘要和观察记录，原始截图未传回。见验收摘要中 `phone.current.coldOwnerRetry`。

### 本机自动化

- `scripts/native_ui/android_field_apks.py` 与 `android_field_device.py` 在隔离 AVD 验证两角色 98766 → 98767 保留数据更新、98768 新装和同包复用。对已装 98768 请求退回 98767 在安装前被拒绝。98767 仅在模拟器演练。正式应用和矩阵包名不变。
- WebView 124.0.6367.219。旧包上把顶部预留设为 64、32、0 CSS px，输入中文后分别偏移 46.18、14.18、0。只在聚焦期设零也不移动，失焦后恢复 64。旧包加新断言运行 `scripts/native_ui/host.py android --suite reader`，预期失败，聚焦前后 309.26，输入后 355.44。原始失败在独立的 `rssr-d1f2-input-check/RSS-Reader/target/red/`，该工作树已撤回本次临时脚本改动，保留失败回执，脚本差异保存在 `regression-on-d1.patch`。
- 当前候选 `scripts/native_ui/host.py android` 和 `scripts/check_ui_feedback_matrix.py --profile android` 重判逐字节一致，B01–B11 共 11/11、35 个断言，含 B08 的 5 个检查。聚焦前后、输入和清空后同为 277.42。矩阵中的非空和空查询各 1 次点按成功，按下时 IME 已隐藏。另在未注入测试样式的当前候选中，同一进程连续 4 次直接输入中文，4 次无位移，焦点移出后顶部预留均恢复。
- 当前候选正常自退出 20 个独立 PID。矩阵宿主、R8 各 2 次，另用固定 Cold QA 包跑 10 次常规确认退出和 6 次首次返回后切桌面、恢复原任务再确认退出。后 16 次用 `scripts/native_ui/android_installed_relaunch.py` 的 `verify` 独立重判，延迟 1500–1502 ms。后 6 次由本地 `resume-sample.cjs` 增加后台往返，均在原 PID 和任务热恢复且空库可读。均为 EXIT_SELF 0，无崩溃记录，未见重开白屏。未把基线的退出计入。
- 正式同源 Web `node scripts/browser/rssr_reader_host_acceptance.cjs`，构建 `dev-3231b623afc4`，Chrome 159.0.8154.110，390 和 1280 CSS px，16/16。`cargo fmt --all --check` 和 `actionlint .github/workflows/ci.yml` 通过。Python `test_android_field.py` 9/9、`test_ui_feedback_matrix.py` 53/53（含 Q8 新增回归，矩阵重判结果不变）、`test_ui_matrix_summary.py` 7/7。Node 22 对 API、服务器验收、工作区响应、启动器、空库重开、任务与点按时序测试 77/77 通过。

### 人工验收

按要求保留待验，H01 VoiceOver、H02 NVDA、H03 TalkBack、H04 Orca、H05 实体边缘手势、H06 实体键盘与中文输入法均未执行，0/6。

## 结果、风险与后续事项

**发布判断**。可以准备下一版，尚不适合直接打 tag。远端 main 和已发布的 [v0.3.0](https://github.com/Develata/RSS-Reader/releases/tag/v0.3.0) 均为 `89d43a1e`。`gh run list --commit` 核对该提交 CI、Pages、Docker、Release 成功，`3231b623` 和 `00a6a9cd` 均无对应远端记录。`cargo metadata --locked --no-deps --format-version 1` 返回 8 个 crate 均为 0.3.0，工作流会校验版本和 tag 一致。

- 建议按 v0.4.0 准备。对 `89d43a1e` 和 `3231b623` 分别使用隔离目标目录，执行 `cargo build --locked --offline -p rssr-presentation --features command-types`，再用 `rustc --edition=2024 --crate-type=lib --emit=metadata` 编译同一独立调用方。旧版穷举匹配通过，当前版本报 E0004，补齐 `LoadEntryInFeeds` 和 `RereadEntryInFeeds` 后通过。最初共用构建缓存的对照误用了旧产物，已作废。独立实现 `Backend` 还须实现无默认值的 `load_reader_entry_scoped`。参见 [Cargo 的兼容性约定](https://doc.rust-lang.org/cargo/reference/semver.html)。
- 更新版本、锁文件和发布说明时注明 Rust 调用方适配及正式 Web 页面与服务端同步更新。再固定发布候选，完成本地检查、同一候选六端验收及远端 CI，合并后核对主线、Pages 和 Docker。若复现有效点按漏收栏、重开白屏或原生崩溃，先保留证据并修复。严格时间窗口属于专项，人工验收另计。此轮未改版本或触发发布。

严判要求同一条轨迹 `focusFirstTap && strictNonempty`，包括非空查询、按钮先回焦、搜索层移除、IME 仍在收起、按下回调时视口仍收缩、有效同段命中并收栏。仅时间戳先于 resize、IME 回执未完成或单独命中不能替代。

真机当前候选 8 次有效点按、2 次未发点，未复现有效点击漏收栏。严格交集 0/8，仍缺有效样本。下一轮先在隔离驱动开启 `attributeOldValue`。只在设备内比较，不导出属性内容。仅当每条记录都属于仍连接、原段外的 IMG，属性为上述四项且旧值非空、逐条等于当前值，才可将其视为重复写入。仍须复核焦点、遮挡、文章、段落、行框、滚动和实时触点，其他变更立即停下。先用同一 Tap 98768 复验，再让原评分器独立判定。如果出现真实漏收栏，先冻结轨迹并写最小失败用例。

[两类历史崩溃](2026-12-18-webview-exit-six-hosts.md) 继续分开追踪。若复现，先固定退出 PID、任务、主进程及系统 crash 日志、故障线程、地址和库 Build ID。分别核对 RenderThread 的 libhwui / destroyFunctor 和 Thread-6 的 libwebviewchromium.so。当前阴性结果不能证明根治。

## 给下一位 Agent 的备注

下轮先核对包名、证书、已装 APK 和夹具，使用[固定包操作说明](../testing/android-field-packages.md)。同一 APK 直接复用，新构建从大于 98768 的版本号开始。设备需已解锁且已授权。系统需要机主确认时停止，不能借助自动点击、改系统设置或卸载绕过。保持原工作树和旧包。未推送或触发远端 CI，历史六端 60/60 属于 `d1f21be0`，本次未完整复验六端。
