# Android 真机输入法收起期间的正文触摸、首次启动与退出取证

- 日期 2026-12-19，作者 Codex。Windows 连接小米真机，Mac 独立复判和运行隔离模拟器。
- 分支 `codex/android-exit-lifecycle`，本批起点 `ce0c7e02`，交接前 HEAD `6b872e036bc0ee4a6508b63076fc3ab331ac1371`。
- 固定产品候选 `ce7818ea0c34403024b3cdca08409ba93616f9eb`。相关提交 `d6a460c3`、`af16131e`、`6b872e03`，无 tag 或发布。
- 状态 `validated`，仅限以下专项。见[逐次记录与构建摘要](../testing/evidence/2026-12-19-android-ime-window.json)、[同日稍早的 6 次退出及 B08](./2026-12-19-android-phone.md)和[原候选的两版 WebView 对照](./2026-12-18-webview-exit-six-hosts.md)。

## 工作摘要

真机首次取得两条可确认按下前搜索已移除、按钮已回焦、按下和点击都处于视口收缩期且命中原段的样本。两次都收栏，查询均为空。另一次相同时机按下，点击时换段。未复现一次有效点击原段后仍不收栏。新增 3 次真机 R8 退出都正常。未复现持续未就绪。保留非空查询时序缺口，不推断产品偶发已修复。

## 影响范围

- 小米 2201123C，Android 15 / API 35，Google WebView 157.0.8103.50。沿用调试隔离包 `io.github.develata.rssreader.fieldce78` 和不可调试包 `io.github.develata.rssreader.fieldce78r8`。Mac 重新核对两份 APK 与内含的 ARM64 库。阅读器使用隔离夹具。真机未更改系统设置，未重装、清库、强停或操作其他应用的数据。
- 只改 Android 自动化、测试及文档。固定候选至本批的应用、资源、构建支持文件和 Rust 依赖未变。原主检出两处修改与 PR #85 的独立工作树均保留。远端 `main@9cb28cc3`、#85 HEAD `e605263e`、合并候选 `7c2dc349` 与上次一致。未推送、合并、发布或触发远端工作流。

## 关键变更

- `d6a460c3` 先将三种时间观察和启动、退出取证要求写入[验收矩阵](../testing/release-ui-coverage-matrix.md)。
- `af16131e` 在[首页采集](../../scripts/browser/android_release_home.cjs)记录主节点边界和首次未就绪后的独立截图。只在原 PID 持有前台时采集，截图失败不重启。零面积标题不算就绪。[离线校验](../../scripts/android_ui_evidence.py)按工作流核对启动 PID、有效末次样本与系统 XML。[任务退出](../../scripts/browser/android_task_state.cjs)断言失败时，仍分开记录该 PID 的 crash、进程事件、退出信息与各自采集错误，保留原断言。调试包和不可调试包共用。
- `6b872e03` 新增[离线时序分析](../../scripts/android_search_timing.py)，复用现有 `search_tap`，分开输出按下时机和完整点按判定。新增[浏览器受控重放](../../scripts/browser/reader_tap_timing.test.cjs)和[判分反例](../../scripts/test_ui_feedback_matrix.py)。无新依赖。浏览器重放使用实际阅读器监听器和合成事件，单独验证规则。

## 验证与验收

### 真实手机 B08 专项

Windows 端先记录分组计划，再用 `timing.cjs`、`focus.cjs`、`strict.cjs` 驱动原生 WebView，使用与 `3241c48a` 摘要一致的观察器。固定 PID 4375、392 CSS px、`reader:100` 第 9 个非空段落。先让输入法显示，按 CDP Esc 后每次最多发一对触摸，未补点。只在观察期间采集输入法日志和界面事件。第 6 次预定点关闭图标，按钮中心 y=30.73，小于可视视口起点 298.18，未送出图标或正文触摸。没有切换系统中英文输入法。

共 14 次准备，13 次正文触摸。13 次滚动差均为 0，两栏各隐藏一次，页面错误为零。以下分组互斥。

