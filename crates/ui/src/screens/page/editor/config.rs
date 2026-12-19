//! The editor's settings, as the JSON `WaEditor.mount` and `setConfig` take.

use serde::Serialize;
use wa_api::{
    EditorFont, EditorPrefs, Hat, LensLanguage, MarksInEditor, Markup, Spelling, Typography,
};

/// What the editor shows when the text is empty.
const PLACEHOLDER: &str = "Start writing…";

/// Whether the edit lens shows; sent as a JSON boolean.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(into = "bool")]
pub enum Lens {
    /// Hidden.
    Off,
    /// Shown.
    On,
}

impl From<Lens> for bool {
    fn from(lens: Lens) -> Self {
        lens == Lens::On
    }
}

/// Whether rendered Markdown is on; sent as a JSON boolean.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(into = "bool")]
pub enum Rendered {
    /// Markup always shows.
    Off,
    /// Markup hides except on the lines being edited.
    On,
}

impl From<Rendered> for bool {
    fn from(rendered: Rendered) -> Self {
        rendered == Rendered::On
    }
}

/// Whether reading marks show on the text; sent as a JSON boolean.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(into = "bool")]
pub enum Marks {
    /// Hidden.
    Hidden,
    /// Shown.
    Shown,
}

impl From<Marks> for bool {
    fn from(marks: Marks) -> Self {
        marks == Marks::Shown
    }
}

/// Whether the Draft hat is on; sent as a JSON boolean.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(into = "bool")]
pub enum Draft {
    /// Edit hat: the aids show as set.
    Off,
    /// Draft hat: the editor hides them.
    On,
}

impl From<Draft> for bool {
    fn from(draft: Draft) -> Self {
        draft == Draft::On
    }
}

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
    /// Smart typography: `en` (curly quotes, dashes) or `fr` (also guillemets and no-break
    /// spaces before `; : ! ?`).
    pub typography: &'static str,
    /// Edit lens: repeated words, filter words, sentence lengths.
    pub lens: Lens,
    /// Edit lens word lists: `auto`, `en` or `fr`.
    pub lens_language: &'static str,
    /// Rendered Markdown: markup hidden except on the lines being edited.
    pub rendered: Rendered,
    /// Spelling dictionaries: `off`, `en`, `fr` or `both`.
    pub spelling: &'static str,
    /// Words added to the spelling dictionary (kept in the vault).
    pub spell_words: Vec<String>,
    /// Reading marks highlighted on the text.
    pub marks: Marks,
    /// Draft hat: the editor hides the lens, spelling, marks and cards, keeping these settings.
    pub draft: Draft,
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
            typography: match prefs.typography {
                Typography::English => "en",
                Typography::French => "fr",
            },
            lens: Lens::Off,
            lens_language: match prefs.lens_language {
                LensLanguage::Auto => "auto",
                LensLanguage::English => "en",
                LensLanguage::French => "fr",
            },
            rendered: match prefs.markup {
                Markup::Rendered => Rendered::On,
                Markup::Shown => Rendered::Off,
            },
            spelling: match prefs.spelling {
                Spelling::Off => "off",
                Spelling::English => "en",
                Spelling::French => "fr",
                Spelling::Both => "both",
            },
            spell_words: Vec::new(),
            marks: match prefs.marks {
                MarksInEditor::Shown => Marks::Shown,
                MarksInEditor::Hidden => Marks::Hidden,
            },
            draft: Draft::Off,
            placeholder: PLACEHOLDER,
        }
    }

    /// Checks spelling with these added words too.
    #[must_use]
    pub fn spelled(mut self, words: Vec<String>) -> Self {
        self.spell_words = words;
        self
    }

    /// Also dims while the screen's focus mode is on.
    #[must_use]
    pub const fn focused(mut self, focus: bool) -> Self {
        self.focus_mode = self.focus_mode || focus;
        self
    }

    /// Shows the edit lens while the screen's toggle is on.
    #[must_use]
    pub const fn lensed(mut self, lens: bool) -> Self {
        self.lens = if lens { Lens::On } else { Lens::Off };
        self
    }

    /// Worn under `hat`: Draft is a layer over the other settings, which stay as they are.
    #[must_use]
    pub const fn hatted(mut self, hat: Hat) -> Self {
        self.draft = match hat {
            Hat::Draft => Draft::On,
            Hat::Edit => Draft::Off,
        };
        self
    }

    /// The settings as JSON (`{}` in the impossible case that they do not serialize).
    pub fn json(&self) -> String {
        serde_json::to_string(self).unwrap_or_else(|_err| "{}".to_owned())
    }
}

#[cfg(test)]
mod tests;
