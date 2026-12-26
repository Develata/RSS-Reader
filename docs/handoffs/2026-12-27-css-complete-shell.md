# CSS 页面结构与薄外壳的第一阶段审阅

- 日期　2026-12-27
- 作者 / Agent　Codex
- 分支　`codex/css-complete-shell`
- 当前 HEAD　`afc08aad64aaba5b44ea993a0f23c0bc2292fe62`（交接前的设计提交）
- 相关 commit　实际测试的产品、脚本与 `origin/main` 均为 `e35ff32c953e11bbbbb95047bb2255306e14a5a1`。本交接仅补文档
- 相关 tag / release　v0.4.0 后的主线，无新版本
- 状态　`draft`，审计与基线已核对，结构变更待确认

## 工作摘要

从远端主线建独立工作树，核对两套提案和共享逻辑 1–13。建议列表照常卸载，阅读页仅在主题启用且目录实际可见时获得只读投影。[设计及待确认项](../design/css-complete-shell.md)覆盖所有权、点标题的行为、直达时的范围和选择模式。未修改产品、默认样式、主题、Penpot、验收驱动、工作流或数据协议。

## 影响范围

- 盘点 `crates/rssr-app`、`rssr-presentation`、正式 Web 页面、样式及测试入口。四类页面涵盖启动过渡、单源与多源路由，含弹窗、状态、图片、主题与同步。
- 本次运行环境为 macOS 27.3 arm64。正式 Web 使用本机 `rssr-web`、隔离 SQLite、环回订阅夹具和 Chrome 159.0.8154.113。未使用日常资料库。
- 仅在隔离树提交文档。原检出仍有其他工作，本轮未切换、整理或覆盖。未推送、开 PR、合并、打标签、发布或触发远端 CI。

## 关键变更

### 可见结构与职责

- [现有选择器](../testing/evidence/2026-12-27-css-shell/hooks.tsv)按 `data-page/layout/slot/action/nav/field` 的属性和值去重。源码 212 项，主采样 192 项，补四个页面状态后共 201 项。另 11 项未在这批 DOM 快照中采到，包括过渡恢复、Pages 和退出提示。长流程另测部分恢复路径。命中节点不等于操作已验收。
- [拟议契约](../testing/evidence/2026-12-27-css-shell/contract.md)区分保留、拟增和历史条目。目录标题已有标记。卡片来源和日期是相邻文本节点，缺少可独立排版的元素。来源筛选未读计数仍在页面内，主题参考的退役标注与实测不符。
- [职责表](../testing/evidence/2026-12-27-css-shell/rssr-app.tsv)与 Git 树逐路径核对。138 个受管文件中，剔除 16 个纯测试与夹具，逐项覆盖其余 122 个，含 112 个运行时代码文件。18 个文件标出尚需逐项验证的判断或布局归属。没有重做 13 项共享逻辑。

### 两个受控反例

1. 非空搜索正常关闭，焦点回到搜索按钮，在 390×844 的 (195, 299) 点按同一段落。无插入、普通隐藏空表单各 3/3 收栏。仅给隐藏表单加 `data-layout=app-nav-search` 后 0/3 收栏。九次都收到命中正文的可信 pointerdown、pointerup 和 click，选区为空。`reading_controls.js` 的 `protectedFocus` 按节点存在拦截。此为人工构造的 Web 反例，未测手机输入法或证明 Android B08 的根因。
2. 1200×936，40 篇一页。应用实际读取的列表锚点为 ID 69，正文为第 11 段。目标底部约 145px。184px 高的测试顶栏覆盖采样竖线的 72/72、32/32 点，目录和阅读位置仍选中目标。默认与左侧导航分别为 0/72、0/32。用生产 `rssr-capture-position` 回调取得事实，不等于验证了原生返回或读回。原始 8 篇夹具滚动空间不足，另一次端口占用，换端口后有一次落在 2 秒恢复期，均未计入。最终固定 2.7 秒后测量，三种形态各一轮。

## 验证与验收

### 自动化验证

以 [CI](../../.github/workflows/ci.yml) 的差异规则核对，所提文件全部在 docs 下，未改发布矩阵。即使是纯文档，本轮仍按审阅要求用原始源码验证现状。Rust 1.101.0、dx 0.7.9、wasm-bindgen 0.2.128、Playwright 1.64.1。以下为本地结果。

