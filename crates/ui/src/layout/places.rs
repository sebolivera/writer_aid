//! Where the address points, and the navigation destinations.

/// Which screen the address shows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Place {
    /// `/`.
    Desk,
    /// `/binder`.
    Binder,
    /// `/wiki`.
    Wiki,
    /// `/relationships`, reached from the wiki.
    Relationships,
    /// `/page/:id`.
    Page,
    /// `/search`.
    Search,
    /// `/inbox`.
    Inbox,
    /// `/capture`.
    Capture,
    /// `/settings`.
    Settings,
    /// Anything else, such as `/gallery`.
    Other,
}

impl Place {
    /// The place of a path such as `/binder`.
    pub fn of(path: &str) -> Self {
        match path.trim_end_matches('/') {
            "" => Self::Desk,
            "/binder" => Self::Binder,
            "/wiki" => Self::Wiki,
            "/relationships" => Self::Relationships,
            "/search" => Self::Search,
            "/inbox" => Self::Inbox,
            "/capture" => Self::Capture,
            settings if settings == "/settings" || settings.starts_with("/settings/") => {
                Self::Settings
            },
            page if page.starts_with("/page/") => Self::Page,
            _ => Self::Other,
        }
    }

    /// Compact windows show the main pane here, not the list pane.
    pub const fn is_detail(self) -> bool {
        !matches!(self, Self::Binder | Self::Wiki)
    }

    /// Compact windows show the Capture button here.
    pub const fn has_fab(self) -> bool {
        matches!(self, Self::Desk | Self::Binder)
    }
}

/// A navigation destination.
#[derive(Clone, Copy, Debug)]
pub struct Destination {
    /// The place it leads to.
    pub place: Place,
    /// Its address.
    pub href: &'static str,
    /// Icon name.
    pub icon: &'static str,
    /// Its name.
    pub label: &'static str,
}

const fn to(
    place: Place,
    href: &'static str,
    icon: &'static str,
    label: &'static str,
) -> Destination {
    Destination {
        place,
        href,
        icon,
        label,
    }
}

/// The desk.
const DESK: Destination = to(Place::Desk, "/", "dashboard_customize", "Desk");
/// The manuscript tree.
const BINDER: Destination = to(Place::Binder, "/binder", "menu_book", "Binder");
/// The story bible.
const WIKI: Destination = to(Place::Wiki, "/wiki", "auto_stories", "Wiki");
/// Search.
const SEARCH: Destination = to(Place::Search, "/search", "search", "Search");
/// The inbox.
const INBOX: Destination = to(Place::Inbox, "/inbox", "inbox", "Inbox");

/// The bottom navigation bar (compact windows).
pub const BAR: [Destination; 4] = [DESK, BINDER, WIKI, SEARCH];
/// The navigation rail (medium and expanded windows).
pub const RAIL: [Destination; 5] = [DESK, BINDER, WIKI, SEARCH, INBOX];

#[cfg(test)]
mod tests {
    use super::Place;

    #[test]
    fn paths_map_to_places() {
        let cases = [
            ("/", Place::Desk),
            ("", Place::Desk),
            ("/binder", Place::Binder),
            ("/binder/", Place::Binder),
            ("/page/3k9x", Place::Page),
            ("/relationships", Place::Relationships),
            ("/settings", Place::Settings),
            ("/settings/licenses", Place::Settings),
            ("/pages", Place::Other),
        ];
        for (path, place) in cases {
            assert_eq!(Place::of(path), place, "{path}");
        }
    }

    #[test]
    fn lists_show_on_phones_only_for_binder_and_wiki() {
        assert!(!Place::Binder.is_detail(), "binder list");
        assert!(Place::Page.is_detail(), "page detail");
        assert!(
            Place::Relationships.is_detail(),
            "the relationships list is a detail"
        );
        assert!(Place::Desk.has_fab() && !Place::Page.has_fab(), "fab");
    }
}
