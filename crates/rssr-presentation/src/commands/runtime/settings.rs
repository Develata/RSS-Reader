use super::{Opened, call};
use crate::commands::{SettingsCommand, SettingsPageIntent, UiFailure, UiIntent};
use crate::results::config_import_summary;
use rssr_application::RemoteConfigPullOutcome;
pub(super) async fn execute(backend: Opened<'_>, command: SettingsCommand) -> Vec<UiIntent> {
    match command {
        SettingsCommand::Load => match call(backend, |b| b.load_settings()).await {
            Ok(settings) => settings_intents(vec![SettingsPageIntent::SettingsLoaded(settings)]),
            Err(error) => settings_failed("读取设置", error),
        },
        SettingsCommand::UpdateSettings { patch, success_message } => {
            match call(backend, |b| b.update_settings(patch)).await {
                Ok(settings) => settings_intents(vec![
                    SettingsPageIntent::SettingsLoaded(settings),
                    SettingsPageIntent::SetStatus {
                        message: success_message,
                        tone: "info".to_string(),
                    },
                ]),
                Err(error) => settings_failed("保存设置", error),
            }
        }
        SettingsCommand::PushConfig { target } => {
            let pushed = call(backend, |b| b.push_remote_config(&target)).await;
            match pushed {
                Ok(outcome) => settings_intents(vec![SettingsPageIntent::SetStatus {
                    message: format!(
                        "配置已上传到 WebDAV：{} 个订阅。",
                        outcome.exported_feed_count
                    ),
                    tone: "info".to_string(),
                }]),
                Err(error) => settings_failed("上传配置", error),
            }
        }
        SettingsCommand::PullConfig { target } => {
            let pulled = call(backend, |b| b.pull_remote_config(&target)).await;
            match pulled {
                Ok(RemoteConfigPullOutcome { import: Some(import) }) => {
                    let summary = config_import_summary(&import);
                    settings_intents(vec![
                        SettingsPageIntent::SettingsLoaded(import.settings),
                        SettingsPageIntent::SetStatus {
                            message: format!("已从 WebDAV 下载并导入配置：{summary}。"),
                            tone: "info".to_string(),
                        },
                    ])
                }
                Ok(RemoteConfigPullOutcome { import: None }) => {
                    settings_intents(vec![SettingsPageIntent::SetStatus {
                        message: "远端配置不存在。".to_string(),
                        tone: "info".to_string(),
                    }])
                }
                Err(error) => settings_failed("下载配置", error),
            }
        }
        SettingsCommand::LoadRemoteSync => match call(backend, |b| b.load_remote_sync()).await {
            Ok(view) => vec![UiIntent::RemoteSyncLoaded(view)],
            Err(error) => settings_failed("读取 WebDAV 自动同步", error),
        },
        SettingsCommand::SaveRemoteSync(remote) => {
            let saved =
                call(backend, |b| b.save_remote_sync(&remote.endpoint, &remote.remote_path)).await;
            match saved {
                Ok(view) => vec![
                    UiIntent::RemoteSyncLoaded(view),
                    UiIntent::SettingsPage(SettingsPageIntent::SetStatus {
                        message: "已记住 WebDAV 端点：之后启动和修改配置后会自动同步。".to_string(),
                        tone: "info".to_string(),
                    }),
                ],
                Err(error) => settings_failed("记住 WebDAV 端点", error),
            }
        }
        SettingsCommand::ClearRemoteSync => {
            let cleared = call(backend, |b| async move {
                b.clear_remote_sync().await?;
                b.load_remote_sync().await
            })
            .await;
            match cleared {
                Ok(view) => vec![
                    UiIntent::RemoteSyncLoaded(view),
                    UiIntent::SettingsPage(SettingsPageIntent::SetStatus {
                        message: "已停用 WebDAV 自动同步，并删除保存的凭据。".to_string(),
                        tone: "info".to_string(),
                    }),
                ],
                Err(error) => settings_failed("停用 WebDAV 自动同步", error),
            }
        }
    }
}

fn settings_intents(intents: Vec<SettingsPageIntent>) -> Vec<UiIntent> {
    intents.into_iter().map(UiIntent::SettingsPage).collect()
}

fn settings_failed(action: &'static str, error: rssr_api::BackendError) -> Vec<UiIntent> {
    vec![UiIntent::Failed(UiFailure::new(action, error))]
}
