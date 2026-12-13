//! Per-device preferences. Handled by the app shell; never synced.

use serde::{Deserialize, Serialize};

use crate::Call;

/// Color theme.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Theme {
    /// Follow the system.
    #[default]
    System,
    /// Always light.
    Light,
    /// Always dark.
    Dark,
}

/// Typeface of the editor.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum EditorFont {
    /// Literata, a book face.
    #[default]
    Serif,
    /// Atkinson Hyperlegible Next.
    Sans,
    /// Atkinson Hyperlegible Mono.
    Mono,
}

/// Typographic conventions applied while typing.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Typography {
    /// Curly quotes, em dashes and ellipses.
    #[default]
    English,
    /// Also guillemets, and no-break spaces before `; : ! ?`.
    French,
}

/// Which language's word lists the edit lens uses.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LensLanguage {
    /// Guessed for each page from its common words.
    #[default]
    Auto,
    /// Always English.
    English,
    /// Always French.
    French,
}

/// How the editor looks and behaves.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct EditorPrefs {
    /// Editor typeface.
    pub font: EditorFont,
    /// Editor text size in CSS pixels.
    pub font_size: u8,
    /// Dim every paragraph except the current one.
    pub focus_mode: bool,
    /// Keep the current line in the middle of the screen.
    pub typewriter: bool,
    /// Typographic conventions while typing. Missing in files written before 0.4: English.
    #[serde(default)]
    pub typography: Typography,
    /// Edit lens word lists. Missing in files written before 0.4: guessed per page.
    #[serde(default)]
    pub lens_language: LensLanguage,
    /// Reading marks on the editor's text. Missing in files written before 0.5: shown.
    #[serde(default)]
    pub marks: MarksInEditor,
}

/// Whether the editor highlights reading marks.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MarksInEditor {
    /// Highlighted on the text.
    #[default]
    Shown,
    /// Not shown.
    Hidden,
}

impl Default for EditorPrefs {
    fn default() -> Self {
        Self {
            font: EditorFont::Serif,
            font_size: 19,
            focus_mode: false,
            typewriter: false,
            typography: Typography::English,
            lens_language: LensLanguage::Auto,
            marks: MarksInEditor::Shown,
        }
    }
}

/// Pane sizes of wide windows, in CSS pixels. The UI keeps them within its own limits.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct LayoutPrefs {
    /// Width of the page list (binder or wiki).
    pub list_width: u16,
    /// Width of the Details panel when unfolded.
    pub details_width: u16,
    /// The Details panel is folded to a thin strip.
    pub details_folded: bool,
}

impl Default for LayoutPrefs {
    fn default() -> Self {
        Self {
            list_width: 320,
            details_width: 300,
            details_folded: false,
        }
    }
}

/// Preferences of this device.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Settings {
    /// Color theme.
    pub theme: Theme,
    /// Editor look and behavior.
    pub editor: EditorPrefs,
    /// Minutes of inactivity before locking, 1 to 60.
    pub auto_lock_minutes: u16,
    /// Android: hide content from screenshots, recent apps and on-screen assistants.
    pub privacy_shield: bool,
    /// Lock after 30 seconds without use and as soon as the app leaves the screen, instead
    /// of `auto_lock_minutes` and a minute in the background. Missing before 0.5: off.
    #[serde(default)]
    pub quick_lock: bool,
    /// Pane sizes and the folded Details panel. Missing in files written before 0.5.
    #[serde(default)]
    pub layout: LayoutPrefs,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            theme: Theme::System,
            editor: EditorPrefs::default(),
            auto_lock_minutes: 10,
            privacy_shield: true,
            quick_lock: false,
            layout: LayoutPrefs::default(),
        }
    }
}

/// Asks for this device's settings.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct GetSettings;

impl Call for GetSettings {
    const NAME: &'static str = "settings.get";
    type Reply = Settings;
}

/// Replaces this device's settings.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SetSettings {
    /// New settings.
    pub settings: Settings,
}

impl Call for SetSettings {
    const NAME: &'static str = "settings.set";
    type Reply = ();
}

#[cfg(test)]
mod tests {
    use super::{EditorPrefs, LayoutPrefs, LensLanguage, MarksInEditor, Settings, Typography};

    #[test]
    fn french_typography_round_trips() {
        let mut settings = Settings::default();
        settings.editor.typography = Typography::French;
        let json = serde_json::to_string(&settings).unwrap();
        assert!(json.contains("\"typography\":\"french\""), "{json}");
        assert_eq!(serde_json::from_str::<Settings>(&json).unwrap(), settings);
    }

    #[test]
    fn a_file_from_before_french_typography_still_loads() {
        let old = r#"{"theme":"dark","editor":{"font":"sans","font_size":22,"focus_mode":true,
            "typewriter":false},"auto_lock_minutes":15,"privacy_shield":false}"#;
        let settings: Settings = serde_json::from_str(old).unwrap();
        assert_eq!(settings.editor.typography, Typography::English, "off");
        assert_eq!(settings.editor.font_size, 22);
        assert_eq!(settings.auto_lock_minutes, 15);
        assert_eq!(EditorPrefs::default().typography, Typography::English);
    }

    #[test]
    fn lens_language_round_trips_and_defaults_to_auto() {
        let mut settings = Settings::default();
        assert_eq!(settings.editor.lens_language, LensLanguage::Auto);
        settings.editor.lens_language = LensLanguage::French;
        let json = serde_json::to_string(&settings).unwrap();
        assert!(json.contains("\"lens_language\":\"french\""), "{json}");
        assert_eq!(serde_json::from_str::<Settings>(&json).unwrap(), settings);
        let old = r#"{"theme":"light","editor":{"font":"serif","font_size":19,"focus_mode":false,
            "typewriter":true,"typography":"french"},"auto_lock_minutes":5,"privacy_shield":true}"#;
        let loaded: Settings = serde_json::from_str(old).unwrap();
        assert_eq!(loaded.editor.lens_language, LensLanguage::Auto, "guessed");
        assert_eq!(
            loaded.editor.typography,
            Typography::French,
            "the rest is kept"
        );
    }

    #[test]
    fn layout_round_trips_and_defaults_when_missing() {
        let settings = Settings {
            layout: LayoutPrefs {
                list_width: 280,
                details_width: 360,
                details_folded: true,
            },
            ..Settings::default()
        };
        let json = serde_json::to_string(&settings).unwrap();
        assert_eq!(serde_json::from_str::<Settings>(&json).unwrap(), settings);
        let old = r#"{"theme":"light","editor":{"font":"serif","font_size":19,"focus_mode":false,
            "typewriter":false},"auto_lock_minutes":5,"privacy_shield":true}"#;
        let loaded: Settings = serde_json::from_str(old).unwrap();
        assert_eq!(loaded.layout, LayoutPrefs::default(), "older file");
        assert_eq!(loaded.editor.marks, MarksInEditor::Shown, "marks shown");
        let partial: LayoutPrefs = serde_json::from_str(r#"{"details_folded":true}"#).unwrap();
        assert_eq!(partial.list_width, 320, "missing keys keep their defaults");
    }
}
