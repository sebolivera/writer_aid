//! `import.from_folder`: an export folder read back into another vault, never into plain files.

use wa_api::{AllTitles, ApiError, ExportToFolder, ImportFromFolder, ImportReport};
use wa_domain::ExportScope;
use wa_vault::fsx;

use super::{Device, contains, files_under};

fn import(device: &Device, path: &str) -> Result<ImportReport, ApiError> {
    device.ask(&ImportFromFolder {
        path: path.to_owned(),
        parent: None,
    })
}

#[test]
fn an_export_imports_into_another_vault_and_stays_encrypted_there() {
    let (first, _words) = Device::created();
    let out = tempfile::tempdir().unwrap();
    let path = out.path().join("backup");
    let path = path.to_str().unwrap().to_owned();
    let scope = ExportScope::Vault;
    first
        .ask(&ExportToFolder {
            path: path.clone(),
            scope,
        })
        .unwrap();
    fsx::write_atomic(&out.path().join("backup/Broken.md"), b"---\n").unwrap();
    let second = Device::created().0;
    let before = second.ask(&AllTitles).unwrap().len();
    let report = import(&second, &path).unwrap();
    assert!(report.pages > 0, "pages added");
    let after = second.ask(&AllTitles).unwrap().len();
    assert_eq!(
        after - before,
        usize::try_from(report.pages).unwrap(),
        "as many"
    );
    assert!(
        report.skipped.iter().any(|s| s.file == "Broken.md"),
        "the broken file is named"
    );
    let title = first.ask(&AllTitles).unwrap().into_iter().map(|t| t.title);
    let title = title.max_by_key(String::len).unwrap();
    let leaked = files_under(second.dir.path())
        .iter()
        .any(|(_, bytes)| contains(bytes, title.as_bytes()));
    assert!(!leaked, "no plain text in the app's folder");
}

#[test]
fn import_refuses_relative_paths_files_and_the_app_folder() {
    let (device, _words) = Device::created();
    let relative = import(&device, "relative/folder");
    assert!(
        matches!(relative, Err(ApiError::Invalid(_))),
        "{relative:?}"
    );
    let inside = device.manager.paths.root().to_str().unwrap().to_owned();
    let private = import(&device, &inside);
    assert!(matches!(private, Err(ApiError::Invalid(_))), "{private:?}");
    let out = tempfile::tempdir().unwrap();
    let file = out.path().join("a.md");
    fsx::write_atomic(&file, b"x").unwrap();
    let not_folder = import(&device, file.to_str().unwrap());
    assert!(
        matches!(not_folder, Err(ApiError::Invalid(_))),
        "{not_folder:?}"
    );
}
