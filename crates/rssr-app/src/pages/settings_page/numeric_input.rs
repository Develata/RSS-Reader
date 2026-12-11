//! Numeric draft input and its field-local parse feedback. Range checks and
//! page-size normalization belong to the existing save path.
use rssr_application::SettingsPatch;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum NumericField {
    RefreshInterval,
    ArchiveAfterMonths,
    EntriesPageSize,
    ReaderFontScale,
}

impl NumericField {
    pub(super) const ALL: [Self; 4] = [
        Self::RefreshInterval,
        Self::ArchiveAfterMonths,
        Self::EntriesPageSize,
        Self::ReaderFontScale,
    ];

    pub(super) fn is_set_in(self, patch: &SettingsPatch) -> bool {
        match self {
            Self::RefreshInterval => patch.refresh_interval_minutes.is_some(),
            Self::ArchiveAfterMonths => patch.archive_after_months.is_some(),
            Self::EntriesPageSize => patch.entries_page_size.is_some(),
            Self::ReaderFontScale => patch.reader_font_scale.is_some(),
        }
    }

    fn parse(self, text: &str) -> Option<SettingsPatch> {
        let mut patch = SettingsPatch::default();
        match self {
            Self::RefreshInterval => patch.refresh_interval_minutes = Some(text.parse().ok()?),
            Self::ArchiveAfterMonths => patch.archive_after_months = Some(text.parse().ok()?),
            Self::EntriesPageSize => patch.entries_page_size = Some(text.parse().ok()?),
            Self::ReaderFontScale => {
                // An overflowing exponent parses as infinity, which a JSON patch would send as null.
                patch.reader_font_scale = Some(text.parse::<f32>().ok().filter(|n| n.is_finite())?);
            }
        }
        Some(patch)
    }
}

#[derive(Default)]
pub(super) struct NumericFeedback {
    invalid_at: [Option<(u64, String)>; 4],
}

impl NumericFeedback {
    pub(super) fn input(
        &mut self,
        field: NumericField,
        text: &str,
        revisions: [u64; 4],
    ) -> Option<SettingsPatch> {
        let patch = field.parse(text);
        let slot = field as usize;
        self.invalid_at[slot] = patch.is_none().then(|| (revisions[slot], text.to_owned()));
        patch
    }

    pub(super) fn invalid_input(&self, field: NumericField, revisions: [u64; 4]) -> Option<&str> {
        let slot = field as usize;
        let (revision, text) = self.invalid_at[slot].as_ref()?;
        (*revision == revisions[slot]).then_some(text)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use NumericField::*;

    #[test]
    fn parsed_values_target_one_draft_field_before_save_validation() {
        let mut feedback = NumericFeedback::default();
        for (field, text, expected) in [
            (
                RefreshInterval,
                "+0075",
                SettingsPatch { refresh_interval_minutes: Some(75), ..Default::default() },
            ),
            (
                ArchiveAfterMonths,
                "4294967295",
                SettingsPatch { archive_after_months: Some(u32::MAX), ..Default::default() },
            ),
            (
                EntriesPageSize,
                "0",
                SettingsPatch { entries_page_size: Some(0), ..Default::default() },
            ),
            (
                ReaderFontScale,
                "1.25e0",
                SettingsPatch { reader_font_scale: Some(1.25), ..Default::default() },
            ),
            (
                ReaderFontScale,
                "-3",
                SettingsPatch { reader_font_scale: Some(-3.0), ..Default::default() },
            ),
        ] {
            assert_eq!(feedback.input(field, text, [0; 4]), Some(expected));
            assert!(feedback.invalid_input(field, [0; 4]).is_none());
        }
    }

    #[test]
    fn unrepresentable_input_has_feedback_and_no_draft_patch() {
        let mut feedback = NumericFeedback::default();
        for field in [RefreshInterval, ArchiveAfterMonths, EntriesPageSize] {
            for text in ["", "1.5", "-1", " 3", "4294967296"] {
                assert!(feedback.input(field, text, [0; 4]).is_none(), "{field:?} {text:?}");
                assert_eq!(feedback.invalid_input(field, [0; 4]), Some(text));
            }
        }
        for text in ["", "1,25", "NaN", "inf", "-inf", "1e100", "-1e100"] {
            assert!(feedback.input(ReaderFontScale, text, [0; 4]).is_none(), "{text:?}");
            assert!(feedback.invalid_input(ReaderFontScale, [0; 4]).is_some());
        }
    }
}
