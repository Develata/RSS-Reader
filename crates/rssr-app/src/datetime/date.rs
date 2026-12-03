use time::{OffsetDateTime, macros::format_description};

/// Expects an already localized list timestamp; also used by date bucket labels.
pub(crate) fn format_date(value: Option<OffsetDateTime>) -> Option<String> {
    value.and_then(|at| at.format(format_description!("[year]-[month]-[day]")).ok())
}
