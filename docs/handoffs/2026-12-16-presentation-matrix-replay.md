# 共享逻辑第 1–13 项六端证据复核

- 2026-12-16 · Codex · 本地分支 `codex/presentation-closeout` · 状态 `validated`（本地自动化）
- 验收代码 `309e3cfc45824f6b386365e31bd8c5bc393ecf67`
- 原交接 `e823a33e763c135c736b0be0f3b4ddd3b8cebe1d` → Windows 交接 `302d568c0c5b2e465a3d5433bf42408e5d71d26b` → 本记录所在文档提交。无 tag 或 release。

## 工作摘要

[共享清单](../design/native-shared-logic-inventory.md)第 1–13 项的本地自动化验收完成。Mac 使用验收代码中的判分器，从[五端原始材料](./2026-12-15-presentation-finish.md)和 [Windows 最终完整一轮](./2026-12-15-windows-shared-closeout.md)重建结果。正式 Web 40、Pages 1、macOS 2、Linux 2、Android 模拟器 11、Windows 4，共 **60/60**。本轮在 Mac 上重判存档，没有重跑设备或远端 CI。

## 影响范围与关键变更

保留原两份交接和[五端证据索引](../testing/evidence/2026-12-15-presentation-finish.json)，更新共享清单和交接目录。Windows 分支保留在 `302d568c`，原 `codex/presentation-finish` 保留在 `e823a33e`。产品、矩阵、驱动和工作流均未改动。未改动 main 或 #85，未推送、合并或发布。

## 验证与验收

### 自动化验证

1. 校验回传 ZIP 的 SHA-256、CRC 和清单中的 145 个文件。用 `git bundle verify`、独立裸仓库的 `git fsck --full` 和父提交检查核实增量包。新增文件仅 Windows 交接，与 ZIP 内副本相同。`git diff --exit-code 309e3cfc 302d568c -- . ':(exclude)docs/**'` 通过，矩阵文件也相同。
2. 用 `git archive` 从验收代码导出判分脚本、应用入口、主题预设与矩阵。五端 48 份输入和回执均与原 Mac 文件逐字节相同。未加入 Windows 时重现 56/60，仅缺 W01–W04。
3. 分别用 `check_ui_feedback_matrix.py --profile windows` 重判首轮、六次单项诊断和末轮，逐一比对原回执。首轮完整汇总为 59/60，文件面板失焦导致 WINFILES 失败，W03 缺断言判为 `missing`。第六次单项诊断通过 W03，未计入最终成绩。
4. 仅用末轮三组重判 Windows，W01–W04 分别通过 4、6、3、8 个断言。进程记录、WebView2 父 PID、EXE 摘要与各自回执一致。1280 和 390 CSS px 下，返回、段落上方插入 96 px 后恢复、收栏的实测段落偏差均为 0 px。W03 两次对话框归属同一 PID，六次页面读数与 Windows 端 SQLite 审计结果一致。
5. `summarize_ui_matrix.py --pages` 重放六端得到 60/60，未发现报告差异。Windows 原判与其独立重判逐字节相同。Mac 重判和最终汇总与回传的对应 JSON 仅差 LF / CRLF，统一换行后逐字节相同。保留两端原始摘要。
6. `git diff --check`、交接文档相对链接检查及原证据索引的 211 份文件与 20 份早期记录的摘要核对通过。

### 手工验收

[H01–H06](../testing/release-ui-coverage-matrix.md#原生-ci-与实机留证) **0/6，全部未执行**。包括 VoiceOver、NVDA、TalkBack、Orca、真机边缘操作及实体键盘与中文输入法。自动化过程中的输入布局切换不计入 H06。

## 结果与证据

| 文件 | SHA-256 |
| --- | --- |
| `RSS-Reader-Windows-closeout-309e3cfc.zip` | `fdadb5628204f4c3c323319b3a4aeab97ee97cc5b75e7bc4923ff04dba5ab24b` |
| `windows-closeout.bundle` | `f49b8f6f2ade8d8d1661f953b2cc4ce265b12afcd5619995cf94125383ac9007` |
| Windows `evidence/full.json` | `06d03cb933167a02f99ec26abd41946cd40b4da143253294b81bb1dd1e988e95` |
| Mac `mac-full.json` | `20ff9dd525c80fc821285fe5739c581f531e5e6748940bcd48ce5651f76e0c5e` |
| `RSS-Reader-309e3cfc-60of60.zip` | `0befe986a6f121f916337e0bb0b59cf1ff6c17d565093b4d1944f58c62096d44` |

## 风险与后续事项

- W03 诊断中观察到前台切换和中文布局下路径不匹配，英文布局下最终路径完整匹配。未确认产品缺陷。末次补采截图遇宿主退出，重进字段断言和页面读数已记录。回传包没有 EXE 或 SQLite，Mac 无法重算二进制摘要或直接读库。
- 阅读器日志有 24 条 Dioxus `__copy_value_hoisted` 警告，跟进点为[标记回执处理](../../crates/rssr-app/src/pages/reader_page/session.rs#L161)。本轮未见回执归属或资源清理断言失败。启动时夹具刷新有警告，本次 Windows 验收不涵盖在线刷新。
- 此结论限定于上述代码与本地自动化。Android B08 偶发现象、人工实测和发布批准仍单列。

## 给下一位 Agent 的备注

本机工作树的 `target/windows-return-309e3cfc-3WzvDcWU/` 下保留解包材料、分轮判分和六端重放 ZIP。重放包只含判分输入、六端回执、Mac 汇总和校验清单。Windows 截图与失败历史保留在原回传包。重放包解压至空目录后校验 53 个文件，Mac 汇总逐字节一致。令 `D` 指向解压根目录，在上述验收代码下运行。

```bash
(cd "$D" && shasum -a 256 -c SHA256SUMS)
python3 scripts/summarize_ui_matrix.py --commit 309e3cfc45824f6b386365e31bd8c5bc393ecf67 \
  --evidence "$D/evidence" --pages "$D/evidence/pages" --output "$D/replay.json"
cmp "$D/mac-full.json" "$D/replay.json"
```
