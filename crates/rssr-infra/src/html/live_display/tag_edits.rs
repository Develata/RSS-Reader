//! One attribute serializer for both live normalization and local copies.
//! Count or emit the same borrowed fragments, including escaped values.
use std::borrow::Cow;
use std::collections::{BTreeMap, HashSet};

use super::HtmlTag;

/// Missing names keep their first original attribute. None removes it.
/// New attributes follow existing ones in key order.
#[derive(Default)]
pub(super) struct AttributeChanges<'a> {
    values: BTreeMap<&'static str, Option<Cow<'a, str>>>,
}

impl<'a> AttributeChanges<'a> {
    pub(super) fn remove(&mut self, name: &'static str) {
        self.values.insert(name, None);
    }

    pub(super) fn set(&mut self, name: &'static str, value: impl Into<Cow<'a, str>>) {
        let value = value.into();
        // A single data URL can appear on thousands of targets. Do not
        // re-scan or copy its base64 payload for each target.
        let escaped = if needs_escape(&value) {
            let mut buf = String::with_capacity(value.len());
            emit_escaped(&value, &mut |piece| buf.push_str(piece));
            Cow::Owned(buf)
        } else {
            value
        };
        self.values.insert(name, Some(escaped));
    }

    pub(super) fn rewrite(&self, tag: &HtmlTag) -> Option<String> {
        if self.values.is_empty() {
            return None;
        }
        let mut out = String::with_capacity(tag.end - tag.start);
        self.emit(tag, |part| out.push_str(part));
        Some(out)
    }

    fn emit(&self, tag: &HtmlTag, mut emit: impl FnMut(&str)) {
        debug_assert!(!tag.is_end_tag && matches!(tag.name, "img" | "source"));
        emit("<");
        emit(&tag.original_name);
        // Avoid rehashing potentially long names during table growth.
        let mut seen = HashSet::with_capacity(tag.attributes.len());
        for attr in &tag.attributes {
            if !seen.insert(attr.name.as_str()) {
                continue;
            }
            match self.values.get(attr.name.as_str()) {
                Some(None) => {}
                Some(Some(value)) => emit_changed(&attr.original_name, value, &mut emit),
                None => {
                    emit(" ");
                    emit(&attr.original_name);
                    if let Some(value) = &attr.value {
                        emit("=\"");
                        emit_escaped(value, &mut emit);
                        emit("\"");
                    }
                }
            }
        }
        for (&name, value) in &self.values {
            if let Some(value) = value
                && !seen.contains(name)
            {
                emit_changed(name, value, &mut emit);
            }
        }
        emit(if tag.self_closing { "/>" } else { ">" });
    }
}

fn emit_changed(name: &str, escaped: &str, emit: &mut impl FnMut(&str)) {
    emit(" ");
    emit(name);
    emit("=\"");
    emit(escaped);
    emit("\"");
}

fn needs_escape(raw: &str) -> bool {
    raw.contains('&') || raw.contains('"') || raw.contains('<')
}

fn emit_escaped(raw: &str, emit: &mut impl FnMut(&str)) {
    if !needs_escape(raw) {
        emit(raw);
        return;
    }
    let mut cursor = 0;
    for (i, ch) in raw.match_indices(['&', '"', '<']) {
        emit(&raw[cursor..i]);
        emit(match ch {
            "&" => "&amp;",
            "\"" => "&quot;",
            _ => "&lt;",
        });
        cursor = i + 1;
    }
    emit(&raw[cursor..]);
}

#[cfg(not(target_arch = "wasm32"))]
pub(super) fn apply_localized(
    html: &str,
    tags: &[HtmlTag],
    changes: &[Option<&AttributeChanges<'_>>],
    allowance: usize,
) -> Option<String> {
    debug_assert_eq!(tags.len(), changes.len());
    let targets = tags.iter().zip(changes).filter_map(|(tag, edit)| Some((tag, (*edit)?)));
    let mut replaced = 0usize;
    let mut written = 0usize;
    for (tag, edit) in targets.clone() {
        edit.emit(tag, |part| written = written.saturating_add(part.len()));
        if written > allowance {
            return None;
        }
        replaced += tag.end - tag.start;
    }
    if written == 0 {
        return None;
    }
    let bytes = html.len().checked_sub(replaced)?.checked_add(written)?;
    let mut out = String::with_capacity(bytes);
    let mut cursor = 0;
    for (tag, edit) in targets {
        out.push_str(&html[cursor..tag.start]);
        edit.emit(tag, |part| out.push_str(part));
        cursor = tag.end;
    }
    out.push_str(&html[cursor..]);
    debug_assert_eq!(out.len(), bytes);
    Some(out)
}

#[cfg(all(test, not(target_arch = "wasm32")))]
mod tests {
    use super::{AttributeChanges, apply_localized};
    use crate::html::live_display::parse_image_tags;

    #[test]
    fn limit_counts_serialized_tag_bytes_but_not_surrounding_text() {
        let html =
            r#"前<ImG alt='🙂&amp;&#34;&lt;' SRC='one' src='two' hidden data-srcset='x' />后"#;
        let tags = parse_image_tags(html);
        let mut img = AttributeChanges::default();
        img.set("src", "x&\"<");
        img.remove("data-srcset");
        let tag = r#"<ImG alt="🙂&amp;&quot;&lt;" SRC="x&amp;&quot;&lt;" hidden/>"#;
        let edits = [Some(&img)];
        assert_eq!(img.rewrite(&tags[0]).as_deref(), Some(tag));
        assert!(apply_localized(html, &tags, &edits, tag.len() - 1).is_none());
        let output = apply_localized(html, &tags, &edits, tag.len()).unwrap();
        assert_eq!(output, format!("前{tag}后"));
        assert!(apply_localized(html, &tags, &[None], tag.len()).is_none());
    }
}
