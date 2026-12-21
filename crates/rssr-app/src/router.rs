use dioxus::prelude::*;
use rssr_presentation::navigation::Destination;

use crate::pages::{
    entries_page::{EntriesPage, FeedEntriesPage, StartupPage},
    feeds_page::FeedsPage,
    reader_page::{ReaderPage, ScopedReaderPage},
    settings_page::SettingsPage,
};

#[derive(Debug, Clone, Routable, PartialEq)]
#[allow(clippy::enum_variant_names)]
pub enum AppRoute {
    #[route("/", StartupPage)]
    StartupPage {},
    #[route("/entries", EntriesPage)]
    EntriesPage {},
    #[route("/feeds", FeedsPage)]
    FeedsPage {},
    #[route("/feeds/:feed_id/entries", FeedEntriesPage)]
    FeedEntriesPage { feed_id: i64 },
    #[route("/entries/:entry_id", ReaderPage)]
    ReaderPage { entry_id: i64 },
    #[route("/entries/:entry_id/from/:sources", ScopedReaderPage)]
    ScopedReaderPage { entry_id: i64, sources: ReaderSources },
    #[route("/settings", SettingsPage)]
    SettingsPage {},
}

/// One shared set per list render. Links and history retain the selection
/// independently of subsequent preference edits, including in another tab.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReaderSources(pub std::sync::Arc<[i64]>);

impl std::fmt::Display for ReaderSources {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        if self.0.is_empty() {
            return f.write_str("none");
        }
        for (index, id) in self.0.iter().enumerate() {
            if index > 0 {
                f.write_str(".")?;
            }
            write!(f, "{id}")?;
        }
        Ok(())
    }
}

impl std::str::FromStr for ReaderSources {
    type Err = &'static str;
    fn from_str(value: &str) -> Result<Self, Self::Err> {
        if value == "none" {
            return Ok(Self(Default::default()));
        }
        value
            .split('.')
            .map(|s| s.parse::<i64>().ok().filter(|id| *id > 0).ok_or("invalid feed id"))
            .collect::<Result<Vec<_>, _>>()
            .map(|ids| Self(ids.into()))
    }
}

impl AppRoute {
    pub(crate) fn reader(entry_id: i64, sources: Option<ReaderSources>) -> Self {
        match sources {
            Some(sources) => Self::ScopedReaderPage { entry_id, sources },
            None => Self::ReaderPage { entry_id },
        }
    }
}

impl From<AppRoute> for Destination {
    fn from(route: AppRoute) -> Self {
        match route {
            AppRoute::StartupPage {} => Self::Startup,
            AppRoute::EntriesPage {} => Self::Entries,
            AppRoute::FeedsPage {} => Self::Feeds,
            AppRoute::FeedEntriesPage { feed_id } => Self::FeedEntries { feed_id },
            AppRoute::ReaderPage { entry_id } | AppRoute::ScopedReaderPage { entry_id, .. } => {
                Self::Reader { entry_id }
            }
            AppRoute::SettingsPage {} => Self::Settings,
        }
    }
}

impl From<Destination> for AppRoute {
    fn from(destination: Destination) -> Self {
        match destination {
            Destination::Startup => Self::StartupPage {},
            Destination::Entries => Self::EntriesPage {},
            Destination::Feeds => Self::FeedsPage {},
            Destination::FeedEntries { feed_id } => Self::FeedEntriesPage { feed_id },
            Destination::Reader { entry_id } => Self::ReaderPage { entry_id },
            Destination::Settings => Self::SettingsPage {},
        }
    }
}

#[component]
pub fn RoutableApp() -> Element {
    rsx! {
        Router::<AppRoute> {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reader_scope_survives_route_roundtrip_and_does_not_change_global_links() {
        for ids in [vec![7], vec![8, 3], vec![]] {
            let route = AppRoute::reader(12, Some(ReaderSources(ids.into())));
            assert_eq!(route.to_string().parse::<AppRoute>().unwrap(), route);
        }
        assert_eq!(AppRoute::reader(12, None).to_string(), "/entries/12");
        for bad in ["", "2..3", "-1", "2.0", "all"] {
            assert!(bad.parse::<ReaderSources>().is_err());
        }
    }

    #[test]
    fn all_destinations_round_trip_through_the_existing_paths() {
        use Destination::*;
        for (path, destination) in [
            ("/", Startup),
            ("/entries", Entries),
            ("/feeds", Feeds),
            ("/feeds/7/entries", FeedEntries { feed_id: 7 }),
            ("/entries/9223372036854775807", Reader { entry_id: i64::MAX }),
            ("/settings", Settings),
        ] {
            let route = path.parse::<AppRoute>().expect("existing route");
            assert_eq!(Destination::from(route), destination);
            assert_eq!(AppRoute::from(destination).to_string(), path);
        }
    }
}
