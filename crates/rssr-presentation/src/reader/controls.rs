//! Discrete effects of reader input. The host supplies actual focus, selection,
//! viewport edges, movement and line height. It can project this table once,
//! without a renderer or an async round trip on pointer and scroll events.
use serde::Serialize;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Bars {
    #[default]
    Keep,
    Show,
    Hide,
    Toggle,
    Restore,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ControlsEffect {
    pub bars: Bars,
    pub cancel_tap: bool,
    pub end_scroll: bool,
    pub forget_click: bool,
}

#[derive(Debug, Clone, Copy, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ReadingControls {
    pub tap_slop_px: u16,
    pub max_tap_ms: u16,
    pub word_selection_ms: u16,
    pub edge_slop_px: u16,
    pub scroll_start_ms: u16,
    pub scroll_idle_ms: u16,

    pub reset: ControlsEffect,
    pub pointer_down: ControlsEffect,
    pub interrupt: ControlsEffect,
    pub multi_touch: ControlsEffect,
    pub tap: ControlsEffect,
    pub word_selection: ControlsEffect,
    pub scroll_start: ControlsEffect,
    pub scroll_line: ControlsEffect,
    pub reached_edge: ControlsEffect,
    pub focus_controls: ControlsEffect,
    pub focus_content: ControlsEffect,
}

impl Default for ReadingControls {
    fn default() -> Self {
        use Bars::{Hide, Restore, Show, Toggle};
        let keep = ControlsEffect::default();
        let interrupt = ControlsEffect { cancel_tap: true, ..keep };
        // A second press can still complete the browser's word selection.
        // Starting a scroll or another visit instead forgets the first click.
        let pointer_down = ControlsEffect { end_scroll: true, ..interrupt };
        Self {
            tap_slop_px: 8,
            max_tap_ms: 450,
            word_selection_ms: 280,
            edge_slop_px: 2,
            scroll_start_ms: 1000,
            scroll_idle_ms: 240,
            reset: ControlsEffect { bars: Show, forget_click: true, ..pointer_down },
            pointer_down,
            interrupt,
            multi_touch: pointer_down,
            tap: ControlsEffect { bars: Toggle, ..keep },
            word_selection: ControlsEffect { bars: Restore, forget_click: true, ..keep },
            scroll_start: ControlsEffect { forget_click: true, ..interrupt },
            scroll_line: ControlsEffect { bars: Hide, ..keep },
            reached_edge: ControlsEffect { bars: Show, ..keep },
            focus_controls: ControlsEffect { bars: Show, ..pointer_down },
            // Transferring focus into the paragraph must not eat the tap.
            focus_content: ControlsEffect { end_scroll: true, ..keep },
        }
    }
}
