//! Flags read once from the address bar: `?theme=light|dark` (for screenshots), and the
//! demo's `?locked`, `?novault` and `?join=`. Both `?a&b=c` and the sloppy `?a?b=c` are accepted.

use wa_api::Theme;

/// The `key=value` pairs of a query string; a bare key has an empty value.
pub fn pairs(search: &str) -> impl Iterator<Item = (&str, &str)> {
    search
        .split(['?', '&'])
        .filter(|pair| !pair.is_empty())
        .map(|pair| pair.split_once('=').unwrap_or((pair, "")))
}

/// The theme a query string forces, if any.
pub fn theme(search: &str) -> Option<Theme> {
    pairs(search)
        .filter(|(key, _value)| *key == "theme")
        .find_map(|(_key, value)| match value {
            "light" => Some(Theme::Light),
            "dark" => Some(Theme::Dark),
            "system" => Some(Theme::System),
            _ => None,
        })
}

/// The query string of the page that started the app.
pub fn search() -> String {
    web_sys::window()
        .and_then(|window| window.location().search().ok())
        .unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use wa_api::Theme;

    use super::{pairs, theme};

    #[test]
    fn both_query_forms_parse() {
        let tidy: Vec<_> = pairs("?locked&theme=dark").collect();
        let sloppy: Vec<_> = pairs("?locked?theme=dark").collect();
        assert_eq!(tidy, [("locked", ""), ("theme", "dark")], "tidy");
        assert_eq!(sloppy, tidy, "sloppy");
    }

    #[test]
    fn theme_is_read_or_ignored() {
        assert_eq!(theme("?theme=light"), Some(Theme::Light), "light");
        assert_eq!(
            theme("?locked?theme=dark"),
            Some(Theme::Dark),
            "after a flag"
        );
        assert_eq!(theme("?theme=purple"), None, "unknown");
        assert_eq!(theme(""), None, "none");
    }
}
