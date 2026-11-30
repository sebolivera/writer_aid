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
}

impl Default for EditorPrefs {
    fn default() -> Self {
        Self {
            font: EditorFont::Serif,
            font_size: 19,
            focus_mode: false,
            typewriter: false,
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
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            theme: Theme::System,
            editor: EditorPrefs::default(),
            auto_lock_minutes: 10,
            privacy_shield: true,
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
