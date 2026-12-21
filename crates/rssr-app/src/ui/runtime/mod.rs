//! The application opens its own backend and runs the shared dispatcher in
//! the caller's task. The dispatcher cannot reach the process-wide services.
pub(crate) mod backend;
#[cfg(all(test, not(target_arch = "wasm32")))]
mod characterization;
#[cfg(all(test, not(target_arch = "wasm32")))]
mod failure_classes;
#[cfg(all(test, not(target_arch = "wasm32")))]
pub(crate) mod fake_backend;
#[cfg(all(test, not(target_arch = "wasm32")))]
mod reread;

use rssr_presentation::commands::{ReaderCommand, UiCommand, UiIntent, execute};

pub(crate) async fn execute_ui_command(command: UiCommand) -> Vec<UiIntent> {
    let localizing = match &command {
        UiCommand::Reader(ReaderCommand::LocalizeEntryAssets { entry_id }) => Some(*entry_id),
        _ => None,
    };
    let opened = backend::backend().await;
    let backend = match opened {
        Ok(ref backend) => Ok(backend.as_ref()),
        Err(error) => Err(error),
    };
    let intents = execute(backend, command, crate::datetime::local_timestamp).await;
    if let (Some(entry_id), [UiIntent::Unshown(failure)]) = (localizing, intents.as_slice()) {
        tracing::debug!(entry_id, error = %failure.error, "当前文章正文图片按需本地化未能完成");
    }
    intents
}
