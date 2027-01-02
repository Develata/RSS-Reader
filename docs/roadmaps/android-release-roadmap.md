# Android 构建与验收状态

这份文档记录 Android 交付链已经做到哪里，以及仍需真机确认什么。历史签名工作见 [2026-07-27 记录](../handoffs/archive/2026-07/2026-07-27-android-release-signing.md)；当前发布证据见 [v0.5.3 交接记录](../handoffs/2027-01-02-v053-release.md)。主线的新改动与正式发布分开记录，见[维护状态](../current-status.md)。

## 当前发布状态（2027-01-02，v0.5.3 `dc6cc6ed`）

| 能力 | 状态 | 证据边界 |
| --- | --- | --- |
| 共享 Rust 订阅 / 阅读逻辑 | 已实现 | UI、application 与其他端复用；平台差异留在 adapter / host capability |
| Android debug 构建与自动化 smoke | 已接入 | CI 检查 ARM64 构建、APK 资源、ABI 与版本信息 |
| 正式签名 APK / AAB | v0.5.3 已发布 | APK versionCode 503。两包均沿用 v0.5.2 的签名证书，公开附件与构建原件一致。AAB 未经商店安装 |
| 正式 APK 覆盖升级 | Android 15 ARM64 隔离模拟器通过 | v0.5.2 → v0.5.3，未卸载、未清数据。首次安装时间不变，首次启动前六表逐行相同。冷启动和恢复联网后订阅、正文、已读、收藏和刷新间隔保留 |
| 正式 APK 缩窗 | Android 15 ARM64 隔离模拟器通过 | 打开升级前的文章，窗口宽度按 1200 → 390 → 1200 px 变化，正文、任务和 PID 保持不变。分屏与折叠屏待验 |
| 真机交互 | v0.5.3 正式包待验 | B08 仍需捕获非空搜索先回焦、搜索层已移除且按下时视口仍收缩的轨迹。两类历史 SIGSEGV 分别跟踪，见[现场取证](../handoffs/2026-12-26-android-field-evidence.md) |

历史对照见 [v0.2.1 模拟器升级](../handoffs/2026-10-28-v0.2.1-release.md)和 [Xiaomi 12 / Android 15 的 28 项专项](../handoffs/2026-10-28-release-readiness.md)。后者使用 `67e1c2c2` 的 debug 签名包。

2026-10-25 补充：小米 12 / Android 15 已完成系统返回与边缘手势、弹层关闭顺序、后台恢复，以及缓存目录迁入持久目录后的数据对照与重启检查，见[修复交接](../handoffs/archive/2026-10/2026-10-25-android-back-and-persistent-storage.md)。2026-10-26 又完成目录和阅读返回专项，见[原生目录记录](../handoffs/archive/2026-10/2026-10-26-native-directory-validation.md)。这些结果不替代最新候选、其他设备或正式签名包的验收。

打 tag 和手动触发 Release 均要求 Android signing secrets 齐全，否则 `build-android` 失败；两种入口都会发布，不能将手动入口当作 debug 试跑。临时 debug 验证使用下面的本地构建流程或对应 CI。正式签名包与临时 debug 签名包不能互相覆盖安装。卸载会清除本地订阅、文章和图片缓存；卸载前先导出配置，但配置导出本身不包含文章库和已读状态。`versionCode` / `versionName` 从发布 tag 派生；Release 工作流另行要求 tag 与 workspace `Cargo.toml` 的版本一致。

## 本地构建 debug APK

需要 Rust Android target、JDK 21、Android SDK（platform 34、build-tools 34.0.0）、NDK 27.3.13750724 与 platform-tools，以及 Dioxus CLI `0.7.9`。请先按本机 Android SDK 安装位置配置 `JAVA_HOME`、`ANDROID_SDK_ROOT` 与 `ANDROID_NDK_HOME`，再运行：

```bash
rustup target add aarch64-linux-android
cargo check --locked -p rssr-app --target aarch64-linux-android
dx bundle --locked --platform android --package rssr-app --target aarch64-linux-android --release --debug-symbols false
python3 scripts/prepare_android_bundle.py target/dx/rssr-app/release/android/app/app/src/main
(cd target/dx/rssr-app/release/android/app && ./gradlew assembleDebug --no-daemon --console=plain)
```

输出位于 `target/dx/rssr-app/release/android/app/app/build/outputs/apk/debug/app-debug.apk`。`prepare_android_bundle.py` 修改生成工程的图标、应用名、SDK 和主 Activity 的配置。随后须用 Gradle 重新打包。本地 debug 包使用本机调试签名。

窗口缩放时，主 Activity 应保留当前页面、输入和阅读位置。Android 区分当前可用尺寸和最小可用宽度。生成工程已经处理 `screenLayout` 和 `screenSize`，准备脚本还为主 Activity 补齐 [`smallestScreenSize`](https://developer.android.com/guide/topics/manifest/activity-element#config)。验收时分别固定短边和改变短边，核对进程、页面及目录切换，避免把进程重开后的首页当成缩窗成功。此项不覆盖系统回收进程。

2026-10-28 真机专项实际使用 `dx build` 生成工程、NDK 28.2.13676358，再执行上述准备脚本和 `assembleDebug`；这是测试包路径。v0.2.1 正式工作流已另行通过，正式产物身份、模拟器验收和真机 debug 专项分别记录，不能互相代替覆盖范围。

正式发布的签名 secret 名称及构建断言以 [release workflow](../../.github/workflows/release.yml) 为准；不要把 keystore、密码或签名输出写入仓库。

## 待完成的设备验收

使用与目标版本一致的正式包，在隔离测试数据上补充以下检查。

1. 正式签名包在真机上的覆盖升级、首次启动、SQLite 数据路径与应用名 / 图标。另验真实旧 Android 数据目录搬迁。
2. 真实远端订阅的添加与刷新、后台恢复及数据保留；核对实际发布包保留预期的阅读与写入行为。
3. Reader 图片查看器的系统返回关闭顺序、正文长按选择，以及文章首页下拉刷新只在顶部触发。
4. 360px 级窄视口来源名、搜索、分页、safe area、图片点击放大与正文选择手柄。
5. JSON / OPML、主题文件 SAF 导入 / 导出、WebDAV，以及失败重试和权限拒绝路径。CSS 导入专项见[10 月 30 日交接](../handoffs/2026-10-30-android-theme-import.md)，仍须与实际发布候选身份分别核对。

记录设备型号、Android 版本、APK 来源和签名身份，以及实际操作结果。当前 [手工回归清单](../testing/manual-regression.md) 与 [主线验证矩阵](../testing/mainline-validation-matrix.md) 提供通用路径；已有专项通过不等于上述未覆盖场景、其他设备或正式包已完成验收。
