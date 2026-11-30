//! Icons from the Material Symbols sprite that Trunk copies from `assets/icons.svg`.

use leptos::prelude::{
    ClassAttribute, CustomAttribute, ElementChild, IntoView, TextProp, component, view,
};

/// Where the sprite is served.
pub const SPRITE: &str = "/assets/icons.svg";

/// A decorative icon, hidden from screen readers: name the control around it instead.
#[component]
pub fn Icon(
    /// Symbol name without the `i-` prefix, such as `search`; it must exist in the sprite.
    #[prop(into)]
    name: TextProp,
    /// Extra classes, such as `wa-list-item__twisty`.
    #[prop(optional)]
    class: &'static str,
) -> impl IntoView {
    view! {
        <svg class=super::join("wa-icon", class) aria-hidden="true" focusable="false">
            <use href=move || format!("{SPRITE}#i-{}", name.get())></use>
        </svg>
    }
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    /// Icon names written as literals after `icon="`, `icon: "` or `Icon name="`.
    fn literal_names(source: &str) -> Vec<String> {
        let mut names = Vec::new();
        for marker in ["icon=\"", "icon: \"", "Icon name=\"", "icon=Some(\""] {
            for (start, _) in source.match_indices(marker) {
                let rest = source.get(start + marker.len()..).unwrap_or_default();
                let name: String = rest.chars().take_while(|c| *c != '"').collect();
                if name
                    .chars()
                    .all(|c| c.is_ascii_lowercase() || c == '_' || c.is_ascii_digit())
                {
                    names.push(name);
                }
            }
        }
        names
    }

    fn sources(dir: &Path, found: &mut Vec<String>) {
        for entry in std::fs::read_dir(dir).unwrap().flatten() {
            let path = entry.path();
            if path.is_dir() {
                sources(&path, found);
            } else if path.extension().is_some_and(|ext| ext == "rs") {
                found.push(std::fs::read_to_string(&path).unwrap());
            }
        }
    }

    #[test]
    fn every_literal_icon_is_in_the_sprite() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR"));
        let sprite = std::fs::read_to_string(root.join("assets/icons.svg")).unwrap();
        let mut files = Vec::new();
        sources(&root.join("src"), &mut files);
        let names: Vec<String> = files.iter().flat_map(|file| literal_names(file)).collect();
        assert!(names.len() > 20, "the scan finds the icons in use");
        for name in names {
            assert!(
                sprite.contains(&format!("id=\"i-{name}\"")),
                "icon `{name}` is not in the sprite"
            );
        }
    }
}
