# v0.5.2 文档复核、列表缩窗与 Android 取证

- 日期：2026-12-31
- 作者 / Agent：Codex
- 分支：`codex/v052-release-docs` 已合入 `main`，后续工作在本地 `codex/fix-directory-resize`
- 当前 HEAD：`224ee696fd32c6fa9b4ab5804e6dd0acb016db73`（交接前）
- 相关 commit：产品构建 `435abddb41337fb40209239a1e969f4819f048c1`，测试 `e98bac39`、`224ee696`，交接随本记录提交
- 相关 tag / release：[v0.5.2](https://github.com/Develata/RSS-Reader/releases/tag/v0.5.2) 仍指向 `b99f1987`
- 状态：`validated`（下述本地范围）

## 工作摘要

发布文档已上线。列表缩窗时，浏览器可以在宿主回报抽屉布局之前释放旧侧栏。另修正 Android 退出采集器误认旧 WebView 沙箱的情况。B08 严格时序和两种历史崩溃仍在跟踪。

## 影响范围

- 线上仅改发布文档。未移动标签、替换下载件或修改工作流。
- 本地产品只改 [列表 CSS](../../assets/styles/reading-workspace.css)。[设计约定](../design/css-complete-shell.md)和浏览器测试同步更新。未改 Rust、输入处理、焦点、目录状态或退出行为。
- Android 调整仅涉及 [退出记录采集](../../scripts/browser/android_task_state.cjs) 和测试，矩阵判分规则不变。

## 关键变更

### 文档与发布

[PR #94](https://github.com/Develata/RSS-Reader/pull/94) 的 10 个文件均为文档或核验数据。推送前核对 450 个相对链接、14 个附件摘要和格式。[PR 检查](https://github.com/Develata/RSS-Reader/actions/runs/52954182664) 通过 2 项，按路径跳过 13 项。合并后核对 `bb265c45c90cd59cec229fb7dd0f5af4ae4b55da` 的父提交、文件树和远端引用。

GitHub Contents API 按 `main` 读回的 10 份文件逐字节一致。最新 Release 正文和 14 个附件摘要与[原发布记录](./2026-12-31-v052-release.md)一致。[主线 CI](https://github.com/Develata/RSS-Reader/actions/runs/52954303678) 19/19，[Docker](https://github.com/Develata/RSS-Reader/actions/runs/52954303545) 通过 4 项、跳过 1 项。文档变更未触发 Pages。

### 列表布局

缩到 1000 CSS px 及以下时，默认值已切为抽屉，但页面的 `data-directory-placement` 仍可能为 `rail`。旧网格继续占据 200 px 侧栏和 8 px 间隙。沿用原断点，通过容器样式查询排除主题显式要求的 `rail`，其余旧侧栏立即隐藏，网格同时收为一列。

正式 Web、20 px 根字号、从 1200 px 分别缩窗，三种引擎读数一致。下表为工具栏可用宽度和内容所需宽度，单位为 CSS px。同步测量发生在 resize 回调内，不能推断屏幕上异常持续了几帧。

| 目标宽度 | v0.5.2 回调内 | 本地修复回调内 | 两版稳定后 |
| --- | --- | --- | --- |
| 390 | 146 / 176 | 354 / 354 | 354 / 354 |
| 320 | 76 / 176 | 284 / 284 | 284 / 284 |
| 1000 | 728 / 728 | 936 / 936 | 936 / 936 |

[筛选回归](../../scripts/browser/css_shell/filter_layout.cjs)实际应用 123 个来源，核对 72 篇、当页 50 条。20 px 缩到 390、32 px 缩到 320，在回调和稳定后均检查侧栏不可见、空列宽度为零、工具栏无溢出。[目录回归](../../scripts/browser/css_shell/list.cjs)验证 960 px 强制侧栏和撤销、1000/1001 往返及搜索保留。

### Android 进程归属

按包查询的退出历史也含 WebView 沙箱。旧逻辑仅凭 PID 停止等待。用手机旧记录字段重放，旧采集器提前返回，新采集器继续等。现在要求 PID 与完整主进程名同时相符，不预选退出原因、状态或唯一结果。没有主进程记录或有多个匹配项仍判失败。测试先复现错误两项，再验证迟到的原生崩溃、同名前缀、子进程、缺失和歧义记录。

## 验证与验收

### 自动化验证

- `cargo fmt --all --check`、`cargo check --locked -p rssr-app` 在 macOS、Wasm 和 Android ARM64 目标通过。macOS 依赖 `block 0.1.6` 有未来兼容警告。
- `dx bundle --platform web --package rssr-app --release --locked --debug-symbols false` 配合同源服务和独立夹具运行 `bash scripts/run_ui_workflows.sh web`，40/40 通过，含长耗时用例。最终 `node scripts/browser/rssr_css_shell_acceptance.cjs` 单独复跑 19/19。
- Chromium 159.0.8154.113、WebKit 27.2、Firefox 157.0 各通过 53 组筛选样本。Firefox 旧版和候选最初都在 8 组读到相邻边界相交 1/65536 px。仅在相邻按钮交集判断中容许 0.0001 px 浮点误差，真实注入 0.01 px 重叠仍失败。缩窗宽度和溢出检查保持精确。
- `node --test scripts/browser/*.test.cjs` 97/97。分别运行 Python 的 `scripts/test_ui_feedback_matrix.py`、`scripts/test_ui_matrix_summary.py`、`scripts/native_ui/test_android_field.py`，62、7、17 项均通过。
- `python3 scripts/native_ui/host.py android` 在新建的 API 35 ARM64 模拟器、WebView 124.0.6367.219、隔离资料库上两轮各 11/11。首轮期间更新了采集器，第二轮全程使用修订版。两轮使用相同的 `435abddb` 构建，宿主 APK SHA-256 为 `3e53c66f45fa0c2ad72af1e3d3938076ae217439b09d24b90a9449903d9e223f`，模拟器签名 R8 包为 `f99ba0bb620a27cf0e40a21046377228a7be294ee7eb12c0460e3247966c3497`。
- 空与非空查询共 4 次正文点按均命中，工具栏各隐藏一次。非空两次回焦到移层为 20.7、12.1 ms，移层到按下为 27.8、63.0 ms，严格窗口 0/2。宿主与 R8 包确认退出、重开及快速双返回共 8 个 PID，均为 `EXIT_SELF 0`，复查崩溃缓冲为空。

### Windows 连接的小米真机自动化

Android 15、WebView 157.0.8103.50，沿用 Tap / Cold 隔离旧包 `98769 / e9f5c31b` 和探针 `78b485d1`。以下来自 Windows 回执和日志，不计入本地候选。

- B08 非空查询中文、英文各 4 次。均先回焦再移层，IME 仍在隐藏，按下、抬起、唯一可信点击均命中原段，双栏收起。移层时视口高 520，按下回调已恢复到 818.18 CSS px，严格窗口 0/8。移层至按下为 4.3–12.2 ms，最接近的一次仍比观察到恢复晚 1.0 ms。离线重判不增加尝试数。
- Cold 直接退出 PID 14405 正常。后台恢复后 PID 13547 的活动和任务已移除，1.514 秒复查及额外 32.536 秒复查仍只有凌晨同 PID 沙箱的历史记录，保留失败。另一次启动前核对历史，PID 15011 不在旧记录中。后台恢复再退出得到唯一主进程 `EXIT_SELF 0`，1.503 秒和额外 5.059 秒复查一致。
- [历史崩溃](./2026-12-27-android-input-feedback.md)分别为 RenderThread 的 `libhwui.so destroyFunctor+76` 访问 0x40、Thread-6 的 `libwebviewchromium.so` 访问 0x0。本轮均未捕获对应信号，缺失记录的一轮不能证明退出正常。

### 手工验收

按用户安排，H01–H06 全部待验。未执行正式签名包真机升级。

## 结果

线上主线仅合入文档。本地分支未推送。未把原发布的六端 60/60 计给新候选。本轮专用 Android 工作树和模拟器已回收。

## 风险与后续事项

- 不支持容器样式查询的旧 WebView 仍依赖宿主回报。下一候选补验原生窗口缩放和输入法组词过程。
- B08 下一轮优先缩短移层至触点送达的间隔。须保留同一次触摸的焦点、移层、视口、输入法令牌、正文命中与两栏状态。两种 SIGSEGV 分别按进程、任务、线程栈和延迟日志关联，退出前先保存历史，禁止用后续成功覆盖失败。

## 给下一位 Agent 的备注

- 本机 `target/resize-v052/` 下的 `online.json`、`before-*.log`、`resize-*.log`、`verify-*/observed.json`、`ci-ui-workflow-results/`、`ci-native-android/`、`confirm-android/` 和 `post/` 子目录保留原始证据。配对阅读回执用 `scripts/android_search_timing.py` 加 `--ime-log` 重判，非空查询另加 `--nonempty`。
- Windows 证据在 `E:/qa-78b485d1/phase5/` 和 `phase6/`。后者的 `phase5-tap.tsv` 摘要为 `01856801640fc0f2a38508405e2d387deb2cb67433f49fb04070af22d0849b47`，独立复验 `resume/initial/round.json` 摘要为 `f5f4c6ff94f9d7de8af7730318e05b533bbee9d0e492b840c5102abd8905d05e`。
