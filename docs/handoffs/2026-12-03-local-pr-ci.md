# 多端共享规则分支的本地 PR 预检

- 日期：2026-12-03（新加坡时间开始，部分验收跨午夜）
- 作者 / Agent：Codex
- 分支：`codex/native-rule-priorities`，主检出目录
- 比较基线：本地 `main`、`origin/main` 和远端 `refs/heads/main` 均为 `ac553f6f`，候选产品源码为 `bc07c789`
- 验收完成时 HEAD：`878d2eff`。本记录与索引另作一次文档提交。
- 相关提交：发布工具验收夹具 `332be38a`，Web 浏览器驱动 `b35e2c7e`，本地 CI 环境与约定 `878d2eff`。
- 相关 tag / release：无
- 状态：`validated`（本地可执行的 PR 检查，Windows 宿主范围见末节）

## 工作摘要

按候选分支相对主线的完整差异核对 CI 和 Pages 的 PR 作业。分支包含 Rust、浏览器测试和工作流改动，需要运行完整矩阵。正式 Web 页面及 macOS、Linux 的实际服务器都嵌入 `git-bc07c7893d21`。Pages 在独立源码副本抓取 RSS，测试从同一副本读取快照。本轮修正集中在验收工具和本地构建环境。

## 影响范围与关键变更

- **发布工具。** 相对路径 curl 用例原来还替换了模拟 Cargo 的绝对搜索路径。macOS 的子进程跟踪记录到一次真实的 Cargo 查找，随后清理进程树的断言失败。curl 现位于夹具的 `tools/caller/`，模拟服务继续使用原有绝对路径。原来的请求数、中文路径下的 headers/cookie、后代进程与端口检查全部保留。
- **键盘与滚动条。** 编辑快捷键按被测 Chrome 的平台选择，macOS 的 Command 事件附带 CDP 编辑命令。两种平台都验证了取消键盘默认行为会阻止复制。目录测试曾把 Windows 虚拟键码当成 macOS 原生键码，按空格会意外打开 Chrome 帮助页，使文章失去焦点。修正键码后，用实际按键验证展开、折叠和滚动。macOS 的回归浏览器单进程启用常显滚动条，覆盖鼠标按住滑块拖动后的目录定位。
- **页面就绪。** 测试等待来源筛选按钮挂载后点击、登录字段出现后提交，重读场景等待本轮预期的 GET 到达后再核对每个请求恰好一次、全部成功且无写入。保留了请求明细和各场景原有的产品断言。[服务器模式回归](../testing/server-web-regression.md)
- **Ubuntu 环境。** 全新本地镜像缺少 Clippy、rustfmt 与桌面构建所需的 OpenSSL 开发文件。为本地镜像补齐依赖，远端桌面模块作业也显式列出 `libssl-dev`。镜像构建时曾有一个字体包返回 HTTP 502，下载依赖沿用托管作业已有的两次重试设置。[主线验证矩阵](../testing/mainline-validation-matrix.md)
- **协作约定。** 根目录 `AGENTS.md` 记录推送前先运行此次变更触发的本地检查，并在交接中列出需要对应宿主补验的项目。

## 验证与验收

本地日志、断言和产物哈希保存在 `target/local-pr-ci-bc07c789/`。使用 Rust 1.100.1、Dioxus CLI 0.7.9、wasm-bindgen 0.2.128、Playwright 1.64.1、Chrome for Testing 158.0.8127.107。Rust 原生模块运行于 macOS arm64 和 Ubuntu 24.04 arm64。Ubuntu 的浏览器使用 Docker Desktop 上的 x86_64 Chrome，同一份正式前端产物分别连接两端各自编译的 release 服务器。

Ubuntu 的源码副本由 `git archive` 导出，套件摘要中的 Git 提交字段为 `unknown`。已核对页面及两个服务器二进制中的构建标识，并逐字节比对 Linux 副本的七个已修改验收脚本与 `b35e2c7e`。

