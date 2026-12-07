//! File helper tests: atomic, exclusive and private writes.

use std::fs;
use std::io;
use std::path::Path;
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
    let left = fs::read_dir(dir.path()).unwrap().count();
    assert_eq!(left, 1, "no temp file left behind");
}

#[cfg(unix)]
#[test]
fn private_files_and_folders_are_owner_only() {
    use std::os::unix::fs::PermissionsExt as _;
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("new").join("notes.md");
    super::write_private(&path, b"plain").unwrap();
    let mode = |file: &Path| fs::metadata(file).unwrap().permissions().mode() & 0o777;
    assert_eq!(mode(&path), 0o600, "file");
    assert_eq!(mode(path.parent().unwrap()), 0o700, "folder");
}

#[test]
fn write_new_has_one_winner_and_never_a_partial_file() {
    one_winner(write_new);
}

#[test]
fn the_windows_way_of_write_new_has_one_winner_and_leaves_nothing_behind() {
    one_winner(|path, bytes| {
        fs::create_dir_all(path.parent().unwrap())?;
        super::write_new_linked(path, bytes)
    });
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("vault.json");
    super::write_new_linked(&path, b"first").unwrap();
    let again = super::write_new_linked(&path, b"second").unwrap_err();
    assert_eq!(again.kind(), io::ErrorKind::AlreadyExists, "refused");
    assert_eq!(fs::read(&path).unwrap(), b"first", "kept");
    assert_eq!(fs::read_dir(dir.path()).unwrap().count(), 1, "no temp file");
}

/// Eight threads race `write` to one new file, fifty times: one wins, its bytes whole.
fn one_winner(write_new: fn(&Path, &[u8]) -> io::Result<()>) {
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

/// Not on Windows, whose temp files have names of their own (`write_new_linked`).
#[cfg(not(windows))]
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

#[test]
fn plain_names_stay_in_their_folder_on_every_system() {
    use super::name::plain_name_on;
    for name in [
        "notes.md",
        "01 Book",
        "Mira (2).md",
        "Ça va",
        ".writer-aid-export",
        "~x",
    ] {
        assert!(plain_name_on(name, false), "{name} on Unix");
        assert!(plain_name_on(name, true), "{name} on Windows");
    }
    for name in ["", ".", "..", "a\\b", "a\0b"] {
        assert!(!plain_name_on(name, false), "{name:?} on Unix");
        assert!(!plain_name_on(name, true), "{name:?} on Windows");
    }
    let windows_only = [
        "a:b",
        "C:",
        "x.md:stream",
        "what?",
        "a*b",
        "a|b",
        "<a>",
        "\"q\"",
        "tab\tname",
        "dot.",
        "space ",
        "CON",
        "con.md",
        "Nul.txt",
        "aux",
        "PRN.tar.gz",
        "COM1",
        "lpt9.md",
        "COM\u{b9}",
        "CONIN$",
        "con .md",
    ];
    for name in windows_only {
        assert!(plain_name_on(name, false), "{name:?} is fine on Unix");
        assert!(!plain_name_on(name, true), "{name:?} is not on Windows");
    }
    for name in ["CONSOLE.md", "COM10", "LPT", "Comet.md", "nullable"] {
        assert!(plain_name_on(name, true), "{name:?} is no device");
    }
}
