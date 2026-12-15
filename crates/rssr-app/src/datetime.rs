//! The host maps each instant to its own local offset. Presentation owns the text.
use time::OffsetDateTime;

pub(crate) fn local_timestamp(value: OffsetDateTime) -> OffsetDateTime {
    crate::bootstrap::local_time::at(value)
}
