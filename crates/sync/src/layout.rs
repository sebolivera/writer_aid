//! Which paths the engine syncs, and which sync-tool conflict files stand for them.

use std::path::{Path, PathBuf};

/// The vault header, the only synced file outside a folder.
pub(crate) const HEADER: &str = "vault.json";
/// Folders whose `<id>.wa` files are synced.
pub(crate) const DIRS: [&str; 5] = ["pages", "snapshots", "devices", "relations", "marks"];
const ID_LEN: usize = 26;
const ID_ALPHABET: &str = "0123456789abcdefghjkmnpqrstvwxyz";

/// True for `vault.json` and for `<dir>/<id>.wa` with `dir` one of [`DIRS`].
pub(crate) fn is_synced(path: &str) -> bool {
    is_synced_in(path, &DIRS)
}

/// The rule of [`is_synced`] over the folders `dirs`: the same in every release since
/// format 2, only the folders grew.
fn is_synced_in(path: &str, dirs: &[&str]) -> bool {
    if path == HEADER {
        return true;
    }
    path.split_once('/').is_some_and(|(dir, file)| {
        dirs.contains(&dir) && file.strip_suffix(".wa").is_some_and(is_id)
    })
}

/// Whether `name` may be a key generation's folder in `v3/`: a vault id.
pub(crate) fn is_generation(name: &str) -> bool {
    is_id(name)
}

fn is_id(text: &str) -> bool {
    text.len() == ID_LEN && text.chars().all(|ch| ID_ALPHABET.contains(ch))
}

/// The synced path a sync-tool conflict file stands for, if `path` is one.
///
/// Knows Syncthing (`x.sync-conflict-<date>-<time>-<device>.wa`) and Dropbox
/// (`x (conflicted copy).wa`, `x (Ann's conflicted copy 2026-01-02).wa`).
pub(crate) fn shadowed(path: &str) -> Option<String> {
    let (dir, name) = path.rsplit_once('/').unwrap_or(("", path));
    let original = syncthing_original(name).or_else(|| dropbox_original(name))?;
    let full = if dir.is_empty() {
        original
    } else {
        format!("{dir}/{original}")
    };
    is_synced(&full).then_some(full)
}

fn syncthing_original(name: &str) -> Option<String> {
    let (stem, rest) = name.split_once(".sync-conflict-")?;
    Some(match rest.rsplit_once('.') {
        Some((_, ext)) => format!("{stem}.{ext}"),
        None => stem.to_owned(),
    })
}

fn dropbox_original(name: &str) -> Option<String> {
    let (stem, rest) = name.split_once(" (")?;
    let (inside, ext) = rest.rsplit_once(')')?;
    inside
        .contains("conflicted copy")
        .then(|| format!("{stem}{ext}"))
}

/// The file under `root` that holds the synced `path`.
pub(crate) fn local_file(root: &Path, path: &str) -> PathBuf {
    path.split('/')
        .fold(root.to_path_buf(), |file, part| file.join(part))
}

#[cfg(test)]
mod tests {
    use super::{DIRS, is_synced, is_synced_in, local_file, shadowed};
    use std::path::Path;

    const ID: &str = "0123456789abcdefghjkmnpqrs";

    /// The folders 0.3.0 (`ce87fcf`) syncs, as its `layout::DIRS` says; its local load
    /// lists the same three, the folders of its `ObjectKind::SYNCED`.
    const RELEASED_0_3_0: [&str; 3] = ["pages", "snapshots", "devices"];

    #[test]
    fn builds_0_3_0_ignore_relations_and_marks_and_this_one_keeps_their_folders() {
        for dir in ["relations", "marks"] {
            let file = format!("{dir}/{ID}.wa");
            assert!(!is_synced_in(&file, &RELEASED_0_3_0), "0.3.0 skips {dir}");
            assert!(is_synced(&file), "this build syncs {dir}");
        }
        assert!(
            RELEASED_0_3_0.iter().all(|dir| DIRS.contains(dir)),
            "older folders"
        );
    }

    #[test]
    fn accepts_only_layout_paths() {
        assert!(is_synced("vault.json"), "header");
        for dir in DIRS {
            assert!(is_synced(&format!("{dir}/{ID}.wa")), "{dir} file");
        }
        let rejected = [
            format!("notes/{ID}.wa"),
            format!("pages/{ID}.wa.tmp-write"),
            format!("pages/{ID}.txt"),
            format!("pages/sub/{ID}.wa"),
            "pages/0123456789abcdefghjkmnpqri.wa".to_owned(),
            "pages/0123456789ABCDEFGHJKMNPQRS.wa".to_owned(),
            "pages/short.wa".to_owned(),
            "vault.json.tmp-write".to_owned(),
            format!("/pages/{ID}.wa"),
        ];
        for path in rejected {
            assert!(!is_synced(&path), "{path} is not synced");
        }
    }

    #[test]
    fn maps_conflict_files_to_the_path_they_shadow() {
        let page = format!("pages/{ID}.wa");
        let cases = [
            format!("pages/{ID}.sync-conflict-20260102-030405-ABCDEFG.wa"),
            format!("pages/{ID} (conflicted copy).wa"),
            format!("pages/{ID} (conflicted copy 2026-01-02).wa"),
            format!("pages/{ID} (Ann's conflicted copy 2026-01-02).wa"),
            format!("pages/{ID} (Zoë’s laptop's conflicted copy) (conflicted copy).wa"),
        ];
        for case in cases {
            assert_eq!(shadowed(&case).as_deref(), Some(page.as_str()), "{case}");
        }
        let header = shadowed("vault.sync-conflict-20260102-030405-ABCDEFG.json");
        assert_eq!(header.as_deref(), Some("vault.json"), "header conflict");
        assert_eq!(shadowed(&page), None, "a synced file shadows nothing");
        assert_eq!(shadowed("pages/x (conflicted copy).wa"), None, "not an id");
        assert_eq!(
            shadowed(&format!("pages/{ID} (copy).wa")),
            None,
            "not a conflict"
        );
    }

    #[test]
    fn builds_local_files_below_the_root() {
        let file = local_file(Path::new("/vault"), "pages/x.wa");
        assert_eq!(file, Path::new("/vault/pages/x.wa"), "joined part by part");
    }
}
