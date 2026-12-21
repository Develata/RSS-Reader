#[cfg(test)]
use rssr_api::{BackendError, ErrorCode};
pub(crate) use rssr_presentation::commands::UiFailure;

/// Test only: a plain failure (`internal`) with `message`.
#[cfg(test)]
pub(crate) fn plain(message: &str) -> UiFailure {
    UiFailure::new("测试", BackendError::new(ErrorCode::Internal, message))
}
