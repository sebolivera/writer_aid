//! Tests of `cargo xtask bump`.

use super::bump::{cut_changelog, parse_version, set_cargo, set_tauri};

#[test]
fn only_plain_versions_are_accepted() {
    assert_eq!(parse_version("0.10.2"), Some([0, 10, 2]), "plain");
    for bad in [
        "v1.0.0",
        "1.0",
        "1.0.0.0",
        "1.0.0-rc1",
        "01.0.0",
        "1..0",
        "",
    ] {
        assert_eq!(parse_version(bad), None, "{bad}");
    }
    assert!(
        parse_version("0.10.0") > parse_version("0.9.9"),
        "numeric order"
    );
}

#[test]
fn the_workspace_version_is_replaced_and_nothing_else() {
    let text = "[package]\nversion = \"9.9.9\"\n[workspace.package]\nedition = \"2024\"\n\
                version = \"0.1.0\"\n[dependencies]\nserde = { version = \"1\" }\n";
    let (current, out) = set_cargo(text, "0.2.0").unwrap();
    assert_eq!(current, "0.1.0", "read");
    assert_eq!(
        out,
        text.replace("version = \"0.1.0\"", "version = \"0.2.0\""),
        "written"
    );
    assert_eq!(
        set_cargo("[package]\nversion = \"1.0.0\"\n", "2.0.0"),
        None,
        "no workspace"
    );
}

#[test]
fn tauri_must_hold_exactly_the_same_version() {
    let text = "{\n  \"version\": \"0.1.0\",\n  \"x\": 1\n}\n";
    assert_eq!(
        set_tauri(text, "0.1.0", "0.2.0").unwrap(),
        text.replace("0.1.0", "0.2.0"),
        "replaced"
    );
    assert_eq!(set_tauri(text, "0.0.9", "0.2.0"), None, "out of step");
}

#[test]
fn the_changelog_section_is_cut_only_with_entries() {
    let text = "# Changelog\n\n## Unreleased\n\n### Added\n\n- Import.\n\n## 0.1.0 — 2026-12-06\n\n- First.\n";
    let out = cut_changelog(text, "0.2.0", "2026-12-20").unwrap();
    assert_eq!(
        out,
        "# Changelog\n\n## Unreleased\n\n## 0.2.0 — 2026-12-20\n\n### Added\n\n- Import.\n\n\
         ## 0.1.0 — 2026-12-06\n\n- First.\n",
        "moved"
    );
    let empty = "# Changelog\n\n## Unreleased\n\n## 0.1.0 — 2026-12-06\n\n- First.\n";
    assert_eq!(
        cut_changelog(empty, "0.2.0", "2026-12-20"),
        None,
        "nothing to release"
    );
}