```bash
cargo fmt --all --check
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo test --workspace --locked
cargo clippy --locked -p rssr-presentation --features commands --all-targets -- -D warnings
cargo test --locked -p rssr-presentation --features commands --lib --test commands
cargo clippy --locked -p rssr-app --target wasm32-unknown-unknown -- -D warnings
cargo clippy --locked -p rssr-app --target wasm32-unknown-unknown --features pages-demo -- -D warnings
cargo clippy --locked -p rssr-infra --target wasm32-unknown-unknown -- -D warnings
cargo clippy --locked -p rssr-infra --target wasm32-unknown-unknown --features memory-store,http-backend --tests -- -D warnings
cargo check --locked -p rssr-app -p rssr-cli --target aarch64-linux-android
cargo clippy --locked -p rssr-app --target aarch64-linux-android --no-deps -- -D warnings
python3 scripts/check_rule_boundary.py entries entries_state feeds settings reader --target-dir target
```

全部退出 0。workspace 各测试进程合计 1,459 通过、7 忽略、303 过滤。commands 137 通过、1 忽略。五套无框架边界共 150 通过、1 忽略。计数互有覆盖，不能相加。Android 先用 NDK 30，再用 CI 指定 27.3.13750724、API 34 复查。日志保留既有工作区未用依赖、Android 依赖常量未用、release 构建提示 `block 0.1.6` 将来不兼容等警告。

```bash
export RSSR_BUILD_ID=dev-e35ff32c953e
dx bundle --platform web --package rssr-app --release --locked --debug-symbols false --out-dir target/web-dist
cargo build --release --locked -p rssr-web
cargo build --release --locked -p rssr-infra --example browser_fixture_library
```

### 正式 Web

上面三项构建通过。`W=target/css-audit`，`PUBLIC_DIR` 指向 `target/dx/rssr-app/release/web/public` 的绝对路径，`RSSR_WEB_BIN` 和 `RSSR_FIXTURE_BIN` 指向 `target/release/rssr-web` 与 `target/release/examples/browser_fixture_library`。每组独立端口、资料库、浏览器目录及回执目录。下表是各次实际使用的套件参数，共用命令为 `bash scripts/run_server_web_regression.sh --release --chrome-bin "$CHROME_BIN" --server-bin "$RSSR_WEB_BIN" --fixture-bin "$RSSR_FIXTURE_BIN" --static-dir "$PUBLIC_DIR" --port "$port" --log-dir "$out"`。

| 套件参数 | Node 24.24.0 首测 | Node 22.24.0 工作流版本 |
| --- | --- | --- |
| `--suite acceptance --long` | 30 场景、142 检查通过 | 30 场景、142 检查通过 |
| `--suite theme-matrix` | 3/3 | 3/3 |
| `--suite feed-smoke` | 6/6 | 6/6 |
| 默认完整回归 | 420/420 | 420/420 |
| `--preset amethyst-glass` | 首次中断，三次独立复跑各 199/199 | 199/199 |

首测 Amethyst Glass 已通过 149 项，最后一项是重开图片后锁住正文。随后 `Input.dispatchTouchEvent#647` 等待 CDP 回应超时。保留 `logs/web-baseline/amethyst-glass/{assertions.json,failure.html,failure.png}`。未修改代码、等待上限或判据，复跑保留在 `logs/amethyst-repeat*`。未确认首轮超时原因。

- `bash scripts/run_ui_workflows.sh workspace "$W/web-grade22/workspace"` 通过，含阅读器、跨页、窗口、反馈、订阅与设置。`node --test scripts/browser/reader_tap_timing.test.cjs scripts/browser/webview_listener_lifetime.test.cjs` 39/39。
- 将同构建的五份 Node 22 套件回执复制到 `web-grade22/web` 并逐份 `cmp`，运行 `python3 scripts/check_ui_feedback_matrix.py --profile web --evidence "$W/web-grade22" --output "$W/web-grade22/workflow-results.json"`。40/40 条流程、207/207 项必需检查通过，报告内记录实际产品 SHA。
- 额外使用 `node scripts/browser/rssr_reader_host_acceptance.cjs` 通过 16 项。目录 `rssr_directory_window_acceptance.cjs` 26 项、`rssr_directory_window_review.cjs` 8 项、`rssr_directory_page_order_acceptance.cjs` 26 项。`rssr_directory_transport_acceptance.cjs --offline-fixture true --artifact-dir "$out"` 通过 5 种坏消息后的恢复。首次漏供必要参数的调用未计成绩。

### 同一构建的视觉基线与性能