| 试次 | 条数 | 观察与判定 |
| --- | ---: | --- |
| 9、13 | 2 | 空查询。按下前已观察到移除和回焦，偏移一直为 298.18，按下、抬起、click 都命中原段。严格窗口完整通过。 |
| 10 | 1 | 空查询。符合严格按下时机，抬起时仍命中，click 时偏移归零，y 从 546 变为 248，换段。判失败。 |
| 8 | 1 | “阅读”。触摸回调时已关闭且三次均命中，原轻点判据通过。移除回调晚于按下事件时间 21.0 ms，不能证明按下前已移除。 |
| 7 | 1 | “阅读”。移除回调晚于按下事件时间 22.3 ms，click 换段。判失败。 |
| 1、3、4、5、11、12 | 6 | 采点偏移 298.18，按下已归零，触点从一开始就落入其他段落。判失败。 |
| 2、14 | 2 | “阅读”。视口恢复后完整命中。第 2 次按下回调早于系统隐藏完成 448 ms，第 14 次晚于完成 1,285 ms。均为收稳对照。 |
| 6 | 1 | 图标不在可视范围内，未执行。 |

严格窗口的 3 次按下中 2 次完整通过，1 次在合成点击时换段。全组 5 次符合原轻点判据的输入均收栏。8 条换段轨迹不能算有效点按。结果不用于估计用户故障率，也不增加正式 B08 工作流分数。

**如何读时序。** `search-removed.now` 是观察回调，给出了保守的先后证据。正值表示按下事件时间晚于该观察。输入法取同包、同 PID、同一请求标识的 `onRequestHide` 和 `onHidden`，排除另一个动画状态回调标识。设备侧 `wallMs` 记录送达时刻，估计事件时刻需扣除 `now - time`。时钟原点差超过 2 ms 或与毫秒边界过近时不作时序认定。该证据证明视口仍有偏移、系统尚未回报隐藏，不能确定键盘动画的具体画面。

| 试次 | 移除至按下 | 回焦至按下 | 派发延迟 | 隐藏请求至按下回调 | 按下回调至隐藏完成 | click 命中原段 |
| --- | ---: | ---: | ---: | ---: | ---: | --- |
| 9 | 20.8 ms | 14.1 ms | 14.8 ms | 28 ms | 481 ms | 是 |
| 10 | 19.4 ms | 13.4 ms | 17.8 ms | 30 ms | 485 ms | 否 |
| 13 | 17.5 ms | 11.7 ms | 19.1 ms | 31 ms | 494 ms | 是 |

8 条“阅读”均先回焦，31.8–54.2 ms 后观察到移除。5 条空查询中 4 条先观察到移除，5.8–7.4 ms 后回焦，还有 1 条顺序相反。[导航入口](../../crates/rssr-app/src/components/app_nav.rs)切换状态后请求回焦，并未保证渲染提交与回焦的先后。样本不能证明由中文、具体输入法或 WebView 单独导致。

### 真机启动与退出

Windows 另用 `exit.cjs` 顺序执行恢复后退出、快速双返回、确认退出。每次仅发一次启动意图，未就绪时不按返回。三组 PID / 任务号为 5516 / 7005、6045 / 7006、11865 / 7007。即时及间隔 1,150 ms 后再查的任务与系统退出记录一致，均移除 Activity 与最近任务，`EXIT_SELF`、状态 0，无 SIGSEGV、FORTIFY 或 ANR。

3 次冷启动的本包层级均由 2 节点变为 33 节点。首次层级与随后截图相隔 1,941–2,080 ms，Windows 端 OCR 均已识别首页。两次观察之间应用可能已经绘制。热恢复保持原 PID 和任务，首份层级就绪。真机 7 份 XML、8 张截图留在 Windows。Mac 核对回执、摘要与 Windows 记录，未复看真机原图。

### 本地自动化与模拟器

