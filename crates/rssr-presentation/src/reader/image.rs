use std::sync::Arc;

use super::ReaderLoad;

/// The source actually selected by the host, including any inline image data.
/// It is not a cache key and must not be interpreted as an original article URL.
#[derive(Debug, PartialEq, Eq)]
pub struct ReaderImage {
    pub src: String,
    pub alt: String,
}

/// Cloning an open viewer shares the image, even for a large data URL.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub enum ImageViewerState {
    #[default]
    Closed,
    Open(Arc<ReaderImage>),
}

impl ImageViewerState {
    /// The generation is scoped to a mounted reader. The load phase must be
    /// evaluated for the requested article when the activation arrives.
    /// On rejection, leave the current viewer untouched.
    pub fn from_activation(
        load: ReaderLoad,
        current_generation: u64,
        image_generation: u64,
        image: ReaderImage,
    ) -> Option<Self> {
        if load != ReaderLoad::Loaded
            || image_generation != current_generation
            || image.src.trim().is_empty()
        {
            return None;
        }
        Some(Self::Open(Arc::new(image)))
    }

    /// Returns whether the viewer consumed the back or dismiss action.
    pub fn close(&mut self) -> bool {
        matches!(std::mem::take(self), Self::Open(_))
    }
}
