//! Material 3 building blocks in the Ink theme, one per file.
//!
//! They use the `wa-*` classes of `style/`. Events and extra attributes go on where a
//! component is used:
//! `<Button on:click=move |_| save() attr:disabled=busy>"Save"</Button>`.

pub mod bottom_sheet;
pub mod button;
pub mod card;
pub mod chip;
pub mod dialog;
pub mod empty_state;
pub mod fab;
pub mod icon;
pub mod icon_button;
pub mod list_item;
pub mod menu;
pub mod nav_bar;
pub mod nav_rail;
pub mod segmented;
pub mod snackbar;
pub mod status_dot;
pub mod switch;
pub mod sync_chip;
pub mod text_field;
pub mod top_bar;

use core::sync::atomic::{AtomicU32, Ordering};

pub use bottom_sheet::BottomSheet;
pub use button::{Button, ButtonStyle};
pub use card::{Card, CardStyle};
pub use chip::{Chip, ChipStyle};
pub use dialog::Dialog;
pub use empty_state::EmptyState;
pub use fab::{Fab, FabStyle};
pub use icon::Icon;
pub use icon_button::{IconButton, IconButtonStyle};
pub use list_item::ListItem;
pub use menu::{Menu, MenuItem};
pub use nav_bar::{NavBar, NavItem};
pub use nav_rail::NavRail;
pub use segmented::Segmented;
pub use snackbar::Snackbars;
pub use status_dot::{StatusDot, status_name};
pub use switch::Switch;
pub use sync_chip::{SyncChip, last_synced};
pub use text_field::{FieldKind, TextField};
pub use top_bar::TopBar;

/// Counter behind [`next_id`].
static NEXT_ID: AtomicU32 = AtomicU32::new(1);

/// A document-unique id such as `wa-field-7`, for `aria-labelledby` and friends.
pub fn next_id(prefix: &str) -> String {
    let number = NEXT_ID.fetch_add(1, Ordering::Relaxed);
    format!("wa-{prefix}-{number}")
}

/// `base` plus optional extra classes.
pub fn join(base: &str, extra: &str) -> String {
    if extra.is_empty() {
        base.to_owned()
    } else {
        format!("{base} {extra}")
    }
}

/// An ARIA boolean value.
pub const fn aria_bool(value: bool) -> &'static str {
    if value { "true" } else { "false" }
}

#[cfg(test)]
mod tests {
    use super::{join, next_id};

    #[test]
    fn classes_join_without_stray_spaces() {
        assert_eq!(join("wa-btn", ""), "wa-btn", "no extra");
        assert_eq!(join("wa-btn", "x y"), "wa-btn x y", "extra");
    }

    #[test]
    fn ids_never_repeat() {
        assert_ne!(next_id("a"), next_id("a"), "fresh each time");
    }
}