| 对象 | 命令与实际结果 |
| --- | --- |
| 变更与工具 | 完整 PR 差异识别为 `docs-only=false`。`cargo fmt --all --check`、`git diff --check`、`actionlint`、Node 24 的 16 项测试、独立 WASM runner 的 10 项测试、Debian 包元数据及仓库列出的 Python 工具测试通过。 |
| 本地 Ubuntu 镜像 | 通过 `bash scripts/run_ci_local_container.sh --rebuild --no-host-network --cmd …` 全新构建并进入镜像，核对 Clippy、rustfmt、wasm-bindgen 和 OpenSSL、GTK、WebKitGTK 的开发依赖，执行全工作区格式检查。再从同一入口对 `rssr-app` 执行带 `--all-targets -- -D warnings` 的 Clippy，33 秒通过。证据为 `logs/container-entry-rebuilt.log` 与 `logs/container-entry-app-clippy.log`。 |
| Rust 原生模块 | macOS arm64 和 Ubuntu 24.04 arm64 对七个 crate 分别执行 `cargo clippy --locked -p <crate> --all-targets -- -D warnings`、`cargo test --locked -p <crate>`；五组独立规则和 CLI 帮助均通过。macOS 第一次共享编译目录时 infra doctest 找不到 rlib，在独立目录重跑完整 infra 检查通过。Ubuntu 首轮桌面检查缺少 OpenSSL，补装后重跑该模块通过。 |
| 完整 Rust 工作区 | macOS 在同一目录依次执行 `cargo clippy --workspace --all-targets --locked -- -D warnings` 与 `cargo test --workspace --locked`，均通过。日志保留仓库已有的性能测量、语料校准和子进程入口的 `ignored` 标记。Cargo 仍提示未使用的工作区依赖 `getrandom` 以及传递依赖 `block 0.1.6` 的未来兼容性；根清单与锁文件同主线一致。 |
| 发布工具 | 独立 manifest 的格式、Clippy、测试和编译通过。`python3 -X utf8 scripts/release-ui/tests/acceptance.py --bash /bin/bash` 在 macOS 和 Ubuntu 各通过 27 项。另对 `x86_64-pc-windows-msvc` 做了全目标 Clippy 交叉检查。 |
| WASM 与正式 Web 构建 | 正式前端、Pages 演示、infra 和测试适配器四种 WASM Clippy 配置通过。Dioxus 构建 release 页面，Cargo 构建服务器和 SQLite 夹具。相同的 14 组 WASM 在两端各通过 115 项。Ubuntu 并发运行多个浏览器时容器记录到内存不足，两个驱动被终止；单独重跑这两组后均通过。 |
| 正式 Web 回归 | 两端分别运行 `run_server_web_regression.sh` 的 `regression`、`theme-matrix` 和 `feed-smoke`。默认主题各 412 项、Amethyst 各 197 项，主题矩阵和订阅冒烟各 3 项，意外控制台错误为零。 |
| 服务器长验收 | `bash scripts/run_server_web_regression.sh --release --suite acceptance --long` 在两端各完成 30 个场景、142 项检查，意外控制台错误为零。轮询退避、离页后延迟完成、后台标签页超时三个场景在 macOS 分别运行 32、36、37 秒，在 Ubuntu 分别为 34、39、39 秒。 |
| 阅读工作区 | 两端均通过 CI 的 10 组脚本，包含 13 个响应场景、目录分页与滚动边界、Reader 宿主和离线传输。macOS 响应脚本改用可启动的 Chrome 应用路径后完成。Ubuntu Reader 宿主按照该脚本已有的隔离要求，在源码副本的 `target/` 下保存证据后完成 8 项检查。 |
| Web 分发包 | 打包、解包并运行 macOS release 服务器，使用真实 Chrome 验证页面构建标识、登录、恢复后写入及持久化状态。`smoke_web_package.py` 通过。 |
| Pages | 在源码副本运行 `cargo test/run --locked -p rssr-infra --example pages_snapshot`，抓取 2 个真实订阅源、6 篇文章。以 `/RSS-Reader` 为前缀构建，检查隐藏文件清单，并在 macOS 与 Ubuntu Chrome 上运行 `bash scripts/test_pages.sh`，阅读深链、重载重置和演示网络限制通过。 |
| Android | Temurin 21、NDK 27.3.13750724、API 34。应用与 CLI 通过 `aarch64-linux-android` 检查，`dx bundle --platform android` 生成 AAB。以测试版本 `v9.87.65` 运行 `prepare_android_bundle.py` 与 `gradlew assembleDebug`，用 unzip 与 aapt 从最终 APK 核对 `arm64-v8a/libmain.so`、架构排除、应用名、图标、版本名与版本码 98765。 |

## 结果与后续事项

本轮交付均为本地提交。`bc07c789` 至 `878d2eff` 之间的产品 crate、Cargo 清单和锁文件、构建标识、资源及迁移文件一致。收尾时再次只读核对远端，`main` 仍为 `ac553f6f`，当前分支仅在本地。

本机没有 Windows 宿主，Windows 进程树、控制台事件与 Git Bash 路径语义仍需实际 Windows runner 验收。Android 本轮执行打包检查。原生界面手工交互、发布、部署与 GitHub 托管作业未在此次本地预检运行。

`artifacts/local-pr-results.json` 列出两端 Web、WASM 与阅读工作区的结果及补跑位置，并记录实际页面、两端服务器、分发包与 Pages 快照的 SHA-256。逐条断言见 `artifacts/macos-pr-ui/`、`artifacts/ubuntu-web-ui-verified/` 和 `artifacts/ubuntu-web-ui/`。Android APK 的哈希记录在 `artifacts/android/apk.sha256`。
