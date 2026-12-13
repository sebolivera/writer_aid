use super::{Scope, Versioned, other_header};
use crate::{Expect, MemoryRemote, Remote, RemoteEntry, RemoteError, SyncError};

/// A place that refuses every file, naming it by its place path.
struct Refusing;

impl Remote for Refusing {
    fn list(&mut self) -> Result<Vec<RemoteEntry>, RemoteError> {
        Ok(Vec::new())
    }

    fn get(&mut self, path: &str) -> Result<(Vec<u8>, String), RemoteError> {
        Err(SyncError::unreadable(path, "HTTP 400"))
    }

    fn put(&mut self, path: &str, _: &[u8], _: &Expect) -> Result<String, RemoteError> {
        Err(SyncError::conflict(path))
    }

    fn delete(&mut self, path: &str, _: &str) -> Result<(), RemoteError> {
        Err(SyncError::not_found(path))
    }
}

#[test]
fn errors_name_vault_paths_so_one_file_can_wait() {
    let mut ours = Versioned::new(Refusing);
    let got = ours.get("pages/a.wa");
    assert!(
        matches!(&got, Err(SyncError::Unreadable { path, reason: _reason }) if path == "pages/a.wa"),
        "{got:?}"
    );
    let put = ours.put("vault.json", b"x", &Expect::Absent);
    assert!(
        matches!(&put, Err(SyncError::Conflict(path)) if path == "vault.json"),
        "{put:?}"
    );
    let gone = ours.delete("pages/a.wa", "1");
    assert!(
        matches!(&gone, Err(SyncError::NotFound(path)) if path == "pages/a.wa"),
        "{gone:?}"
    );
}

#[test]
fn only_this_formats_folder_is_used_and_other_vaults_are_noticed() {
    let mut place = MemoryRemote::default();
    place.store("vault.json", b"format 1");
    place.store("pages/0000000000000000000000000a.wa", b"format 1 page");
    let mut ours = Versioned::new(&mut place);
    assert!(ours.list().unwrap().is_empty(), "nothing of ours yet");
    assert!(ours.others(), "an older vault is there");
    ours.put("vault.json", b"format 2", &Expect::Absent)
        .unwrap();
    assert_eq!(ours.get("vault.json").unwrap().0, b"format 2");
    let paths: Vec<_> = ours.list().unwrap().into_iter().map(|e| e.path).collect();
    assert_eq!(paths, ["vault.json"], "seen without the folder");
    let all = place.snapshot();
    assert_eq!(all["vault.json"], b"format 1", "untouched");
    assert_eq!(all["v2/vault.json"], b"format 2", "ours in its folder");
}

#[test]
fn headers_of_other_formats_are_told_apart() {
    for other in [
        "vault.json",
        "v1/vault.json",
        "v3/vault.json",
        "V3/vault.json",
        "v10/vault.json",
    ] {
        assert!(other_header(other), "{other}");
    }
    for not in [
        "v2/vault.json",
        "V2/vault.json",
        "v2/pages/x.wa",
        "v3/pages/x.wa",
        "v2x/vault.json",
        "v02/vault.json",
        "v0/vault.json",
        "v+3/vault.json",
        "vx/vault.json",
        "v/vault.json",
        "v3/v4/vault.json",
    ] {
        assert!(!other_header(not), "{not}");
    }
}

#[test]
fn format_3_sees_its_header_and_one_generation() {
    let generation = "0123456789abcdefghjkmnpqrs";
    let mut place = MemoryRemote::default();
    place.store("v2/vault.json", b"the stub");
    place.store("v3/vault.json", b"format 3");
    place.store(&format!("v3/{generation}/pages/a.wa"), b"ours");
    place.store(
        "v3/zzzzzzzzzzzzzzzzzzzzzzzzzz/pages/a.wa",
        b"another generation",
    );
    let mut ours = Versioned::scoped(&mut place, Scope::V3(generation.to_owned()));
    let paths: Vec<_> = ours.list().unwrap().into_iter().map(|e| e.path).collect();
    assert_eq!(paths, ["pages/a.wa", "vault.json"], "one generation");
    assert!(!ours.others(), "the stub is no other vault");
    ours.put("pages/b.wa", b"new", &Expect::Absent).unwrap();
    assert_eq!(ours.get("vault.json").unwrap().0, b"format 3");
    let all = place.snapshot();
    assert_eq!(
        all[&format!("v3/{generation}/pages/b.wa")],
        b"new",
        "in its folder"
    );
    let mut old = Versioned::new(&mut place);
    let stub: Vec<_> = old.list().unwrap().into_iter().map(|e| e.path).collect();
    assert_eq!(stub, ["vault.json"], "format 2 sees only its stub");
    assert!(old.others(), "and notices format 3");
}
