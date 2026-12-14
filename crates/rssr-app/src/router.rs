use dioxus::prelude::*;
use rssr_presentation::navigation::Destination;

use crate::pages::{
    entries_page::{EntriesPage, FeedEntriesPage, StartupPage},
    feeds_page::FeedsPage,
    reader_page::ReaderPage,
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
    #[route("/settings", SettingsPage)]
    SettingsPage {},
}

impl From<AppRoute> for Destination {
    fn from(route: AppRoute) -> Self {
        match route {
            AppRoute::StartupPage {} => Self::Startup,
            AppRoute::EntriesPage {} => Self::Entries,
            AppRoute::FeedsPage {} => Self::Feeds,
            AppRoute::FeedEntriesPage { feed_id } => Self::FeedEntries { feed_id },
            AppRoute::ReaderPage { entry_id } => Self::Reader { entry_id },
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
