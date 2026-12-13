use wa_api::LayoutPrefs;

use super::{Edge, style};

#[test]
fn widths_stay_within_limits() {
    let wild = LayoutPrefs {
        list_width: 5,
        details_width: 9000,
        details_folded: false,
    };
    assert_eq!(Edge::List.width(wild), 240, "too narrow");
    assert_eq!(Edge::Details.width(wild), 520, "too wide");
    assert_eq!(
        style(LayoutPrefs::default()),
        "--wa-list-width:320px;--wa-details-width:300px"
    );
}

#[test]
fn dragging_right_widens_the_list_and_narrows_the_details() {
    assert_eq!(Edge::List.dragged(320, 40), 360);
    assert_eq!(Edge::Details.dragged(300, 40), 260);
    assert_eq!(Edge::Details.dragged(300, -1000), 520, "clamped");
}

#[test]
fn keys_resize_and_reset() {
    assert_eq!(Edge::List.keyed(320, "ArrowRight", false), Some(336));
    assert_eq!(Edge::List.keyed(320, "ArrowLeft", true), Some(256));
    assert_eq!(Edge::Details.keyed(300, "ArrowLeft", false), Some(316));
    assert_eq!(Edge::Details.keyed(400, "Home", false), Some(260));
    assert_eq!(Edge::List.keyed(250, "End", false), Some(480));
    assert_eq!(Edge::List.keyed(250, "Enter", false), Some(320), "reset");
    assert_eq!(Edge::List.keyed(250, "a", false), None);
}

#[test]
fn defaults_match_the_reset_widths() {
    let layout = LayoutPrefs::default();
    assert_eq!(layout.list_width, Edge::List.limits().reset);
    assert_eq!(layout.details_width, Edge::Details.limits().reset);
}
