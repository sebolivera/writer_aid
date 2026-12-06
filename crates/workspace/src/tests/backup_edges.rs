//! `import.files` on backups it must refuse or repair: manifests, cycles, duplicate templates.

use serde_json::{Value, json};
use wa_api::ApiError;
use wa_domain::{MANIFEST_FILE, PageId};

use super::{Ws, call, fresh, id_of, ok, pid};

fn backup(ws: &mut Ws, scope: &Value) -> Vec<(String, String)> {
    let files = ok(ws, "export.backup", json!({ "scope": scope }))["files"].clone();
    serde_json::from_value(files).unwrap()
}

fn import(
    ws: &mut Ws,
    files: &[(String, String)],
    parent: Option<PageId>,
) -> Result<Value, ApiError> {
    call(
        ws,
        "import.files",
        json!({"files": files, "parent": parent}),
    )
}

/// The import is refused whole, with a reason containing `words`.
fn refused(ws: &mut Ws, files: &[(String, String)], words: &str) {
    let before = ws.state.pages.clone();
    match import(ws, files, None) {
        Err(ApiError::Invalid(why)) => assert!(why.contains(words), "{why}"),
        other => panic!("expected a refusal with {words:?}, got {other:?}"),
    }
    assert_eq!(ws.state.pages, before, "nothing written");
}

#[test]
fn a_backup_without_a_sound_format_1_manifest_is_refused_whole() {
    let mut ws = fresh();
    let files = backup(&mut ws, &json!({"type": "vault"}));
    let without: Vec<(String, String)> = files
        .iter()
        .filter(|(path, _)| path != MANIFEST_FILE)
        .cloned()
        .collect();
    refused(&mut ws, &without, "no manifest");
    let with = |manifest: &str| {
        let mut given = without.clone();
        given.push((MANIFEST_FILE.to_owned(), manifest.to_owned()));
        given
    };
    refused(&mut ws, &with("{"), "damaged");
    refused(&mut ws, &with(r#"{"writer-aid-export": "one"}"#), "damaged");
    let newer = r#"{"writer-aid-export": 2, "scope": {"type": "kind", "kind": "x"}}"#;
    refused(&mut ws, &with(newer), "newer");
}

#[test]
fn a_parent_cycle_is_cut_and_lands_under_the_chosen_parent() {
    let mut ws = fresh();
    let book = pid(&ws, "My Book");
    let chapter = id_of(&ws, "Chapter 1");
    let scene = pid(&ws, "Scene 1").to_string();
    let mut files = backup(&mut ws, &json!({"type": "subtree", "root": chapter}));
    for (path, text) in &mut files {
        if path.ends_with("/01 Chapter 1.md") {
            *text = text.replacen("rank:", &format!("parent: \"{scene}\"\nrank:"), 1);
        }
    }
    let before = ws.state.pages.clone();
    let report = import(&mut ws, &files, Some(book)).unwrap();
    let copy = |title: &str| {
        let mut found = ws.state.pages.values();
        found
            .find(|page| page.meta.title == title && !before.contains_key(&page.id))
            .unwrap()
            .clone()
    };
    let (new_chapter, new_scene) = (copy("Chapter 1"), copy("Scene 1"));
    assert_eq!(
        new_chapter.meta.parent,
        Some(book),
        "cut, then under the parent"
    );
    assert_eq!(
        new_scene.meta.parent,
        Some(new_chapter.id),
        "the rest of the cycle hangs below"
    );
    assert_eq!(report["first"], json!(new_chapter.id), "answered first");
}

#[test]
fn of_two_templates_for_one_kind_the_first_file_wins() {
    let mut ws = fresh();
    let template = |id: &str| {
        format!(
            "---\ntitle: \"Ships\"\nkind: \"template\"\nid: \"{id}\"\nrank: \"V\"\n\
             writer-aid: {{\"template\":{{\"kind\":\"ship\",\"behavior\":\"bible\",\"fields\":[]}}}}\n---\n"
        )
    };
    let files = vec![
        (
            MANIFEST_FILE.to_owned(),
            r#"{"writer-aid-export": 1}"#.to_owned(),
        ),
        (
            "Templates/A.md".to_owned(),
            template("5vqjx7vrewekjck9pwgqgfykgc"),
        ),
        (
            "Templates/B.md".to_owned(),
            template("6vqjx7vrewekjck9pwgqgfykgc"),
        ),
    ];
    let report = import(&mut ws, &files, None).unwrap();
    assert_eq!(report["pages"], json!(1), "one template: {report}");
    assert_eq!(
        report["skipped"],
        json!([{"file": "Templates/B.md", "reason": "the backup has another template for this kind"}]),
        "the second is named"
    );
}
