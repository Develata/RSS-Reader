# Android 真机隔离包

测试机复用两套固定身份，版本号单调递增。构建候选由源码和产物摘要确定，包名不再随 Git 提交变化。

| 用途 | 固定 applicationId | 桌面名称 | 签名 |
| --- | --- | --- | --- |
| 阅读器、搜索、B08 | `io.github.develata.rssreader.tap1a0c` | RSSR Tap 1A | 已部署的本机调试证书，固定指纹 |
| 空库、重开、退出 | `io.github.develata.rssreader.cold0a01` | RSSR Cold QA | 单独的长期 QA 证书，R8 且不可调试 |

原 Cold 1A 使用一次性模拟器证书，不覆盖、不清空、不卸载。日用包和正式发布签名均不参与。两套包各有自己的资料库。签名不匹配时停止，禁止回退到卸载重装。丢失密钥时先保留已装包和数据，再单独安排迁移。

## 安装与复验

先比对 USB 设备、机型、用户、解锁状态和前台。只在已授权的专用设备及测试应用或桌面操作。核对 APK 的字节摘要、包名、角色、ABI、版本、调试属性、证书和原生库。相同 APK 直接复用。更新需匹配已有隔离包记录、签名相同并递增版本，使用保留数据的普通更新。首次安装需确认没有包或保留数据。完成后重新读取系统实际安装的 APK 并核对。原位更新后首次启动不算空环境首装。

不修改系统设置，不接管锁屏或安装授权。如果 MIUI 要求机主确认、ADB 离线、设备锁屏或身份不明确，保留阻塞结果，不自动点击许可、不循环安装。复用 [Cold 冷启动检查](android-installed-relaunch.md) 和 B08 原始轨迹判定。系统安装弹窗、设备解锁和人工辅助技术验收分别记录。

## 在固定的签名机上构建

沿用 `android_package.py` 已完成的 arm64 原生矩阵输入和同一候选的 Gradle 工程。构建前核实输入目录、源码与目标提交一致。脚本复制工程到临时目录，检查两个输入 APK 与两套输出 APK 的 libmain 摘要，并核对 R8 保留项。只传出两个 APK 和 build.json。构建信息中的 mapping 是条件相同的 R8 对照摘要，不是证书。

签名目录默认位于签名机的 `~/.local/share/rss-reader/android-qa`。仅本机用户可访问，目录权限 0700，文件 0600。独立配置的 `signers.json` 存放 tap 和 cold 的证书 SHA-256（小写十六进制）。Tap 由原 Gradle 调试密钥签名。Cold 使用 `cold.p12` 中的 `rssr-cold-qa` 别名，口令从 `cold.pass` 读取。签名机、用户账户或证书发生变化时先比对指纹。不要自动生成替代密钥，不传送密钥和口令。

```bash
python3 scripts/native_ui/android_field_apks.py \
  --project "$GRADLE_PROJECT" --inputs "$ANDROID_MATRIX_INPUTS" \
  --version-code "$QA_VERSION" --tools "$BUILD_TOOLS" --output "$PACKAGES"
```

版本号从 98766 起，每次新包递增。相同构建直接复用原产物，不重签。选择专用包的依据是包名和证书，选择候选的依据是 Git 提交及 APK 摘要。

## 在设备端复用

从可信交接取候选和 APK 摘要，从已固定的证书记录取指纹。设备需停在已解锁的主桌面。每次使用全新的输出路径。示例默认只做复用检查，不安装。

```bash
python3 scripts/native_ui/android_field_device.py \
  --serial "$SERIAL" --model "$MODEL" --role "$ROLE" --tools "$BUILD_TOOLS" \
  --packages "$PACKAGES" --candidate "$SHA" --certificate "$CERT_SHA256" \
  --sha256 "$APK_SHA256" --output "$RECEIPT"
```

仅在新包首次部署时加 `--first-install`，更新时改用 `--upgrade-from "$PREVIOUS_APK_SHA256"`。二者互斥。设备报告的旧版本、用户、包名、旧包字节摘要不符或新包证书不对均拒绝更新。确认安装完成后读回 SHA-256 和版本，结果为 verified 才可开始测试。安装返回不明时先只读复查，禁止重复提交。复用 Tap 时还需确认测试资料库的来源和内容，应用更新不提供全新安装证据。

## B08 专项的正文变更检查

只在隔离 Tap 上用 `scripts/browser/android_search_guard.cjs` 做搜索层移除时的快速检查。
对预先选定的段落调用 `paragraph.evaluateHandle(watchSearchBody)`，将返回的句柄传入页内的移除观察器。
在该回调中同步读取一次 `guard.finish()`，将 `!stable` 作为拦截理由。在 finally 内调用
`guard.cancel()` 并释放句柄，避免提前离页后遗留观察器。
不要为读取结果额外往返一次 CDP。只记录已交付、待处理和同值写入的数量，不导出属性内容。

除仍连接、处在原正文且位于目标段落外的图片重复写入已有属性外，任何正文变更都阻止点按。
四个可比较属性是 `tabindex`、`role`、`data-action` 和 `aria-label`。逐条比较旧值和最终值，
缺少旧值、旧值为空、先改再还原、属性更名和子树变化都不能放行。正文稳定只是其中一项条件，还须原文、
焦点、输入状态、覆盖层、选区、滚动、段落与行框、触点均符合原检查。不能补点或改换段落。
严格窗口仍由同一条原始回执上的 `focusFirstTap && strictNonempty` 判定，未发送的点按单列。

### 重判非空搜索

单次现场回执直接运行 `python3 scripts/android_search_timing.py "$TRIAL"`。矩阵回执内有两次点按，
默认读外层的空查询。重判非空查询时显式指定内层记录，并把同轮独立的输入法日志交给脚本。

```bash
python3 scripts/android_search_timing.py "$ROOT/android/reader/acceptance.json" \
  --nonempty --ime-log "$ROOT/processes/reader/ime.log"
```

`--nonempty` 只选择记录，是否非空仍看 Esc 当刻的输入框。只认单条记录内的
`strictFocusFirst`。移层时收缩、按下回调时已恢复的样本仅作对照。
`strictFocusFirstInput` 单列同一轨迹上满足上述时序、按下到 click 均命中且未被取消的输入。
它不要求工具栏成功收起。若输入成立而 `strictFocusFirst` 为假，保留原始回执，核对
`toolbar` 的变更序列、结束状态和 click 回调后的观察时长，并复查两栏可见性、焦点与选区。
按下至 click 的事件时间差用于判定手势。工具栏的 280 ms 单击计时则从 click 回调开始。
若未观察到变化，`toolbar.endedBeforeTapDelay` 标出回调后记录是否不足 280 ms。
例如 WebView 延迟约 301 ms 才交付 click 时，从发点后等 550 ms 仍可能过早结束。
即使已经等满 280 ms，也要结合两栏的绘制与命中证据才能判断是否漏收栏。
现场驱动在原来的观察器内调用 `expectBars(page, false)`，保留失败与未决记录，不补点。
此诊断不改变矩阵判分。
`firstRestored` 指移层时仍收缩、到按下回调为止首次观测到恢复的事件和相对移层的毫秒数。
它可能就是按下回调。不能拿恢复通知的时刻反推按下时的视口。
若隐藏请求早于本次 Esc，或新的显示/隐藏请求与该次隐藏交叠，时序保持未知。
输入法原始日志缺失时仍可判断命中和回焦顺序，不能认定严格窗口。
