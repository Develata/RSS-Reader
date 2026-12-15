//! UI display only. List timestamps are localized once when loading the UI snapshot;
//! cards and all grouping levels consume that same value. Storage retains its original instant.
mod date;

pub(crate) use date::format_date;
use rssr_presentation::commands::format_timestamp;
use time::OffsetDateTime;

pub(crate) fn local_timestamp(value: OffsetDateTime) -> OffsetDateTime {
    crate::bootstrap::local_time::at(value)
}

pub(crate) fn format_datetime(value: Option<OffsetDateTime>) -> Option<String> {
    value.and_then(|at| format_timestamp(local_timestamp(at)))
}

#[cfg(test)]
mod tests {
    use super::*;
    use time::{UtcOffset, format_description::well_known::Rfc3339};

    #[test]
    fn offsets_cross_days_and_preserve_fractional_hours() {
        let instant = OffsetDateTime::parse("2026-09-25T01:30:00Z", &Rfc3339).unwrap();
        for (seconds, date, full) in [
            (-10800, "2026-09-24", "2026-09-24 22:30 UTC-03:00"),
            (19800, "2026-09-25", "2026-09-25 07:00 UTC+05:30"),
            (45900, "2026-09-25", "2026-09-25 14:15 UTC+12:45"),
            (0, "2026-09-25", "2026-09-25 01:30 UTC"),
        ] {
            let local = instant.to_offset(UtcOffset::from_whole_seconds(seconds).unwrap());
            assert_eq!(format_date(Some(local)).as_deref(), Some(date));
            assert_eq!(format_timestamp(local).as_deref(), Some(full));
        }
    }

    #[test]
    fn missing_timestamp_has_no_label() {
        assert_eq!(format_date(None), None);
        assert_eq!(format_datetime(None), None);
    }
}
