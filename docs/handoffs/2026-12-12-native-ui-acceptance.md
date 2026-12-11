# 原生宿主操作与反馈验收

- 日期为 2026-12-12，执行者为 Codex，交付至 [PR #85](https://github.com/Develata/RSS-Reader/pull/85)。
- 分支为 `codex/ui-experience-acceptance`，目标为 `main`。开工时远端主线为 `9cb28cc3e192`，上一轮 PR 头为 `2cc57915a861`。产品修复分别见 `74acb927`（搜索输入）、`728adccc`（系统字号）、`c89379b8`（CSS 编辑）和 `3836b965`（系统栏）。此次交付为草稿 PR。

## 工作摘要

原矩阵中的两条 Windows 流程和三条 Android 流程缺少宿主执行记录。这五条流程分别是 Windows 返回与弹层、Windows 阅读快捷键、Android 返回与保存门禁、Android 连按返回与前后台，以及 Android 阅读状态、图片与快捷键。每条流程都使用 100 篇文章、6 个来源的隔离资料库。原 P02 拆为七条可自动化流程（W03、B04–B07、G01–G02）和六条独立人工项（H01–H06）。完整矩阵有 57 条流程，登记 84 个公开操作入口，其中 80 个由源码字面量扫描发现，4 个由动态目录渲染产生。[逐项操作、反馈与判定](../testing/release-ui-coverage-matrix.md)

## 影响范围与关键变更

- 搜索框交给系统处理逐键编辑、选区与组词，Rust 记录草稿，显式清除同步重置输入。Android 快速输入 `baseline` 在修改前可丢成 `bine`。回归连续输入三次，再提交并清除，直接读回实际输入框。Linux 桌面还复现了 CSS 编辑框在快速连打时丢字。编辑框保留输入、选区和组词，文件、预设及资料库的有效替换由设置会话统一驱动。
- Android 字号变化由 MainActivity 原地处理，WebView 的文字缩放同时跟随系统。此前在 API 35 前台切系统字号会重建 Activity，本地模拟器的渲染线程会退出。现在检验原进程、原页面、实际字形高度、四项阅读操作的位置与收藏反馈。
- Android 15 的三键导航可覆盖设置保存按钮。修复前按钮纵向屏幕边界为 2183–2310 px，系统导航栏从 2208 px 开始，按钮中心落在系统栏内。Android 宿主现在将系统栏和挖孔所占的空间从 WebView 区域扣除。同一设备修复后，按钮纵向边界为 2050–2179 px。文件流程用无障碍树定位并实际触摸保存，同时核对可信点击、保存成功文字及独立读库。系统文件面板返回应用后，离页操作等待实际输入窗口与可访问按钮就绪，再从系统点按首页。
- Windows 在真实 WebView2 验证返回与阅读规则，文件面板使用 UI Automation；Android 在实际安装的测试 APK 内验证系统返回、剪贴板、字号和 DocumentsUI；Linux 在独立 X11 和 D-Bus 会话中用系统键盘、AT-SPI 和原文链接处理器核对结果。
- 宿主负责进程、设备映射、独立资料库和清理。矩阵逐行核对宿主、源码提交、二进制摘要、实测视口与指定断言；缺席或失败可追溯到原始报告。见 [宿主驱动](../../scripts/native_ui/host.py) 和 [逐行判定器](../../scripts/check_ui_feedback_matrix.py)。

## 验证与验收

- `cargo fmt --all --check`、工作区 Clippy 和 `cargo test --workspace --locked` 通过，工作区测试 1395 项。矩阵反例 14 项、Node 工具 17 项，以及 CI 工作流语法检查通过。
- Windows WebView2 的 W01、W02、W03 全部通过。原生应用在 1280 和 390 CSS px 运行，验证快捷键切篇前的位置和回退恢复；系统面板各执行一次取消和打开，显式保存后重进设置，后续离页只丢弃未保存草稿。[Windows 逐行结果与原始回执](https://github.com/Develata/RSS-Reader/actions/runs/48854992617/job/150230351402)
- macOS ARM64 的 WKWebView 通过 P03、P04。Linux 本地 Debian 12、WebKitGTK、Xvfb 通过 G01、G02。实际操作包括长列表 Page Down/Up、外部处理器收到选中文章的完整 URL、取消文件选择后逐字保留原草稿、预览以及显式保存后的 SQLite 值。[Linux 运行](https://github.com/Develata/RSS-Reader/actions/runs/48854992617/job/150230351416)
- Android 15 ARM64 本地和托管的 API 35 模拟器均通过 B01–B07。系统输入法先消费第一次返回，系统长按选中的 `Reading` 可粘贴进搜索。字体配置从 1.0 调到 2.0 时，真实标题字形从 17.45 增至 35.27 CSS px；四个底栏操作各宽约 90.27 CSS px，中心均能命中。系统文件选择的十个分支包含取消、有效 CSS、读取失败、大小边界、迟到结果与重新进入后的持久化。[Android 托管运行](https://github.com/Develata/RSS-Reader/actions/runs/48854992617/job/150233512800)
- 本地运行命令和原始报告目录结构见[矩阵复现说明](../testing/release-ui-coverage-matrix.md#证据判定)。每个套件的 SQLite 独立于其他套件；复制种子前完成 WAL checkpoint，Android 端再核对所复制文件的 SHA-256。文件用例使用设备内独立的只读 SQLite 连接，核验 100 篇合成标题与 6 个来源后读取已提交设置。

### 离线复核

[流程结果与源报告摘要](../testing/evidence/2026-12-12-native-ui/workflow-summary.json)列出每个平台、提交和断言数。四个原生宿主的原始报告随仓库保存。Windows、Android 和 Linux 共用 GitHub 为 PR 生成的合并提交，macOS 在本机运行同一 PR 分支的提交。下列命令从原始报告重新判定，并将结果写到本地构建目录。

```bash
evidence=docs/testing/evidence/2026-12-12-native-ui
for host in windows android linux; do
  python3 scripts/check_ui_feedback_matrix.py --profile "$host" --evidence "$evidence" \
    --commit 61dda5150a9fdfd6e3afc68e1e6a9b746c976141 --output "target/native-recheck/$host.json" || exit 1
done
python3 scripts/check_ui_feedback_matrix.py --profile macos --evidence "$evidence" \
  --commit 03456cdd354382219445d96d4aac2c341ef68c43 --output target/native-recheck/macos.json
```

同一台 Android 15 ARM64 模拟器在 `d848e9e3` 与 `3836b965` 的保存操作前分别采集了点按目标、系统屏幕画面和 APK 摘要。修复前系统拦截点按，修复后屏幕出现保存回执，重新加载与读库结果均正确。[修复前](../testing/evidence/2026-12-12-native-ui/android-save-before.png) · [修复后](../testing/evidence/2026-12-12-native-ui/android-save-after.png) · [两次测量](../testing/evidence/2026-12-12-native-ui/android-save-comparison.json)

## CI 与性能

Windows 和 Linux 的原生任务并发；Linux 直接复用既有应用构建任务。Android 的模拟器任务消费 `android-smoke` 的 ARM64 应用和 Web 任务的造库工具。测试 APK 与常规 APK 的 `libmain.so` 必须逐字节相同。一次启动和安装服务所有 Android 套件，套件间独立启动应用并重置测试包。完整运行内同一宽度的阅读底栏专项只执行一次。Windows 的 Cargo 缓存只含独立构建目录，Linux 图形回执和 Android 打包输入存放在 runner 临时目录。一次失败运行曾把旧证据恢复到下一轮，新的目录布局保留了拒绝复用旧回执的检查。原始与逐流程报告随 CI 上传。[CI 工作流](../../.github/workflows/ci.yml)

在 `03456cdd` 对应的 CI 中，18 个作业全部通过，从创建到总门禁完成用时 11 分 4 秒。Windows 用时 4 分钟，包含 Linux 图形验收的 `rssr-app` 作业用时 3 分 5 秒，Android 打包用时 4 分 54 秒。三者在同一秒内启动。托管 Android 模拟器随后用时 5 分 44 秒。同一候选的 CI 与 Pages 共执行 49 条流程，本机 macOS 另通过 2 条。每项的反馈、平台和原始报告摘要均已重新核对。[CI](https://github.com/Develata/RSS-Reader/actions/runs/48854992617) · [Pages](https://github.com/Develata/RSS-Reader/actions/runs/48854992185)

### 阅读段落恢复的追加复核

归档后的 Windows 复跑有一次报出 32px 的滚动坐标差。旧回执只有按键时的整页坐标，无法还原那次返回时的段落位置。阅读契约按正文块和视口偏移恢复。W02、B03 现在在实际按键时记录可见段落的序号、文本和上边距，返回后要求同一段文字仍在原视口位置，原有 3px 容差继续生效。受控的快捷键输入验收保留 0.5px 精度。初始化使用标题上的普通点击结束旧校正，避免滚轮动画与测量同时进行。

本机同源 Web 在 1280 及 390px 各运行两种情况。布局稳定时，按 J 前和返回后均为 900px。用方向键切文后，在原文段落上方加入 96px 再返回，整页坐标从 900 变为 996px，两种宽度都回到同一段落且视口偏移差为零。Windows 与 Android 在各自宿主执行同一个受控重排。[四组实测](../testing/evidence/2026-12-12-native-ui/reader-paragraph-return.json) · [PR 当前宿主检查](https://github.com/Develata/RSS-Reader/pull/85/checks)

## 实机边界

H01–H04 分别需要 VoiceOver、NVDA、TalkBack、Orca 的实际语音与焦点核对，H05 需要实体屏幕边缘手势，H06 需要实体键盘和中文输入法候选窗。这六项均待人工验收。矩阵为每项分别列出操作、逐步预期、软件与设备版本及留证方式。[实机操作表](../testing/release-ui-coverage-matrix.md#原生-ci-与实机留证)
