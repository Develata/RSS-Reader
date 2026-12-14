use dioxus::prelude::{Signal, WritableExt};

/// Sets the status and its tone (`info`, `error`, `success`, or `unknown` for an outcome that may
/// have happened).
pub fn set_status(
    mut status: Signal<String>,
    mut status_tone: Signal<String>,
    message: impl Into<String>,
    tone: impl Into<String>,
) {
    status.set(message.into());
    status_tone.set(tone.into());
}
