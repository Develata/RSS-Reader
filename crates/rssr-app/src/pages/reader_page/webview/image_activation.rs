//! WebView sends the visit generation as text to keep all 64 bits intact.
//! Parse it after receiving the message so a bad token cannot stop the listener.
use rssr_presentation::reader::{ImageViewerState, ReaderImage, ReaderLoad};
use serde::Deserialize;

#[derive(Debug, Deserialize)]
pub(crate) struct ReaderImageActivation {
    generation: String,
    src: String,
    alt: String,
}

impl ReaderImageActivation {
    pub(crate) fn into_viewer(self, load: ReaderLoad, generation: u64) -> Option<ImageViewerState> {
        ImageViewerState::from_activation(
            load,
            generation,
            self.generation.parse().ok()?,
            ReaderImage { src: self.src, alt: self.alt },
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn image_generation_rejects_invalid_tokens_and_preserves_u64_precision() {
        let activation = |token: &str| ReaderImageActivation {
            generation: token.into(),
            src: "image.png".into(),
            alt: String::new(),
        };
        for token in ["", "not-a-generation", "1.0", "-1", "18446744073709551616"] {
            assert!(activation(token).into_viewer(ReaderLoad::Loaded, 1).is_none());
        }
        let max = u64::MAX.to_string();
        assert!(activation(&max).into_viewer(ReaderLoad::Loaded, u64::MAX).is_some());
        assert!(activation(&max).into_viewer(ReaderLoad::Loaded, u64::MAX - 1).is_none());
    }
}
