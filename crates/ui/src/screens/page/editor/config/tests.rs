//! The editor's JSON: names, defaults and the hat layer.

use wa_api::{
    EditorFont, EditorPrefs, Hat, LensLanguage, MarksInEditor, Markup, Spelling, Typography,
};

use super::{Draft, EditorConfig};

#[test]
fn json_uses_the_editor_names() {
    let prefs = EditorPrefs {
        font: EditorFont::Mono,
        font_size: 21,
        focus_mode: false,
        typewriter: true,
        typography: Typography::English,
        lens_language: LensLanguage::Auto,
        markup: Markup::Shown,
        spelling: Spelling::Both,
        marks: MarksInEditor::Hidden,
        hat: Hat::Edit,
    };
    let json = EditorConfig::new(&prefs, true)
        .focused(true)
        .spelled(vec!["Iris".to_owned()])
        .json();
    for part in [
        "\"theme\":\"dark\"",
        "\"font\":\"mono\"",
        "\"fontSize\":21",
        "\"focusMode\":true",
        "\"typewriter\":true",
        "\"typography\":\"en\"",
        "\"rendered\":false",
        "\"spelling\":\"both\"",
        "\"spellWords\":[\"Iris\"]",
        "\"marks\":false",
    ] {
        assert!(json.contains(part), "{part} in {json}");
    }
}

#[test]
fn french_typography_is_fr() {
    let prefs = EditorPrefs {
        typography: Typography::French,
        ..EditorPrefs::default()
    };
    let json = EditorConfig::new(&prefs, false).json();
    assert!(json.contains("\"typography\":\"fr\""), "{json}");
}

#[test]
fn lens_is_off_until_toggled() {
    let prefs = EditorPrefs {
        lens_language: LensLanguage::French,
        ..EditorPrefs::default()
    };
    let off = EditorConfig::new(&prefs, false).json();
    assert!(off.contains("\"lens\":false"), "{off}");
    assert!(off.contains("\"lensLanguage\":\"fr\""), "{off}");
    let on = EditorConfig::new(&prefs, false).lensed(true).json();
    assert!(on.contains("\"lens\":true"), "{on}");
}

#[test]
fn draft_is_a_layer_over_the_settings() {
    let prefs = EditorPrefs {
        spelling: Spelling::French,
        ..EditorPrefs::default()
    };
    let edit = EditorConfig::new(&prefs, false).lensed(true);
    let draft = edit.clone().hatted(Hat::Draft);
    assert!(draft.json().contains("\"draft\":true"), "{}", draft.json());
    assert_eq!(
        EditorConfig {
            draft: Draft::Off,
            ..draft.clone()
        },
        edit,
        "lens, spelling and marks kept"
    );
    assert_eq!(draft.hatted(Hat::Edit), edit, "Edit restores them exactly");
    assert!(edit.json().contains("\"draft\":false"), "{}", edit.json());
}
