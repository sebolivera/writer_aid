//! `export.to_folder`: Obsidian-compatible Markdown files, written only where allowed.

use std::fs;
use std::path::Path;

use wa_api::{ApiError, ExportBackup, ExportToFolder};
use wa_domain::{ExportScope, MANIFEST_FILE};
use wa_vault::fsx;

use super::Device;
use crate::export::MARKER;

fn export(device: &Device, path: &str) -> Result<u32, ApiError> {
    device.ask(&ExportToFolder {
        path: path.to_owned(),
        scope: ExportScope::Vault,
    })
}

#[test]
fn export_writes_markdown_files_into_a_new_folder() {
    let (device, _words) = Device::created();
    let out = tempfile::tempdir().unwrap();
    let target = out.path().join("export");
    let path = target.to_str().unwrap();
    let count = export(&device, path).unwrap();
    let expected = device.ask(&ExportBackup::default()).unwrap().files;
    assert_eq!(
        usize::try_from(count).unwrap(),
        expected.len(),
        "every file"
    );
    for (relative, content) in &expected {
        let file = relative
            .split('/')
            .fold(target.clone(), |folder, part| folder.join(part));
        let written = fs::read_to_string(&file).unwrap();
        if relative == MANIFEST_FILE {
            assert!(written.contains("\"writer-aid-export\": 1"), "the manifest");
        } else {
            assert_eq!(written, *content, "{relative}");
        }
    }
    assert!(
        expected
            .iter()
            .any(|(relative, _)| relative.starts_with("Manuscript/")
                && Path::new(relative)
                    .extension()
                    .is_some_and(|ext| ext == "md")),
        "the manuscript is there"
    );
    assert!(target.join(MARKER).is_file(), "the folder is marked");
    assert_eq!(
        export(&device, path).unwrap(),
        count,
        "an earlier export may be refreshed"
    );
}

#[test]
fn export_refuses_other_folders() {
    let (device, _words) = Device::created();
    let out = tempfile::tempdir().unwrap();
    fsx::write_atomic(&out.path().join("notes.txt"), b"someone else's").unwrap();
    let busy = export(&device, out.path().to_str().unwrap());
    assert!(matches!(busy, Err(ApiError::Invalid(_))), "{busy:?}");
    let relative = export(&device, "relative/folder");
    assert!(
        matches!(relative, Err(ApiError::Invalid(_))),
        "{relative:?}"
    );
    let inside = device.manager.paths.root().join("export");
    let private = export(&device, inside.to_str().unwrap());
    assert!(matches!(private, Err(ApiError::Invalid(_))), "{private:?}");
    assert!(!inside.exists(), "no plaintext in the app's folder");
}

#[test]
fn export_refuses_the_sync_folder_and_sneaky_paths_into_the_app() {
    let (device, _words) = Device::created();
    let remote = tempfile::tempdir().unwrap();
    let path = remote.path().to_str().unwrap().to_owned();
    device.ask(&wa_api::ConnectFolder { path }).unwrap();
    let synced = export(&device, remote.path().join("plain").to_str().unwrap());
    assert!(matches!(synced, Err(ApiError::Invalid(_))), "{synced:?}");
    assert!(
        !remote.path().join("plain").exists(),
        "no plaintext next to the vault copy"
    );
    let root = device.manager.paths.root();
    let name = root.file_name().unwrap().to_str().unwrap();
    let sneaky = root.join("..").join(name).join("export");
    let dotted = export(&device, sneaky.to_str().unwrap());
    assert!(matches!(dotted, Err(ApiError::Invalid(_))), "{dotted:?}");
    assert!(
        !root.join("export").exists(),
        "nothing written inside the app"
    );
}

#[test]
fn a_part_never_replaces_a_whole_backup_or_the_other_way() {
    let (device, _words) = Device::created();
    let out = tempfile::tempdir().unwrap();
    let path = out.path().join("backup");
    let path = path.to_str().unwrap();
    let page = device.ask(&wa_api::AllTitles).unwrap()[0].id;
    let part = |to: &str| {
        device.ask(&ExportToFolder {
            path: to.to_owned(),
            scope: ExportScope::Subtree { root: page },
        })
    };
    export(&device, path).unwrap();
    let whole = fs::read_dir(out.path().join("backup")).unwrap().count();
    let refused = part(path).unwrap_err();
    assert!(
        format!("{refused:?}").contains("holds a different backup"),
        "{refused:?}"
    );
    let after = fs::read_dir(out.path().join("backup")).unwrap().count();
    assert_eq!(after, whole, "the whole backup is untouched");
    export(&device, path).unwrap();
    let other = out.path().join("part");
    let other = other.to_str().unwrap();
    part(other).unwrap();
    part(other).unwrap();
    assert!(export(&device, other).is_err(), "nor a whole over a part");
}
