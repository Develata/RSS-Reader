# 阅读页玻璃工具栏与沉浸阅读

- 日期为 2026-12-12，分支为 `codex/ui-experience-acceptance`，目标为 [PR #85](https://github.com/Develata/RSS-Reader/pull/85)。
- 开工时主线为 `9cb28cc3`，PR 分支为 `5e41aa9d`。阅读交互与矩阵提交为 `1550ee64`，主题能力检测提交为 `2d061a93`。PR 状态为草稿。

## 工作摘要与影响范围

用户选定在宽屏和窄屏保留同一排阅读操作。滚动阅读时，顶部导航和底部四项操作一起收起。轻点普通正文、按 Tab 或滚动到边界可重新取得操作。变更覆盖 Dioxus 阅读页、主题表面、用户手册、Web 及原生验收。

## 实现与契约

文章挂载后，阅读页的 WebView 适配器管理本次访问的指针输入、滚动和键盘焦点。它只写阅读页的 `data-reader-controls` 属性，切换文章时将状态复位，离页时释放监听和定时器。CSS 控制绘制、命中和安全区，吸底栏在文档流中保留空间。正文位置恢复、图片查看器及已读和收藏命令沿用各自的入口。

四套配色共用主题提供的底色。标签取正文墨色，减少透明度与强制颜色使用实色。两组浏览器套件并发，端口、资料库和输出目录相互独立。Windows 与 Android 复用已有 CI 工作中的实际应用进程。并发执行 Rust 测试时复现主题文件夹同名，测试夹具现以进程内序号原子创建目录。

## 验证与验收

- Web 预检在 1280、390px 分别执行点按、滚动到两端、键盘焦点、搜索、选字、图片、切文和原有阅读回归，每个宽度 8 项通过。
- `rssr_ui_feedback_acceptance.cjs readerSurfaces reader` 通过四套配色的玻璃、实色回退、短文切换和五种宽度两档字号的文末命中检查。预检首次发现浅色底栏标签最低对比度为 4.11∶1，修正后达到矩阵门槛。
- `python3 scripts/check_ui_feedback_matrix.py` 识别 63 条流程和 80 个公开 UI 入口，判定器 14 项单测通过。R04–R07、W04、B08 逐项定义操作与反馈。详见[验收矩阵](../testing/release-ui-coverage-matrix.md)。

- Android 返回用例在读取坐标后调用自动滚入视野的点击，记录到控件激活前从 900px 移至 565.45px。改用屏幕命中后的真实触摸，并校验实际激活坐标、段落和偏移。三次返回均在点击时与返回后保持 900px。浏览器端的收藏和返回流程也显式完成操作前的工具栏唤回。

- Windows WebView2 的选字截图显示夹具首个汉字与编号之间的空格被选中。验收现点击词中间的字母，逐字比对浏览器实际选中文本。Android 的回前台测试先等系统窗口取得输入焦点再发下一次返回键，目录测试先等列表就绪并确认键盘焦点。另实测用户 CSS 指定 `line-height: normal` 时的翻页收栏与页首恢复。
- 本地 `cargo test --workspace --locked -- --test-threads=1` 通过 1,395 项。macOS WKWebView 在 `bf381280` 通过 P03 与 P04；各宿主最终提交的回执见 PR 正文。

## 设计与实机验收

[Penpot「07 · 阅读详情」](https://penpot.develata.me/?screen=workspace&team-id=f154fe8d-b0f4-80be-8008-d6e9bdc70b86&file-id=cadc1646-c70c-8009-8008-d6f40c2d8fdc&page-id=63fc74ca-8324-800c-8008-d948cbbc4faf) 已保存四张可编辑画板及一张交互说明。桌面和手机各有一条双向点按原型。回读核对了两态每行正文的文字和坐标、上下栏背景模糊 12px、四条连线目的地以及命名版本、禁用操作 42% 不透明度，文件验证为零错误。[同步记录](../testing/evidence/2026-12-12-reader-controls/penpot.json) · [离线画稿](../design/reader-controls.svg) · [实际应用截图](../testing/evidence/2026-12-12-reader-controls/)。

H01–H06 的语音、实体屏幕边缘及中文输入法候选窗按[实机操作表](../testing/release-ui-coverage-matrix.md#原生-ci-与实机留证)逐步核对。
