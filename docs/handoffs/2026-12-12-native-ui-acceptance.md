# 原生宿主操作与反馈验收

- 日期为 2026-12-12，执行者为 Codex，交付至 [PR #85](https://github.com/Develata/RSS-Reader/pull/85)。
- 分支为 `codex/ui-experience-acceptance`，目标为 `main`。开工时远端主线为 `9cb28cc3e192`，上一轮 PR 头为 `2cc57915a861`。本轮产品提交为 `74acb927`、`728adccc`。发布标签为 N/A。

## 工作摘要

原矩阵中的两条 Windows 流程和三条 Android 流程缺少宿主执行记录。现在每条流程都能由对应操作系统在新造的 100 篇文章、6 个来源资料库里执行。原 P02 拆为七条可自动化流程和六条独立人工项。完整矩阵有 57 条流程，登记 84 个公开操作入口，其中 80 个由源码字面量扫描发现，4 个由动态目录渲染产生。[逐项操作、反馈与判定](../testing/release-ui-coverage-matrix.md)

## 影响范围与关键变更

- 搜索框交给系统处理逐键编辑、选区与组词，Rust 记录草稿，显式清除同步重置输入。Android 快速输入 `baseline` 在修改前可丢成 `bine`。回归连续输入三次，再提交并清除，直接读回实际输入框。Linux 桌面还复现了 CSS 编辑框在快速连打时丢字。编辑框保留输入、选区和组词，文件、预设及资料库的有效替换由设置会话统一驱动。
- Android 字号变化由 MainActivity 原地处理，WebView 的文字缩放同时跟随系统。此前在 API 35 前台切系统字号会重建 Activity，本地模拟器的渲染线程会退出。现在检验原进程、原页面、实际字形高度、四项阅读操作的位置与收藏反馈。
- Android 15 的三键导航可覆盖设置保存按钮。修复前按钮纵向屏幕边界为 2183–2310 px，系统导航栏从 2208 px 开始，按钮中心落在系统栏内。Android 宿主现在将系统栏和挖孔所占的空间从 WebView 区域扣除。同一设备修复后，按钮纵向边界为 2050–2179 px。文件流程用无障碍树定位并实际触摸保存，同时核对可信点击、保存成功文字及独立读库。
- Windows 在真实 WebView2 验证返回与阅读规则，文件面板使用 UI Automation；Android 在实际安装的测试 APK 内验证系统返回、剪贴板、字号和 DocumentsUI；Linux 在独立 X11 和 D-Bus 会话中用系统键盘、AT-SPI 和原文链接处理器核对结果。
- 宿主负责进程、设备映射、独立资料库和清理。矩阵逐行核对宿主、源码提交、二进制摘要、实测视口与指定断言；缺席或失败可追溯到原始报告。见 [宿主驱动](../../scripts/native_ui/host.py) 和 [逐行判定器](../../scripts/check_ui_feedback_matrix.py)。

## 验证与验收

- `cargo fmt --all --check`、工作区 Clippy 和 `cargo test --workspace --locked` 通过，工作区测试 1395 项。矩阵反例 14 项、Node 工具 17 项，以及 CI 工作流语法检查通过。
- Windows WebView2 的 W01、W02、W03 全部通过。原生应用在 1280 和 390 CSS px 运行，验证快捷键切篇前的位置和回退恢复；系统面板各执行一次取消和打开，显式保存后重进设置，后续离页只丢弃未保存草稿。[Windows 逐行结果与原始回执](https://github.com/Develata/RSS-Reader/actions/runs/48850657815/job/150214979736)
- macOS ARM64 的 WKWebView 通过 P03、P04。Linux 本地 Debian 12、WebKitGTK、Xvfb 通过 G01、G02。实际操作包括长列表 Page Down/Up、外部处理器收到选中文章的完整 URL、取消文件选择后逐字保留原草稿、预览以及显式保存后的 SQLite 值。
- Android 15 ARM64 本地通过 B01–B07。系统输入法先消费第一次返回，系统长按选中的 `Reading` 可粘贴进搜索。字体配置从 1.0 调到 2.0 时，真实标题字形从 17.45 增至 35.27 CSS px；四个底栏操作各宽约 90.27 CSS px，中心均能命中。系统文件选择的十个分支包含取消、有效 CSS、读取失败、大小边界、迟到结果与重新进入后的持久化。
- 本地运行命令和原始报告目录结构见[矩阵复现说明](../testing/release-ui-coverage-matrix.md#证据判定)。每个套件的 SQLite 独立于其他套件；复制种子前完成 WAL checkpoint，Android 端再核对所复制文件的 SHA-256。文件用例使用设备内独立的只读 SQLite 连接，核验 100 篇合成标题与 6 个来源后读取已提交设置。

## CI 与性能

Windows 和 Linux 的原生任务并发；Linux 直接复用既有应用构建任务。Android 的模拟器任务消费 `android-smoke` 的 ARM64 应用和 Web 任务的造库工具。测试 APK 与常规 APK 的 `libmain.so` 必须逐字节相同。一次启动和安装服务所有 Android 套件，套件间独立启动应用并重置测试包。完整运行内同一宽度的阅读底栏专项只执行一次。Windows 的 Cargo 缓存只含独立构建目录，Linux 图形回执和 Android 打包输入存放在 runner 临时目录。一次失败运行曾把旧证据恢复到下一轮，新的目录布局保留了拒绝复用旧回执的检查。原始与逐流程报告随 CI 上传。[CI 工作流](../../.github/workflows/ci.yml)

## 实机边界

H01–H04 分别需要 VoiceOver、NVDA、TalkBack、Orca 的实际语音与焦点核对，H05 需要实体屏幕边缘手势，H06 需要实体键盘和中文输入法候选窗。这六项均待人工验收。矩阵为每项分别列出操作、逐步预期、软件与设备版本及留证方式。[实机操作表](../testing/release-ui-coverage-matrix.md#原生-ci-与实机留证)
