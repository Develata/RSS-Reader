//! The host observes one computed layout per page. Only opening and closing
//! a panel is an interaction. A measured presentation change is not a command.
use dioxus::prelude::*;
use rssr_presentation::navigation::panels::DirectoryPanel;
pub(crate) use rssr_presentation::navigation::panels::DirectoryPlacement;

#[derive(Clone, Copy, Default, Debug, PartialEq, Eq, serde::Deserialize)]
#[serde(rename_all = "lowercase")]
enum FilterMode {
    #[default]
    Split,
    Inline,
    Popover,
    Drawer,
}

#[derive(Clone, Copy, Default, Debug, PartialEq, Eq, serde::Deserialize)]
pub(crate) struct Filters {
    mode: FilterMode,
    pub quick: bool,
}

impl Filters {
    pub fn as_inline(self) -> Self {
        Self { mode: FilterMode::Inline, ..self }
    }

    pub fn is_inline(self) -> bool {
        self.mode == FilterMode::Inline
    }

    pub fn presentation(self) -> &'static str {
        match self.mode {
            FilterMode::Split | FilterMode::Popover => "popover",
            FilterMode::Inline => "inline",
            FilterMode::Drawer => "drawer",
        }
    }

    /// Mount at exactly one location. Do not clone controls or keep an
    /// inactive copy inside closed details.
    pub fn place(self, controls: Element) -> (Element, Element) {
        if self.unified() { (rsx! {}, controls) } else { (controls, rsx! {}) }
    }

    pub fn unified(self) -> bool {
        self.mode != FilterMode::Split
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct PageLayout {
    pub directory: DirectoryPlacement,
    pub filters: Filters,
    pub joined: bool,
    pub inline_search: bool,
    panel: DirectoryPanel,
}

impl PageLayout {
    pub fn placement(self) -> &'static str {
        match self.directory {
            DirectoryPlacement::Rail => "rail",
            DirectoryPlacement::Drawer => "drawer",
            DirectoryPlacement::Off => "off",
        }
    }

    pub fn directory_open(self) -> bool {
        self.panel.is_open(self.directory)
    }

    pub fn drawer_open(self) -> bool {
        self.directory == DirectoryPlacement::Drawer && self.directory_open()
    }

    pub fn collapsed(self) -> bool {
        self.panel.rail_collapsed()
    }

    pub fn set_open(&mut self, open: bool) {
        self.panel.set_open(self.directory, open);
        if self.directory == DirectoryPlacement::Rail {
            focus_directory_control(open);
        }
    }

    pub fn dismiss_top(&mut self, shell: super::AppShellState) -> bool {
        self.drawer_open()
            && ((self.joined && shell.escape_search(false, false, true)) || self.dismiss_drawer())
    }

    pub fn dismiss_drawer(&mut self) -> bool {
        self.panel.dismiss_drawer()
    }
}

fn focus_directory_control(open: bool) {
    let action = if open { "close-directory" } else { "open-directory" };
    let _ = document::eval(&format!(
        "requestAnimationFrame(() => document.querySelector('[data-action={action}]')?.focus({{preventScroll:true}}))"
    ));
}

// The shell can still be showing the startup placeholder when this hook runs.
// Bind the listener to the committed page, even when WebKit suspends animation frames.
pub(crate) fn use_page_layout() -> (Signal<PageLayout>, Callback<()>) {
    let layout = use_signal(PageLayout::default);
    let listener = super::use_listener_cleanup();
    let mounted = use_callback(move |()| {
        if listener.get().is_some() {
            return;
        }
        let bridge = document::eval(include_str!("page_layout.js"));
        listener.set(Some(bridge));
        spawn(observe_layout(layout, bridge));
    });
    (layout, mounted)
}

async fn observe_layout(mut layout: Signal<PageLayout>, mut bridge: document::Eval) {
    while let Ok((placement, filters, joined, inline_search)) =
        bridge.recv::<(String, Filters, bool, bool)>().await
    {
        let directory = match placement.as_str() {
            "drawer" => DirectoryPlacement::Drawer,
            "rail" => DirectoryPlacement::Rail,
            _ => DirectoryPlacement::Off,
        };
        let current = *layout.peek();
        let mut next = PageLayout { directory, filters, joined, inline_search, ..current };
        next.panel.adapt(directory);
        if next != current {
            layout.set(next);
        }
    }
}
