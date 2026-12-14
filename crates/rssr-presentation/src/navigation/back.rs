//! Toolbar back resolves synchronously. System back may require a position
//! capture or a timed exit confirmation. The host supplies monotonic key times.
use std::time::{Duration, Instant};

use super::Destination;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ListOverlay {
    SourceFilter,
    Directory,
}

impl ListOverlay {
    /// A single press may dismiss at most one overlay.
    pub fn top(source_open: bool, directory_open: bool) -> Option<Self> {
        if source_open {
            Some(Self::SourceFilter)
        } else if directory_open {
            Some(Self::Directory)
        } else {
            None
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Navigation {
    Stay,
    History,
    Replace(Destination),
}

impl Navigation {
    /// The actual host path can change during a capture. Compare it only if
    /// history is unavailable and the current page has a fallback.
    pub fn resolve(
        page: Destination,
        has_history: bool,
        is_current: impl FnOnce(Destination) -> bool,
    ) -> Self {
        if has_history {
            return Self::History;
        }
        let fallback = match page {
            Destination::FeedEntries { .. } => Destination::Feeds,
            Destination::Reader { .. } | Destination::Settings | Destination::Feeds => {
                Destination::Entries
            }
            Destination::Startup | Destination::Entries => return Self::Stay,
        };
        if is_current(fallback) { Self::Stay } else { Self::Replace(fallback) }
    }
}

pub const EXIT_CONFIRM_WINDOW: Duration = Duration::from_secs(5);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct HintRound {
    generation: u64,
    pub expires_at: Instant,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Event {
    Consumed,
    Home(Instant),
    Navigate(Navigation),
    HintExpired(HintRound),
    Resumed,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Action {
    None,
    Navigate,
    ArmHintTimeout(HintRound),
    FinishTask,
}

impl Event {
    /// A page consumes back before we inspect history or change a home hint.
    /// A saving editor consumes it even when the editor must remain visible.
    pub fn press(
        page: Destination,
        pressed_at: Instant,
        consumed: bool,
        navigate: impl FnOnce() -> Navigation,
    ) -> Self {
        match page {
            Destination::Startup => Self::Consumed,
            _ if consumed => Self::Consumed,
            Destination::Entries => Self::Home(pressed_at),
            _ => Self::Navigate(navigate()),
        }
    }
}

/// One instance per mounted page. The host owns timers and task dismissal.
#[derive(Default)]
pub struct BackPolicy {
    round: u64,
    confirmation: Option<HintRound>,
    hint_visible: bool,
}

impl BackPolicy {
    pub fn hint_visible(&self) -> bool {
        self.hint_visible
    }

    pub fn handle(&mut self, event: Event) -> Action {
        match event {
            Event::Consumed | Event::Navigate(Navigation::Stay) => Action::None,
            Event::Navigate(_) => Action::Navigate,
            Event::Home(pressed_at) => {
                if self.confirmation.take().is_some_and(|round| pressed_at < round.expires_at) {
                    self.hint_visible = false;
                    return Action::FinishTask;
                }
                self.round += 1;
                let round = HintRound {
                    generation: self.round,
                    expires_at: pressed_at + EXIT_CONFIRM_WINDOW,
                };
                self.confirmation = Some(round);
                self.hint_visible = true;
                Action::ArmHintTimeout(round)
            }
            Event::HintExpired(round) => {
                // The timer only hides the prompt. An on-time key may still be awaiting UI dispatch.
                if self.confirmation == Some(round) {
                    self.hint_visible = false;
                }
                Action::None
            }
            Event::Resumed => {
                self.confirmation = None;
                self.hint_visible = false;
                Action::None
            }
        }
    }
}
