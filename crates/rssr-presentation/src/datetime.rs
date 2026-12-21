//! Format an instant already localized by the host. Never sample the current
//! offset for an article published under a different offset.
use time::{OffsetDateTime, UtcOffset, macros::format_description};

/// Expects an already localized list timestamp; also used by date bucket labels.
pub fn format_date(value: Option<OffsetDateTime>) -> Option<String> {
    value.and_then(|at| at.format(format_description!("[year]-[month]-[day]")).ok())
}

/// Display an already localized publication time, including its offset.
pub fn format_timestamp(at: OffsetDateTime) -> Option<String> {
    let date = at.format(format_description!("[year]-[month]-[day] [hour]:[minute]")).ok()?;
    let offset = at.offset();
    if offset == UtcOffset::UTC {
        return Some(format!("{date} UTC"));
    }
    let seconds = offset.whole_seconds();
    let magnitude = seconds.unsigned_abs();
    let mut suffix = format!(
        "UTC{}{:02}:{:02}",
        if seconds < 0 { '-' } else { '+' },
        magnitude / 3600,
        magnitude / 60 % 60
    );
    if !magnitude.is_multiple_of(60) {
        suffix.push_str(&format!(":{:02}", magnitude % 60));
    }
    Some(format!("{date} {suffix}"))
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
    }

    #[test]
    fn offset_seconds_and_dst_changes_are_formatted_for_the_supplied_instant() {
        for (raw, expected) in [
            ("2026-03-08T06:59:00Z", "2026-03-08 01:59 UTC-05:00"),
            ("2026-03-08T07:00:00Z", "2026-03-08 03:00 UTC-04:00"),
        ] {
            let utc = OffsetDateTime::parse(raw, &Rfc3339).unwrap();
            let hours = if utc.hour() < 7 { -5 } else { -4 };
            let local = utc.to_offset(UtcOffset::from_hms(hours, 0, 0).unwrap());
            assert_eq!(format_timestamp(local).as_deref(), Some(expected));
        }
        let local = OffsetDateTime::UNIX_EPOCH.to_offset(UtcOffset::from_hms(0, -30, -21).unwrap());
        assert_eq!(format_timestamp(local).as_deref(), Some("1969-12-31 23:29 UTC-00:30:21"));
    }
}
