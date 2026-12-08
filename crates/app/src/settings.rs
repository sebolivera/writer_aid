//! This device's preferences file, read with the defaults of this build.

use std::path::Path;

use wa_api::Settings;

use crate::files;

/// `settings.json`: missing means this build's defaults, unreadable means the safe defaults
/// (the privacy shield on), as `PrivacyShield.kt` decides.
pub(crate) fn load(path: &Path) -> Settings {
    match files::read_json::<Settings>(path) {
        Ok(Some(settings)) => clamped(settings),
        Ok(None) => build_default(),
        Err(err) => {
            log::warn!("settings unreadable, using defaults: {err}");
            Settings::default()
        },
    }
}

/// Auto-lock between 1 and 60 minutes, whatever the file says.
fn clamped(settings: Settings) -> Settings {
    Settings {
        auto_lock_minutes: settings.auto_lock_minutes.clamp(1, 60),
        ..settings
    }
}

/// A fresh install's settings: Android debug builds start without the privacy shield, so
/// screenshots work during development.
pub(crate) fn build_default() -> Settings {
    Settings {
        privacy_shield: !(cfg!(mobile) && cfg!(debug_assertions)),
        ..Settings::default()
    }
}

#[cfg(test)]
mod tests {
    use wa_api::Settings;

    use super::{build_default, load};

    #[test]
    fn missing_file_gives_the_build_default() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("settings.json");
        assert_eq!(load(&path), build_default(), "missing");
        assert!(
            build_default().privacy_shield,
            "desktop keeps the shield on"
        );
        wa_vault::fsx::write_atomic(&path, b"not json").unwrap();
        assert!(load(&path).privacy_shield, "unreadable turns the shield on");
    }

    #[test]
    fn auto_lock_is_clamped_when_read() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("settings.json");
        for (written, read) in [(0, 1), (30, 30), (9999, 60)] {
            let settings = Settings {
                auto_lock_minutes: written,
                ..Settings::default()
            };
            crate::files::write_json(&path, &settings).unwrap();
            assert_eq!(load(&path).auto_lock_minutes, read, "{written} minutes");
        }
    }

    #[test]
    fn a_file_without_french_typography_keeps_its_settings() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("settings.json");
        let old = br#"{"theme":"light","editor":{"font":"mono","font_size":24,"focus_mode":false,"typewriter":true},"auto_lock_minutes":5,"privacy_shield":true}"#;
        wa_vault::fsx::write_atomic(&path, old).unwrap();
        let settings = load(&path);
        assert_eq!(
            settings.editor.typography,
            wa_api::Typography::English,
            "off"
        );
        assert_eq!(settings.editor.font_size, 24, "the rest is kept");
        assert!(settings.editor.typewriter, "the rest is kept");
        assert_eq!(settings.auto_lock_minutes, 5, "the rest is kept");
    }

    #[test]
    fn a_file_without_the_lens_language_guesses_it() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("settings.json");
        let old = br#"{"theme":"dark","editor":{"font":"sans","font_size":20,"focus_mode":true,"typewriter":false,"typography":"french"},"auto_lock_minutes":10,"privacy_shield":false}"#;
        wa_vault::fsx::write_atomic(&path, old).unwrap();
        let settings = load(&path);
        assert_eq!(
            settings.editor.lens_language,
            wa_api::LensLanguage::Auto,
            "guessed per page"
        );
        assert_eq!(
            settings.editor.typography,
            wa_api::Typography::French,
            "the rest is kept"
        );
        assert_eq!(settings.auto_lock_minutes, 10, "the rest is kept");
    }
}
