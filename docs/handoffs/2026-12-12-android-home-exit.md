# Android 首页双返回退出

- 日期为 2026-12-12，执行者为 Codex。工作分支为 `codex/ui-experience-acceptance`，目标为 `main`，交付到 [PR #85](https://github.com/Develata/RSS-Reader/pull/85)。复现基线为 `e7b58d5cf1f1`，当时远端主线为 `9cb28cc3e192`。本记录与产品修复同一提交，可用 `git log -1 --diff-filter=A -- docs/handoffs/2026-12-12-android-home-exit.md` 定位。
- 产品改动集中在 Android Activity、系统按键传输和首页返回策略。验收改动涉及原生包准备、设备驱动和[用户流程矩阵 B09–B11](../testing/release-ui-coverage-matrix.md#原生-ci-与实机留证)。

## 复现与原因

在 Android 15 / API 35 的独立 ARM64 模拟器安装基线 APK。从启动器打开文章首页，按一次系统返回能看到“再按一次返回键退出”。五秒内第二次返回时，正式包名的 R8 Release 仍在前台。系统日志记录 JNI 调用抛出 Java 异常，R8 的 `usage.txt` 列出了已移除的 `MainActivity.exitToBackground()`。使用相同退出判据重放，基线 Release 的任务 27 仍在 Activity 栈和最近任务中。基线可调试包退到了桌面，任务 8 也仍在这两个列表中。原来的验收只检查前台切换，两种行为都需要更精确的判据。

Rust 用名字调用 Activity 方法，优化器看不到静态调用方。旧实现还把确认退出映射到 `moveTaskToBack`，首页容量为一的通道可能合并两次快速按键。R8 的基线裁剪清单中同时出现主题 CSS 导入、取消导入和导出三个 JNI 入口。

## 实现与验收

- Rust 私有策略按系统按键的单调时间判断五秒期限，提示代次隔离旧定时器。首页可接收连续两次返回，阅读页导航继续合并重复返回。浮层、正在保存的编辑器、系统 Home 键及恢复前台各沿用自己的处理路径。
- Kotlin 在 UI 线程结束根 Activity 并移除最近任务。这一退出契约由两份 Android 系统记录共同验证；进程缓存由系统管理。四个按名字调用的 JNI 入口均显式保留，构建检查 R8 最终保留的 JVM 签名。
- B09 检查第一次提示、超时及 Home 键恢复。B10 要求两份系统记录里都找不到原任务，并从启动器打开新任务，读回同一文章刚保存的收藏值。B11 用一条 `adb shell input keyevent 4 4` 发送两次独立按键，中间不等提示或动画。B01、B02 继续覆盖弹层、保存及路由返回优先级。
- CI 使用已有的 ARM64 构建与同一个模拟器。隔离可调试包承担资料库、读写与 WebView 验收，正式包名的 Release APK 开启 R8 并用当天生成的临时密钥签名。Release 驱动检查已安装 APK 的摘要与不可调试标志，从辅助功能树确认启动首页，用系统截图和简体中文 OCR 比对首按前后出现的整行提示，再从 Activity 和最近任务分别取退出记录。设备已有该包时会停止，避免覆盖已有资料。

## 已执行的验证

| 入口 | 本地结果 |
| --- | --- |
| `cargo test -p rssr-app --locked hooks::use_mobile_back_navigation` | 19 项通过，含快速双击、截止时刻、定时器与按键两种到达顺序、旧轮次、恢复前台及页面交接。 |
| `cargo test --workspace --locked -- --test-threads=1` | 修复提交 `296a2fa7da35` 全量 1398 项通过，6 项按测试声明忽略。 |
| `cargo fmt --all --check` 和全工作区 Clippy | 通过。正式 wasm 与 Android ARM64 目标检查通过。 |
| `python3 scripts/check_ui_feedback_matrix.py` 和 `scripts/test_ui_feedback_matrix.py` | 66 条定义，80 个源码字面入口，17 项判定器测试通过。以“退到后台”代替退出断言或用可调试包代替 Release 时，判定器拒绝通过。 |
| Android 15 ARM64，隔离测试包 | 修复工作树的提示可见约 5.01 秒。任务 13 退出后两个列表均为空；重开为任务 14，文章 100 的收藏值仍为 true。快速连按后两个列表再次清空。 |
| Android 15 ARM64，正式包名 R8 Release | 首次按键保留任务 25，辅助功能树读到完整提示。确认后两个列表均为空。重开为任务 26，快速连按后任务也被移除。 |

按矩阵的本地命令运行 `scripts/native_ui/host.py android` 可执行全部 11 条 Android 流程。首页返回有独立会话，报告为 `android/home/acceptance.json`。路由与弹层记录在 `android/back/acceptance.json`，发布包报告为 `android/release-exit/acceptance.json`，旁附系统截图和辅助功能树。每次运行记录实际 APK、R8 映射摘要与源码提交。上述任务编号来自本地复现和修复工作树；PR 中的 CI 链接对应推送后的候选。

## 托管运行与设计回读

修复提交 `296a2fa7da35` 在本地通过 11 条 Android 流程。Release 的任务 33 在确认后从两份系统记录中消失，新任务 34 也在快速连按后移除。隔离测试包中的首次提示持续 5.001 秒，重开后再次读到了文章 100 的收藏值。正式 Web 的 40 条、Pages 的 1 条、原生 macOS 的 2 条均完成本地回放。

[首次托管运行](https://github.com/Develata/RSS-Reader/actions/runs/48881697428) 暴露出三个验收时序问题。一次页面绘制用了 588 ms，原断言用绘制时长推断导航是否赶在位置采集超时前。现在在拦截回复的同一轮点击设置入口，以不同的目标页面检查旧返回失效，再用真实系统键返回。DocumentsUI 场景在每次打开前等待窗口获得输入焦点，检查导入按钮的系统坐标和受信任点击。Release 启动时允许重新读取临时空的辅助功能树。在本地复验中，系统截图已显示确认文字，而冷启动的辅助功能树读取错过了五秒提示。当前检查从同一次按键直接取屏，保存按键前后的图片和识别文本，要求匹配完整一行。首页三条流程使用独立会话，其他导航断言失败时仍运行首页验证。判定器要求快速双返同时具备独立首页会话和 Release 回执，离线复核还检查两张截图各自的摘要以及 OCR 中完整提示从无到有。

调整驱动后，重新安装同一产品修复提交的两个 APK，11 条 Android 流程全部通过。macOS 和 Debian 两套 Tesseract 均从系统截图中识别出完整提示，按键前的截图均未检出该文案。

Penpot「03 · 文章工作区」新增画板「09 · Android / 首页系统返回」，包含首次提示和其余六种操作反馈。已核对 16 个可编辑图层，导出检查排版并回读保存版本「PR #85 · Android 首页双返回退出 · B09–B11」。[打开文章工作区](https://penpot.develata.me/?screen=workspace&team-id=f154fe8d-b0f4-80be-8008-d6e9bdc70b86&file-id=cadc1646-c70c-8009-8008-d6f40c2d8fdc&page-id=63fc74ca-8324-800c-8008-d92fcf1249ff)

## 未验范围

本轮原生复现在模拟器完成。TalkBack 的实际播报列入 H03，实体设备边缘返回手势列入 H05，两项都列明操作和预期反馈。PR 保持草稿状态，未发布新版本。