- Node 24 下两次 `node "$W/capture.cjs"` 分别以 `reference`、`repeat` 为参数。每次两种主题、明暗、1200×936、760×1024、390×844，DPR 1，每组合 22 个状态，另加 4 个桌面收起。每轮 268 对 PNG 与几何 JSON、34,072 个元素记录，整页横向溢出 0。包含两种分组、各选两篇、两种空列表、阅读、搜索、图片、筛选、目录、订阅、设置及真实展开的主题编辑器。前期试跑发现动态取消勾选顺序和高级区未展开，修正采集脚本后重新采全两轮，试跑没有并入。
- `node "$W/compare.cjs" "$first" "$second" "$W/comparison.json"` 检查哈希并解码逐像素比较。268/268 页面窗口、元素数、边界及采样样式一致，226/268 原图相同。订阅、编辑、删除确认各 12 张涉及夹具端口和刷新时间变动。另有 3 张搜索、2 张设置和 1 张主题编辑差 1–41 像素，未断言原因。原始几何文件有 143 对逐字节相同，其他差异在时间、URL、文字和运行时编号。无改造后对比，不能把这 42 张预先豁免。
- 每轮从普通和单订阅列表打开阅读页共 24 次，每次 `GET /api/v1/entries/72` 与 `POST /api/v1/entries/72/localize-assets` 各一次，无列表请求。48 个阅读快照无目录。`scope.cjs` 直达五个地址，`feeds` 分别为无参数、`[1]`、`[1,3]`、`[]` 和无参数的纯文本文章，空范围下一未读禁用。`pressure.cjs` 保存真实用户 CSS，10 项现状观察符合预期。`contract.cjs` 检查六组各八张卡片，在脱离页面的副本中单独删标题标记、重复收藏按钮，两次均退出 1 且精确定位第 72 篇。只验证检测方法。
- `cargo test --release --locked -p rssr-app --bin rssr-app measure_entries_projection -- --ignored --nocapture --test-threads=1` 和 `cargo test --release --locked -p rssr-presentation --lib measure_source_tree -- --ignored --nocapture --test-threads=1` 各三轮。40 源、每页 50，800 / 2,000 / 5,000 篇。每轮 300 次取均值，5,000 篇三轮中位数为时间分组 2.379ms、来源分组 1.093ms、缓存翻页 22.5 / 39.5μs、单独构造来源树 0.823ms。
- 600 篇目录初次挂载 19 行。`$W/web-perf.sh` 是现有回归包装脚本的临时副本，只补传 `--directory-perf "$M/dir-perf-meta.json"`，`M` 为 `W` 的绝对路径。实际 72 篇、1280×800，7 条路径 × 3 批 × 20 个可信事件，420 个样本。记录事件至 DOM 命中，不代表显示器延迟或原生设备性能，不能用 72 篇浏览器结果代替大列表测量。

### 手工验收

H01 VoiceOver、H02 NVDA、H03 TalkBack、H04 Orca、H05 实体手机边缘、H06 实体键盘与中文输入法均未执行。未运行原生 macOS、Windows、Linux、Android 或 Pages 页面验收。此次范围是审阅与正式 Web 基线，不对其他构建复用六端成绩。

## 结果

[可复查数据](../testing/evidence/2026-12-27-css-shell/baseline.json)记录了两次同构建采样。仅供设计审批，未实现第 2–5 阶段。未建立全量稳定标记门禁，未制作“一条轴线”CSS 夹具，未做改版后实测。

## 风险与后续事项

本地 `codex/directory-refresh-costs@706978ae` 尚未合入。建议先单独整合其窗口分支查找、测试初始化与刷新取名优化，再重新核对 `virtual_articles.rs`、`rssr_directory_window_review.cjs` 及两份设计文档。换基线时重采受影响项目。目录按需读取仍可能持有 O(n) 条摘要，应限制寿命并验证退出、快速切换、旧回执及默认关闭时零额外成本。

## 给下一位 Agent 的备注

- 先读设计开头的四项选择，确认用户决定后再动产品。现有 [目录跟随规则](../design/entries-directory-follow.md)、[阅读边界](../design/reader-rendering-boundary.md)和[共享清单](../design/native-shared-logic-inventory.md)仍有效。
- 本地 `.handoff/css-complete-shell-e35ff32c/` 保留 `next-prompt.md`、`README.md`、`SHA256SUMS` 和 `RSS-Reader-css-baseline-e35ff32c.zip`，均未纳入 Git。ZIP 的 SHA-256 为 `69e6d689d856bb37e3e2c1dd71fa23467d874537bdf8e7f974833818330d8fa4`。解压后 `python3 verify.py` 重判主样本并核验文件摘要，`node scripts/compare.cjs reference repeat comparison-recheck.json` 的输出与随包比较报告逐字节一致。额外日志与早期失败保留在 `target/css-audit/logs/`。
