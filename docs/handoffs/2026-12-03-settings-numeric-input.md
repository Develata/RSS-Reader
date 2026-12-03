# 设置页共享数值输入规则与字号溢出修复

- 日期：2026-12-03
- 作者 / Agent：Codex
- 分支：`codex/native-rule-priorities`
- 实施基线：`c02cec59`。开始前核对本地及远端 `main` 同为 `ac553f6f`
- 相关 commit：`37981d72`（实现、契约与回归，交接前 HEAD）
- 相关 tag / release：无
- 状态：`validated`（本地）

## 工作摘要

刷新间隔、归档月数、分页大小和阅读字号原先分别在控件的输入回调中解析文本、处理草稿及提示。四个控件现在共用设置页的 Rust 规则。复核中还发现，超出 `f32` 表示范围的字号会在正式 Web 误报保存成功。[本批排序依据](./2026-12-03-next-shared-rules-assessment.md)

## 影响范围

- 范围为 `rssr-app` 的设置页、其独立规则测试和正式 Web 设置验收。桌面、Android 与 Web 共用这条生产路径。
- 控件向 Rust 传入字段及文本。输入法、焦点、布局和原生输入事件归宿主。此次沿用已有的提示元素与文案。[输入和回填契约](../design/native-control-adapter-contracts.md#输入和回填)

## 关键变更

- `numeric_input.rs` 按字段解析文本，给出单字段编辑或记录该字段的解析失败代次。三个整数字段接受 `u32`，字号接受有限 `f32`。草稿可保留能解析但超出业务范围的值，分页大小 `0` 仍在提交时转换为默认值。[数值规则](../../crates/rssr-app/src/pages/settings_page/numeric_input.rs)
- 数值和其他设置通过同一个草稿更新入口比较实际变化、记录待保存字段并发布预览。输入无效或值相等也会使此前启动的 CSS 文件读取失效。已有回填逻辑继续按字段区分存储值、已提交编辑和待保存编辑。[页面装配](../../crates/rssr-app/src/pages/settings_page/session.rs) · [编辑归属](../../crates/rssr-app/src/pages/settings_page/draft_edits.rs)
- 在基线 Web 中从字号 `1` 输入 `1e100`，解析结果是无穷，实际 PATCH 携带 `{"reader_font_scale":null}`。服务器返回 HTTP 200、存储值仍是 `1`，页面显示“设置已保存。”。修复后同一操作立即显示已有提示，草稿保持干净，显式保存的空补丁为 `{}`。若先输入 `1.25` 再输入 `1e100`，显式保存会发送并存储 `1.25`。[浏览器回归](../../scripts/browser/rssr_native_preparation_acceptance.cjs)

## 验证与验收

本机为 macOS 27.2.1 arm64、Rust 1.100.1 和 Chrome 158.0.8127.91。本地证据目录为 `target/settings-numeric-input/`。

| 检查 | 实际结果 |
| --- | --- |
| `python3 scripts/check_settings_rule_boundary.py --target-dir target/shared-rule-check` | 改前 20 项、改后 23 项通过。同一生产源码直接链接 API、application、domain，已核对依赖图不含 Dioxus、web-sys、Wry 或 Tao。见 `rules/receipt.json` |
| `cargo test -p rssr-app --locked --bin rssr-app 'pages::settings_page::'` | 83 项通过，覆盖输入后旧导入失效、字段回填和保存竞态 |
| `cargo test --workspace --locked` | 1252 项通过、5 项按原标记忽略。应用目标 432 项通过、1 项忽略。统计排除了时区测试的子进程重复输出 |
| `cargo fmt --all --check`、`git diff --cached --check`、`cargo clippy --workspace --all-targets --locked -- -D warnings` | 均通过 |
| `cargo check -p rssr-app --locked --target wasm32-unknown-unknown` 及 `--target aarch64-linux-android` | 均通过。Android 使用 NDK 30.0.16248370、API 34 |
| 正式 Web 改前验证 | 复用已核对摘要的 `tree-f0fe91e91c8a` 基线产物。原有 8 组设置验收通过。独立探针复现字号误报，新增回归在旧包上因字段未显示提示而失败。见 `float-baseline/assertions.json`、`baseline-regression/acceptance.json` |
| 正式 Web 改后设置验收 | `node scripts/browser/rssr_native_preparation_acceptance.cjs` 在两个视口共 10 组通过，页面异常与控制台错误均为零。字号溢出场景同时验证迟到文件被丢弃、保存前服务器值稳定、只发送上次有效字号以及保存后的字段回填。见 `candidate-web/acceptance.json`、`float-candidate/assertions.json` |
| 正式服务器全量验收 | `bash scripts/run_server_web_regression.sh --suite acceptance --long` 指定上述候选静态包、服务与夹具。30 个场景、142 条断言全部通过，非预期控制台错误为零。含轮询退避、慢离页响应和后台标签页超时三个长场景。见 `server-acceptance/assertions.json` |
| 当前控件比对 | 相同夹具在 1536 和 390 像素视口分别检查初始状态及清空四个字段后的状态。两版的标签、字段属性、当前值、提示文字及相对位置和尺寸均相同。重跑脚本及两份实测输出见 `control-parity/` |

正式 Web 使用 `dx build --platform web --package rssr-app --locked --release --debug-symbols false`，服务与夹具使用 `cargo build --locked -p rssr-web --bin rssr-web -p rssr-infra --example browser_fixture_library`。沿 HTML、JS 核对实际加载的 WASM，其内嵌标识与服务二进制、运行日志均为 `tree-7622fe86c377`，对应实现提交 `37981d72` 的 Git 树。服务器验收在提交前运行，自动摘要中的 HEAD 为实施基线。产物摘要见 `build-7622fe86c377/identity.json`。

## 结果

本批完成了评估中的第三项。设置页的 Rust 输入规则可独立编译，正式 Web 的请求内容和服务端存储均已核对。

## 风险与后续事项

本次未运行原生桌面或手机 GUI，Kotlin、Swift 接线及实体输入法仍需各自宿主验证。dx 0.7.10 报告与项目 Dioxus 0.7.9 的补丁版本差异，随后生成上述已验收产物。Cargo 仍报告既有的 `getrandom` 工作区声明、`block` 未来兼容性及 Android 未使用常量提示。

## 给下一位 Agent 的备注

接入原生数值控件时，原样上报编辑文本，空串、解析失败及等值编辑也要通知 Rust。存储回填使用独立的回执入口，避免把程序写回控件的值再次登记为用户编辑。[控件契约](../design/native-control-adapter-contracts.md#输入和回填) · [验收入口](../testing/native-control-acceptance.md)
