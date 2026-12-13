//! Theme values and presentation, without a renderer or a file picker.
//! The settings form owns edits and file requests. The application owns one
//! [ThemePreview] and falls back to its latest stored appearance on close.
mod preset;
mod preview;

pub use preset::{Preset, ThemeCard, ThemeChoice};
pub use preview::{PreviewOwner, ThemeAppearance, ThemePreview};

/// Native file reads preserve the original text. Browser imports follow
/// FileReader's treatment of a leading UTF-8 signature.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum BomPolicy {
    Preserve,
    StripOne,
}

pub fn decode_css_file(bytes: Vec<u8>, bom: BomPolicy) -> Result<String, String> {
    let mut raw =
        String::from_utf8(bytes).map_err(|err| format!("CSS 文件不是有效 UTF-8：{err}"))?;
    if bom == BomPolicy::StripOne && raw.starts_with('\u{feff}') {
        raw.remove(0);
    }
    Ok(raw)
}
