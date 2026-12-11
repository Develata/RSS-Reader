# 文章写入共享规则的 PR 前复核

- 日期：2026-12-11
- 作者：Codex
- 分支：codex/shared-article-writes
- 复核 HEAD：80a3f02b；产品提交：3266cf1f；基线：d2f8270e
- 状态：validated；本地复核完成，准备提交草稿 PR。无关联 tag 或 release。

## 工作摘要与影响范围

复核文章列表中单篇与批量写入、偏好保存队列以及页面卸载后的回执去向。范围为共享 Rust 规则与 Dioxus 页面适配，本次复核环境为 macOS。

## 关键变更

本次新增交接。候选将待写文章 ID、批量写入代次与偏好队列归入 rssr-presentation，宿主保留命令执行、排序锁与页面生命周期判断。按差异核对了批量回执的代次检查、返回同一路由后旧回执的投递位置，以及未知结果后下一笔偏好的处理。

## 验证与验收

- git fetch origin main；git rev-list --left-right --count origin/main...HEAD 返回 0、3。git diff --check origin/main...HEAD 通过。
- git diff --name-only 3266cf1f..80a3f02b 仅列出 docs/ 下四个文件。
- cargo fmt --all --check 通过。
- cargo test --locked -p rssr-app --bin rssr-app -- pages::entries_page::：129 项通过，1 项忽略。
- cargo test --locked -p rssr-app --bin rssr-app -- failure_classes：10 项通过。
- cargo test --locked -p rssr-app --test entries_state_rules --test entries_rules：77 项通过，1 项忽略。
- cargo test --locked -p rssr-presentation：47 项通过。

## 结果、验证边界与交接

此次定向复核未发现阻塞项。此前完整本地 CI、正式 Web 与 macOS 实际窗口结果见[原验收记录](./2026-12-06-article-write-queues.md)。本轮未重跑这些端到端场景。Windows 原生窗口、Android 真机和 iOS 宿主的覆盖边界沿用原记录。远端 CI 以本次草稿 PR 的实际状态为准。
