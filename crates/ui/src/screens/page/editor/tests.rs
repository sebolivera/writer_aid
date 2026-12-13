//! Reading the editor's events.

use super::EditorEvent;

#[test]
fn events_parse() {
    let parse = |kind: &str, data: &str| EditorEvent::parse(kind, data.to_owned());
    assert_eq!(
        parse("change", "Hi"),
        Some(EditorEvent::Change("Hi".to_owned())),
        "change"
    );
    assert_eq!(
        parse("cursor", "42"),
        Some(EditorEvent::Cursor(42)),
        "cursor"
    );
    assert_eq!(parse("cursor", "-1"), None, "negative offset");
    assert_eq!(
        parse("open-link", "abc"),
        Some(EditorEvent::OpenLink("abc".to_owned())),
        "open"
    );
    assert_eq!(
        parse("open-url", "https://example.org"),
        Some(EditorEvent::OpenUrl("https://example.org".to_owned())),
        "web link"
    );
    assert_eq!(
        parse("add-word", "Iris"),
        Some(EditorEvent::AddWord("Iris".to_owned())),
        "dictionary"
    );
    assert_eq!(
        parse("peek", "p1"),
        Some(EditorEvent::Peek("p1".to_owned())),
        "peek"
    );
    assert_eq!(parse("blink", ""), None, "unknown");
}
