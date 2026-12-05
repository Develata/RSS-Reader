# 多端原生共享逻辑盘点

| 项目 | 记录 |
| --- | --- |
| 日期与作者 | 2026-12-05，Codex |
| 审查基线 | 远端 `main` 与本地 `main` 同指 `fcbc09d142acd02b1ba78ff5048a137ee348d0fc`，已含 PR #81 |
| 工作分支 | `codex/directory-review-next-shared-rules`，本轮起点 `7bb1433d`，相对上述基线仅有上一批交接文档 |
| 交付状态 | `validated`，盘点、逐文件归属与补充测试入口随本记录在同一笔本地提交归档 |
| 涉及端 | 现有桌面、Android、正式 Web 与 Pages，另核对 CLI 和服务器的共用边界。iOS 是规划中的调用方。 |

## 摘要与范围

这次检查沿实际调用路径确认了已经能在无 Dioxus 环境中运行的行为，以及新原生壳需要从现有页面取出的决策。前次复审建议的目录定位仍排第一。仓库范围扩展到六条路由、列表、阅读、订阅、设置、全局壳、五类命令及其后端。[全量清单与验收条件](../design/native-shared-logic-inventory.md) · [前次目录复审](./2026-12-05-directory-reuse-review.md)

## 工作结果

- 逐文件表与基线的源码路径一一对应。七个 crate 的 Rust 源文件分别为 app 151、application 26、api 3、domain 11、infra 68、cli 1、web 16，另有 9 个运行时 JS 文件和 Android 应用的 1 个 Kotlin 文件。表中注明现有职责、候选抽取项或平台归属。构建与测试工具按用途单列在设计说明中。[文件表](../testing/evidence/2026-12-05-native-sharing/source-map.tsv)
- 有四个现成的 Rust 库。大部分界面规则位于可执行程序私有模块内。测试通过源路径编入这些模块，产品端仍缺少可正常链接的库入口。清单从列表到全局壳列出 13 项，对每项给出当前代码、应共享的判断与一个可复验场景。[工作区声明](../../Cargo.toml) · [应用声明](../../crates/rssr-app/Cargo.toml)
- 已把业务规则和原生系统事实的分界追到具体操作。例如，目录的全局下标与文章 ID 校验可供所有端共享，虚拟行布局完成和滚动前的焦点校验归执行它的宿主。另核对到 CLI 与 GUI 有三段相同结果文案，刷新失败名称都按订阅 ID 取得，但两端有不同的输出条数契约。[目录模型](../../crates/rssr-app/src/pages/entries_page/directory.rs) · [GUI 结果](../../crates/rssr-app/src/ui/runtime/mod.rs) · [CLI](../../crates/rssr-cli/src/main.rs) · [刷新摘要](../../crates/rssr-infra/src/local_backend.rs)

## 本地验证

环境为 macOS 27.2.1 arm64，Rust 与 Cargo 均为 1.100.1。以下结果按试验分别列出，部分测试来自同一生产模块。

| 检查 | 运行方式 | 结果 |
| --- | --- | --- |
| 路径覆盖与工作项 | `python3 -B docs/testing/evidence/2026-12-05-native-sharing/verify.py --map-only` | 与固定 main 的文件树比对，286 个路径一一匹配，13 项都对应到源码。 |
| 标准规则测试 | `python3 scripts/check_rule_boundary.py entries entries_state feeds settings reader --target-dir target` | 依次通过 2、74、37、23、38 项，合计 174 项。列表手工计时 1 项按标记跳过。 |
| 额外九个普通 Rust 模块 | `python3 -B docs/testing/evidence/2026-12-05-native-sharing/verify.py` | 77 项通过。复用已有非 UI 依赖检查，直接编入真实的来源草稿、目录控制器与窗口、下拉手势、返回策略、阅读位置、全局设置读取、同步状态和主题预设模块。[补充测试入口](../testing/evidence/2026-12-05-native-sharing/verify.py) |
| 应用内回归 | `cargo test --locked -p rssr-app --bin rssr-app` | 438 项通过，1 项手工计时按标记跳过。与独立规则套件的用例有重叠。 |
| 正常可链接性 | `cargo metadata --locked --no-deps --format-version 1`、`cargo check --locked -p rssr-app --lib`、`cargo tree --locked -p rssr-app --no-default-features --edges normal --depth 1` | 工作区有 4 个库目标。请求应用库得到预期诊断 `no library targets found in package rssr-app`。该 macOS 目标关闭默认特性后仍直接依赖 Dioxus 和 dioxus-router 0.7.9。 |
| 格式与交付检查 | `cargo fmt --all --check`、Git 差异空白检查、文内相对链接及基线文件表核验 | 通过。 |

`--map-only` 总是检查这次盘点的固定文件树。完整补充测试使用执行时检出的生产文件，并报告与基线有差异的输入路径数。本次为零。所有文档、文件表和验证工具均在 `docs/` 内，生产源代码与 UI 资源和基线相同。

## 风险与下一批交付

首批建议把目录定位、重置身份和已存在的目录控制器接入共享 Rust 的实际库入口。两种调用者须通过 Cargo 链接同一实现。正式 Web 复验长目录跨页和手动展开，有布局或输入相关接线变化时在相应的实际宿主验收。旧分支 `eecd9331` 的模型用例可参考，字段与缓存须对接 PR #81 后的主线。[目录契约](../design/entries-directory-follow.md) · [上一批的耗时与行为基准](./2026-12-05-directory-pagination-timing.md)

本次验证范围为源码、构建目标和自动化规则。本轮未运行新一轮浏览器视觉或真机手势验收，也未建立 Kotlin、Swift 调用或新的渲染器。跨语言的数据开销、系统回调和辅助功能表现留给首个实际调用端验证。
