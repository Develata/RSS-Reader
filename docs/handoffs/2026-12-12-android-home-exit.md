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
- CI 使用已有的 ARM64 构建与同一个模拟器。隔离可调试包承担资料库、读写与 WebView 验收，正式包名的 Release APK 开启 R8 并用当天生成的临时密钥签名。Release 驱动检查已安装 APK 的摘要与不可调试标志，从 Android 辅助功能树取提示原文，从 Activity 和最近任务分别取退出记录。设备已有该包时会停止，避免覆盖已有资料。

## 已执行的验证

| 入口 | 本地结果 |
| --- | --- |
| `cargo test -p rssr-app --locked hooks::use_mobile_back_navigation` | 19 项通过，含快速双击、截止时刻、定时器与按键两种到达顺序、旧轮次、恢复前台及页面交接。 |
| `cargo test --workspace --locked -- --test-threads=1` | 首次全量运行 1397 项通过，6 项按测试声明忽略。随后新增的截止前按键迟到用例已通过专项测试。 |
| `cargo fmt --all --check` 和全工作区 Clippy | 通过。正式 wasm 与 Android ARM64 目标检查通过。 |
| `python3 scripts/check_ui_feedback_matrix.py` 和 `scripts/test_ui_feedback_matrix.py` | 66 条定义，80 个源码字面入口，15 项判定器测试通过。以“退到后台”代替退出断言或用可调试包代替 Release 时，判定器拒绝通过。 |
| Android 15 ARM64，隔离测试包 | 修复工作树的提示可见约 5.01 秒。任务 13 退出后两个列表均为空；重开为任务 14，文章 100 的收藏值仍为 true。快速连按后两个列表再次清空。 |
| Android 15 ARM64，正式包名 R8 Release | 首次按键保留任务 25，辅助功能树读到完整提示。确认后两个列表均为空。重开为任务 26，快速连按后任务也被移除。 |

按矩阵的本地命令运行 `scripts/native_ui/host.py android` 可执行全部 11 条 Android 流程。返回报告为 `android/back/acceptance.json`，发布包报告为 `android/release-exit/acceptance.json`，旁附系统截图和辅助功能树。每次运行记录实际 APK、R8 映射摘要与源码提交。上述任务编号来自本地复现和修复工作树；PR 中的 CI 链接对应推送后的候选。

## 未验范围

本轮原生复现在模拟器完成。TalkBack 的实际播报列入 H03，实体设备边缘返回手势列入 H05，两项都列明操作和预期反馈。PR 保持草稿状态，未发布新版本。
