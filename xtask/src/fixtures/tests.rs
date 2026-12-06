//! The fixture gate against throwaway git repositories, never the project's own.

use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicUsize, Ordering};

use super::{CODE, FOLDER, audit};

static NEXT: AtomicUsize = AtomicUsize::new(0);

/// A temporary repository, removed when dropped.
pub(super) struct Repo(pub(super) PathBuf);

impl Drop for Repo {
    fn drop(&mut self) {
        let _gone: std::io::Result<()> = std::fs::remove_dir_all(&self.0);
    }
}

pub(super) fn git_in(dir: &Path, args: &[&str]) {
    let status = Command::new("git")
        .args([
            "-c",
            "commit.gpgsign=false",
            "-c",
            "core.hooksPath=/dev/null",
        ])
        .args(args)
        .current_dir(dir)
        .env("GIT_CONFIG_GLOBAL", "/dev/null")
        .env("GIT_CONFIG_NOSYSTEM", "1")
        .env("GIT_AUTHOR_NAME", "t")
        .env("GIT_AUTHOR_EMAIL", "t@example.invalid")
        .env("GIT_COMMITTER_NAME", "t")
        .env("GIT_COMMITTER_EMAIL", "t@example.invalid")
        .status()
        .unwrap();
    assert!(status.success(), "git {args:?}");
}

pub(super) fn empty_dir(what: &str) -> Repo {
    let n = NEXT.fetch_add(1, Ordering::Relaxed);
    let dir =
        std::env::temp_dir().join(format!("xtask-fixtures-{}-{what}-{n}", std::process::id()));
    let _fresh: std::io::Result<()> = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    Repo(dir)
}

pub(super) fn put(repo: &Repo, rel: &str, text: &str) {
    let file = repo.0.join(rel);
    std::fs::create_dir_all(file.parent().unwrap()).unwrap();
    crate::util::write_atomic(&file, text.as_bytes()).unwrap();
}

pub(super) fn code(pins: &[(&str, &str)]) -> String {
    let lines: Vec<String> = pins
        .iter()
        .map(|(name, hash)| format!("    (\n        \"{name}\",\n        \"{hash}\",\n    ),\n"))
        .collect();
    let lines = lines.concat();
    let count = pins.len();
    format!("//! code\nconst RELEASED: [(&str, &str); {count}] = [\n{lines}];\n")
}

pub(super) fn commit(repo: &Repo, message: &str) {
    git_in(&repo.0, &["add", "-A"]);
    git_in(&repo.0, &["commit", "-q", "-m", message]);
}

/// A repository whose first commit releases fixture `f-a` with two files and its pin.
pub(super) fn released() -> Repo {
    let repo = empty_dir("repo");
    git_in(&repo.0, &["init", "-q", "-b", "main"]);
    put(&repo, "README", "x\n");
    commit(&repo, "start");
    put(&repo, &format!("{FOLDER}/f-a/x.wa"), "one");
    put(&repo, &format!("{FOLDER}/f-a/v2/vault.json"), "two");
    put(
        &repo,
        &format!("{FOLDER}/MANIFEST.sha256"),
        "aa  f-a/x.wa\nbb  f-a/v2/vault.json\n",
    );
    put(&repo, CODE, &code(&[("f-a", "pin-a")]));
    commit(&repo, "release f-a");
    repo
}

pub(super) fn fails(repo: &Repo, needle: &str) {
    let err = audit(&repo.0).expect_err("the gate must fail");
    assert!(err.contains(needle), "{needle:?} not in {err:?}");
}

#[test]
fn an_unchanged_release_and_a_new_fixture_pass() {
    let repo = released();
    assert_eq!(audit(&repo.0), Ok(()));
    put(&repo, &format!("{FOLDER}/f-b/x.wa"), "new");
    put(
        &repo,
        &format!("{FOLDER}/MANIFEST.sha256"),
        "aa  f-a/x.wa\nbb  f-a/v2/vault.json\ncc  f-b/x.wa\n",
    );
    put(&repo, CODE, &code(&[("f-a", "pin-a"), ("f-b", "pin-b")]));
    commit(&repo, "release f-b");
    assert_eq!(audit(&repo.0), Ok(()));
}

#[test]
fn a_direct_commit_on_main_that_changes_a_fixture_fails() {
    let repo = released();
    put(&repo, &format!("{FOLDER}/f-a/x.wa"), "changed");
    commit(&repo, "edit on main");
    fails(&repo, "f-a/x.wa");
}

#[test]
fn removed_added_or_uncommitted_changes_fail() {
    let repo = released();
    std::fs::remove_file(repo.0.join(format!("{FOLDER}/f-a/x.wa"))).unwrap();
    commit(&repo, "remove");
    fails(&repo, "f-a/x.wa");
    let grown = released();
    put(&grown, &format!("{FOLDER}/f-a/extra.wa"), "more");
    commit(&grown, "grow");
    fails(&grown, "f-a/extra.wa");
    let edited = released();
    put(
        &edited,
        &format!("{FOLDER}/f-a/v2/vault.json"),
        "not committed",
    );
    fails(&edited, "f-a/v2/vault.json");
}

#[test]
fn a_pinned_fixture_that_is_not_tracked_fails() {
    let repo = released();
    put(&repo, &format!("{FOLDER}/f-b/x.wa"), "new");
    put(&repo, CODE, &code(&[("f-a", "pin-a"), ("f-b", "pin-b")]));
    fails(&repo, "f-b");
    fails(&repo, "commit");
}

#[test]
fn a_changed_or_dropped_pin_fails() {
    let repo = released();
    put(&repo, CODE, &code(&[("f-a", "pin-other")]));
    commit(&repo, "re-pin");
    fails(&repo, "pin");
    let unpinned = released();
    put(&unpinned, CODE, &code(&[]));
    commit(&unpinned, "unpin");
    fails(&unpinned, "f-a");
}

#[test]
fn a_shallow_clone_or_missing_history_fails_and_says_how_to_fetch() {
    let repo = released();
    let clone = empty_dir("clone");
    let url = format!("file://{}", repo.0.display());
    git_in(&clone.0, &["clone", "-q", "--depth", "1", &url, "."]);
    fails(&clone, "fetch-depth: 0");
    fails(&clone, "git fetch --unshallow");
    let bare = empty_dir("nogit");
    put(&bare, CODE, &code(&[("f-a", "pin-a")]));
    fails(&bare, "git history");
}