- Node 22.24.0、Playwright 1.64.1。原 Node 35/35，Python 矩阵 35/35。旧采集器对新增 3 个场景失败，原离线校验放过 26 组矛盾样本。新增时序分析开发中另捕获未送出、非可信 Esc 和动画请求混淆，负例均已保留。
- `node --test scripts/browser/android_task_state.test.cjs scripts/browser/android_launcher.test.cjs scripts/browser/reader_tap_timing.test.cjs` 39/39。CI 的 API 流量、服务验收、工作区响应与 Android 启动工具组合 20/20，含重复的启动测试，不相加。
- `python3 scripts/check_ui_feedback_matrix.py` 核对 66 项定义与 74 个入口。`python3 scripts/test_ui_feedback_matrix.py` 44/44，`python3 scripts/test_ui_matrix_summary.py` 4/4。`ruff check scripts/android_search_timing.py` 通过。
- 独立 API 35 模拟器，WebView 133.0.6943.137。固定候选输入与隔离资料库，运行 `android_release_exit_workflow.cjs` 和 `rssr_back_navigation_acceptance.cjs` 的 `--home-only true`、`--reader-only true --reader-host true`。不可调试包 3/3、调试包首页 5/5、阅读器 9/9。B08–B11 离线重判分别 5、3、3、2 项通过。4 个退出 PID 延迟复查 crash 缓冲为空。已核对包与端口无残留并停止模拟器。
- 模拟器两次冷启动首次 XML 仅 2 个节点，分别晚 303、332 ms 的截图与按返回前首页逐字节一致，下一份 XML 为 34 个节点。此间隔含采集与写文件开销，不能当作首帧耗时。
- 旧档在干净的 `ce7818ea` 检出重跑 `exit-audit.py`，`exits.json` 和 `trials.json` 与原档逐字节一致。历史六端 60/60 不作本轮重跑结果。未重跑 Web、Pages、macOS、Linux 或 Windows 桌面原生应用。

### 人工验收

按约定暂缓 H01 VoiceOver、H02 NVDA、H03 TalkBack、H04 Orca、H05 实体边缘手势、H06 实体键盘与中文输入法，均未执行，0/6。

## 结果

完成本轮本地专项和自动化回归。产品交互、退出路径与首次启动逻辑保持原状。无合并或发布结论。

## 风险与后续事项

- 尚无非空查询下的严格完整命中。下一次优先采一组非空查询在移除前后、回焦前后的真实输入，保留首份失配。若已确认同段有效触摸、无选区和回焦取消，超过 280 ms 两栏仍可见，再以该轨迹做最小失败用例。不能靠等待或改投另一段提高通过率。
- 旧 `3cf8c379` 的两次 SIGSEGV 分别为 PID 20213 的 RenderThread / HWUI destroyFunctor，销毁后 149 ms，访问 0x40，以及 PID 3187 的 Thread-6 / libwebviewchromium.so，915 ms，访问 0x0 且伴随 FORTIFY 和 EGL 错误。尚未证明同根或永久消除。再现时分 PID 和线程留存 tombstone、Activity 销毁事件、进程退出信息及 crash。
- 旧模拟器 PID 12805 连续 9 次未见首页，最后 8 份均停在 4 节点，主区域高度为零。尚无同步截图，不能由本次短暂外壳解释。下次先比较首份、末份 XML 与邻近截图及渲染进程，再决定是否涉及挂载或绘制。

## 给下一位 Agent 的备注

私有本地文件 `RSS-Reader-ce7818ea-android-ime-window-20261219.zip`，SHA-256 `3962a5686cd37bd1d32cadfe5093c99b47c74637d75d55a3f11e51295a847952`。重新解压后 90 项摘要均通过。从本批脚本检出执行下列命令，EVIDENCE 指向解压目录。原始轨迹以二进制读取，避免 CRLF 转换。现场脚本仅供审计，不要在真机运行会清库的模拟器脚本。

```sh
(cd "$EVIDENCE" && shasum -a 256 -c SHA256SUMS)
python3 -B "$EVIDENCE/verify.py" | cmp - "$EVIDENCE/verdict.json"
python3 -B scripts/android_search_timing.py "$EVIDENCE/received/field/focus/trial-9.json"
python3 -B scripts/android_search_timing.py "$EVIDENCE/received/field/focus/trial-10.json"
python3 -B scripts/android_search_timing.py "$EVIDENCE/received/strict/reader/trial-13.json"
```
