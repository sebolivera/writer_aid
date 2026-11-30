//! The editor's settings, as the JSON `WaEditor.mount` and `setConfig` take.

use serde::Serialize;
use wa_api::{EditorFont, EditorPrefs};

/// What the editor shows when the text is empty.
const PLACEHOLDER: &str = "Start writing…";

/// Theme, typeface, size and writing modes of the editor.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct EditorConfig {
    /// `light` or `dark`.
    pub theme: &'static str,
    /// `serif`, `sans` or `mono`.
    pub font: &'static str,
    /// Text size in CSS pixels.
    pub font_size: u8,
    /// Dim every paragraph but the current one.
    pub focus_mode: bool,
    /// Keep the current line in the middle.
    pub typewriter: bool,
    /// Smart quotes and dashes for English.
    pub typography: &'static str,
    /// Shown while the text is empty.
    pub placeholder: &'static str,
}

impl EditorConfig {
    /// The settings for these preferences, in dark or light colors.
    pub const fn new(prefs: &EditorPrefs, dark: bool) -> Self {
        Self {
            theme: if dark { "dark" } else { "light" },
            font: match prefs.font {
                EditorFont::Serif => "serif",
                EditorFont::Sans => "sans",
                EditorFont::Mono => "mono",
            },
            font_size: prefs.font_size,
            focus_mode: prefs.focus_mode,
            typewriter: prefs.typewriter,
            typography: "en",
            placeholder: PLACEHOLDER,
        }
    }

    /// Also dims while the screen's focus mode is on.
    #[must_use]
    pub const fn focused(mut self, focus: bool) -> Self {
        self.focus_mode = self.focus_mode || focus;
        self
    }

    /// The settings as JSON (`{}` in the impossible case that they do not serialize).
    pub fn json(&self) -> String {
        serde_json::to_string(self).unwrap_or_else(|_err| "{}".to_owned())
    }
}

#[cfg(test)]
mod tests {
    use wa_api::{EditorFont, EditorPrefs};

    use super::EditorConfig;

    #[test]
    fn json_uses_the_editor_names() {
        let prefs = EditorPrefs {
            font: EditorFont::Mono,
            font_size: 21,
            focus_mode: false,
            typewriter: true,
        };
        let json = EditorConfig::new(&prefs, true).focused(true).json();
        for part in [
            "\"theme\":\"dark\"",
            "\"font\":\"mono\"",
            "\"fontSize\":21",
            "\"focusMode\":true",
            "\"typewriter\":true",
            "\"typography\":\"en\"",
        ] {
            assert!(json.contains(part), "{part} in {json}");
        }
    }
}
