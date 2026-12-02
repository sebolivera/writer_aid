//! File helper tests: atomic, exclusive and private writes.

use std::io;
use std::sync::{Barrier, Mutex};

use super::{read_optional, remove_optional, write_atomic, write_existing, write_new};

#[test]
fn writes_reads_and_removes() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("nested").join("file.wa");
    write_atomic(&path, b"first").unwrap();
    write_atomic(&path, b"second").unwrap();
    assert_eq!(
        read_optional(&path).unwrap().as_deref(),
        Some(&b"second"[..]),
        "last write wins"
    );
    remove_optional(&path).unwrap();
    remove_optional(&path).unwrap();
    assert_eq!(read_optional(&path).unwrap(), None, "file is gone");
}

#[test]
fn write_existing_never_creates_a_folder() {
    let dir = tempfile::tempdir().unwrap();
    let missing = dir.path().join("missing");
    assert!(write_existing(&missing.join("file.wa"), b"x").is_err());
    assert!(!missing.exists(), "not created");
    write_existing(&dir.path().join("file.wa"), b"x").unwrap();
}

#[test]
fn write_new_never_replaces() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("vault.json");
    write_new(&path, b"first").unwrap();
    let again = write_new(&path, b"second").unwrap_err();
    assert_eq!(again.kind(), io::ErrorKind::AlreadyExists, "refused");
    assert_eq!(
        read_optional(&path).unwrap().as_deref(),
        Some(&b"first"[..]),
        "kept"
    );
    let left = std::fs::read_dir(dir.path()).unwrap().count();
    assert_eq!(left, 1, "no temp file left behind");
}

#[cfg(unix)]
#[test]
fn private_files_and_folders_are_owner_only() {
    use std::os::unix::fs::PermissionsExt as _;
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("new").join("notes.md");
    super::write_private(&path, b"plain").unwrap();
    let mode =
        |file: &std::path::Path| std::fs::metadata(file).unwrap().permissions().mode() & 0o777;
    assert_eq!(mode(&path), 0o600, "file");
    assert_eq!(mode(path.parent().unwrap()), 0o700, "folder");
}

#[test]
fn write_new_has_one_winner_and_never_a_partial_file() {
    for _ in 0..50 {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("vault").join("vault.json");
        let start = Barrier::new(8);
        let won = Mutex::new(Vec::new());
        let write = |byte: u8| {
            start.wait();
            if write_new(&path, &[byte; 4096]).is_ok() {
                won.lock().unwrap().push(byte);
            }
        };
        std::thread::scope(|scope| {
            for byte in 0..8 {
                let write = &write;
                scope.spawn(move || write(byte));
            }
        });
        let winners = won.into_inner().unwrap();
        assert_eq!(winners.len(), 1, "one winner");
        let kept = read_optional(&path).unwrap().unwrap();
        assert_eq!(kept, [winners[0]; 4096], "its bytes, whole");
    }
}

#[test]
fn write_new_starts_over_after_a_crash_left_its_temp_file() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("vault.json");
    let temp = dir.path().join("vault.json.tmp-new");
    write_atomic(&temp, b"half a head").unwrap();
    write_new(&path, b"whole").unwrap();
    let kept = read_optional(&path).unwrap();
    assert_eq!(kept.as_deref(), Some(&b"whole"[..]), "installed");
    assert!(!temp.exists(), "the leftover is gone");
}
