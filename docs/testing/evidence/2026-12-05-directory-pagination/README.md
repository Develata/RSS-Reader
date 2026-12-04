# 在正式 Web 中测量目录与翻页

基线为 `757f2456`，候选为 `259bbd53`。所有计时均在 macOS arm64、Apple M6 和 Chrome for Testing 158.0.8127.107 上采集。浏览器视口 1440 × 900，DPR 1，时区为 Asia/Singapore。Rust 1.100.1、Dioxus CLI 0.7.9、wasm-bindgen 0.2.128 和 Playwright 1.64.1。结果解释及行为验收见[交接记录](../../../handoffs/2026-12-05-directory-pagination-timing.md)。

## 测量口径

每个组合使用独立 SQLite 与浏览器上下文，40 个订阅轮流发布，每 7 小时一篇，每页 50 篇，显示归档。每轮先从第一页翻到第二页再返回，随后计入 1 → 6 → 1 的十次相邻翻页。逐批轮换四个组合的运行次序。

- `dom` 从可信点击的时间戳起算，到观察到页码、分组模式、目标区间的 50 个不同文章 ID 均已就绪。再过两次动画帧回调核对文章顺序并记录 `twoRaf`。这两个量均以毫秒计，实际屏幕呈现时延和掉帧率需要另行测量。
- 正式包的交互时延从原始 release 构建采集。诊断包在对应 Rust 源码上加入 User Timing 标记。字段 `full` 是对全量文章分组，`model` 是从该树生成完整目录和导航项，`directory` 是两项之和。`keys` 记录 presenter 为当次分组取键的时间，`presenter` 还包含当页卡片分组和临时对象的回收。Chrome 的分段采样精度约为 0.1 ms。
- 正式包和诊断包各采 4 批，各组合 40 次。P50 取中间两个样本的平均，P95 取升序第 ⌈0.95n⌉ 个。每次翻页的 ID 顺序哈希在同数据、分组和目标页之间交叉核对。
- 配对实验使用未插桩的 release 包。A 是主线，B 是指定的实验实现或最终候选。12 轮次序依次为 AA、AB、BA、AA、AB、BA、BA、AB、AA、BA、AB、AA。每轮两端使用相同数据和翻页顺序，每个进程启动新浏览器。按相同前后页配对，逐轮计算十次 `A − B` 的中位数；AA 比较同一主线二进制的两次运行。AA 的样本独立于汇总 A/B 的百分位。

## 复跑

在仓库根目录运行。将相应提交分别导出到 `target/` 下的源码目录。每个变体使用独立的 Cargo 产物目录和 Web 输出目录。由同一提交构建 release 正式 Web、`rssr-web` 和 `browser_fixture_library`。设置 `RSSR_BUILD_ID` 为 `git-` 加提交前 12 位。正式交互时延直接使用原始产物。对诊断源码执行下列对应的补丁命令，再以相同版本和参数构建。补丁仅用于这里指定的提交。

```sh
evidence="$PWD/docs/testing/evidence/2026-12-05-directory-pagination"
patch -d "$baseline_diagnostic_source" -p1 < "$evidence/baseline-timing.patch"
patch -d "$candidate_diagnostic_source" -p1 < "$evidence/candidate-timing.patch"
patch -d "$experiment_source" -p1 < "$evidence/group-tree-experiment.patch"
```

实验构建复用全量分组树。最终候选只持有生成的完整目录，各页单独从当前数据取卡片。两者分别对照同一主线。编译入口如下。

```sh
dx bundle --platform web --package rssr-app --release --locked --debug-symbols false --out-dir "$web_output"
cargo build --locked --release -p rssr-web -p rssr-infra --bin rssr-web --example browser_fixture_library
```

回到仓库根目录，将 `PUBLIC_DIR` 指向 Web 输出中的 `public`，将 `RSSR_WEB_BIN`、`RSSR_FIXTURE_BIN` 分别指向服务器和夹具生成器，将 `CHROME_BIN`、`NODE_PATH` 指向 Chrome 可执行文件及含 Playwright 的 Node 模块目录。脚本核对服务器构建 ID，使用本机回环端口 18631。每次运行指定不同产物目录，依次执行。

```sh
DIRECTORY_TIMED=0 node "$evidence/measure.cjs" "$PWD/target/directory-measure/official" 4
DIRECTORY_TIMED=1 node "$evidence/measure.cjs" "$PWD/target/directory-measure/instrumented" 4
# 切到优化候选的诊断构建后，断言首次建立目录，所有普通翻页均复用它。
DIRECTORY_TIMED=1 DIRECTORY_EXPECT_CACHED=1 node "$evidence/measure.cjs" "$PWD/target/directory-measure/candidate-instrumented" 4
```

复跑配对时，按上述 12 轮分别切换正式 Web、服务器和构建 ID。每端传入最后一个参数 `1`，并设置 `DIRECTORY_BATCH_OFFSET` 为从 0 起算的该轮序号，可复现组合次序。每个产物目录中的 `samples.json` 包含逐次测量。交付的 CSV 保留毫秒值至小数点后三位。

## 数据文件

[主线逐次测量](./baseline.csv)和[候选逐次测量](./candidate.csv)同时保留正式包及诊断包的数据。[全树复用实验](./experiment-pairs.csv)和[最终候选配对](./final-pairs.csv)各有 960 次点击。用 `python3 summarize.py` 可从这些文件重算分组百分位、逐轮配对差，并校验跨版本的页内文章顺序。参与测量的页面、服务器和夹具的 SHA-256 见[构建身份](./builds.json)。[界面对照](./page-equivalence.json)保存八组截图和可见内容的核对结果。

针对最后一组主线自比中两次较大的波动，另取 2,000 篇时间分组，在同一 Chrome 进程中每次点击后交替构建。各端仍有独立页面、服务器和资料库。先将目标标签置前，随后才采计点击耗时，同一轮中两端交替先操作。将 `RSSR_BUILD_ID`、`RSSR_WEB_BIN`、`RSSR_FIXTURE_BIN`、`PUBLIC_DIR` 各设置一组带 `A_` 和 `B_` 前缀的变量，在仓库根运行 `node "$evidence/interleave.cjs" "$PWD/target/directory-measure/interleave"`。该复核使用端口 18633–18635，涵盖四轮 AA、八轮 AB。表中的 `slot` 0 为主线，1 为本轮对照，`ordinal` 是同一次翻页的操作先后。[逐点击原始数据](./click-pairs.csv)

原生 Rust 时间以纳秒记录。对两个提交分别用 release 依赖和优化级别 3 编译 `entries_state_rules`，单线程执行 `measure_entries_projection --ignored --nocapture --test-threads=1`，两端先后次序逐轮互换。每个数值是 300 次的平均；交接记录列出八轮之间的中位数。[原生逐轮数据](./native-pairs.csv)
