//! The fixture gate against merges and history that `git log` would simplify away.

use super::tests::{Repo, code, commit, fails, git_in, put, released};
use super::{CODE, FOLDER, audit};

const MANIFEST: &str = "aa  f-a/x.wa\nbb  f-a/v2/vault.json\n";

fn git(repo: &Repo, args: &[&str]) {
    git_in(&repo.0, args);
}

/// Writes a whole fixture `f-a` with its manifest lines and pin, all consistent.
fn whole(repo: &Repo, bytes: &str, sum: &str, pin: &str) {
    put(repo, &format!("{FOLDER}/f-a/x.wa"), bytes);
    put(repo, &format!("{FOLDER}/f-a/v2/vault.json"), "two");
    let manifest = format!("{sum}  f-a/x.wa\nbb  f-a/v2/vault.json\n");
    put(repo, &format!("{FOLDER}/MANIFEST.sha256"), &manifest);
    put(repo, CODE, &code(&[("f-a", pin)]));
}

/// Merges the branches into the current one, keeping exactly the tree of `taken`.
fn merge_taking(repo: &Repo, branches: &[&str], taken: &str) {
    let mut args = vec!["merge", "-q", "--no-ff", "--no-commit", "-s", "ours"];
    args.extend(branches);
    git(repo, &args);
    git(repo, &["read-tree", "-u", "--reset", taken]);
    git(repo, &["commit", "-q", "-m", "merge"]);
}

/// A branch `side` forked before the release that adds `f-a` again, changed but consistent.
fn rival(repo: &Repo) {
    git(repo, &["checkout", "-q", "-b", "side", "main~1"]);
    whole(repo, "changed", "cc", "pin-c");
    commit(repo, "side");
    git(repo, &["checkout", "-q", "main"]);
}

#[test]
fn a_merge_keeping_a_changed_fixture_from_a_branch_fails() {
    let repo = released();
    rival(&repo);
    merge_taking(&repo, &["side"], "side");
    fails(&repo, "f-a");
}

#[test]
fn an_octopus_merge_keeping_a_changed_fixture_fails() {
    let repo = released();
    rival(&repo);
    git(&repo, &["checkout", "-q", "-b", "other", "main"]);
    put(&repo, "README", "other\n");
    commit(&repo, "other");
    git(&repo, &["checkout", "-q", "main"]);
    merge_taking(&repo, &["side", "other"], "side");
    fails(&repo, "f-a");
}

#[test]
fn ordinary_merges_both_ways_pass() {
    let repo = released();
    git(&repo, &["checkout", "-q", "-b", "feature", "main~1"]);
    put(&repo, "notes.txt", "feature\n");
    commit(&repo, "feature");
    git(&repo, &["merge", "-q", "--no-ff", "-m", "update", "main"]);
    assert_eq!(audit(&repo.0), Ok(()));
    git(&repo, &["checkout", "-q", "main"]);
    put(&repo, "README", "later\n");
    commit(&repo, "later");
    git(&repo, &["merge", "-q", "--no-ff", "-m", "merge", "feature"]);
    assert_eq!(audit(&repo.0), Ok(()));
}

#[test]
fn a_delete_then_an_identical_re_add_fails() {
    let repo = released();
    git(&repo, &["rm", "-q", "-r", &format!("{FOLDER}/f-a")]);
    commit(&repo, "delete");
    whole(&repo, "one", "aa", "pin-a");
    commit(&repo, "re-add");
    fails(&repo, "f-a/x.wa");
}

#[test]
fn a_rename_and_back_fails() {
    let repo = released();
    let file = format!("{FOLDER}/f-a/x.wa");
    let moved = format!("{FOLDER}/f-a/y.wa");
    git(&repo, &["mv", &file, &moved]);
    git(&repo, &["commit", "-q", "-m", "rename"]);
    git(&repo, &["mv", &moved, &file]);
    git(&repo, &["commit", "-q", "-m", "back"]);
    fails(&repo, "f-a/x.wa");
}

#[test]
fn a_binary_change_undone_later_fails() {
    let repo = released();
    let file = repo.0.join(format!("{FOLDER}/f-a/x.wa"));
    crate::util::write_atomic(&file, &[0, 159, 146, 150, 0, 255]).unwrap();
    commit(&repo, "binary");
    put(&repo, &format!("{FOLDER}/f-a/x.wa"), "one");
    commit(&repo, "undo");
    fails(&repo, "f-a/x.wa");
}

#[test]
fn a_pin_or_manifest_change_undone_later_fails() {
    let repo = released();
    put(&repo, CODE, &code(&[("f-a", "pin-other")]));
    commit(&repo, "re-pin");
    put(&repo, CODE, &code(&[("f-a", "pin-a")]));
    commit(&repo, "undo");
    fails(&repo, "pin of f-a");
    let listed = released();
    put(
        &listed,
        &format!("{FOLDER}/MANIFEST.sha256"),
        "zz  f-a/x.wa\n",
    );
    commit(&listed, "manifest");
    put(&listed, &format!("{FOLDER}/MANIFEST.sha256"), MANIFEST);
    commit(&listed, "undo");
    fails(&listed, "manifest lines of f-a");
}

#[test]
fn replace_refs_cannot_hide_a_change() {
    let repo = released();
    put(&repo, &format!("{FOLDER}/f-a/x.wa"), "changed");
    commit(&repo, "change");
    git_in(&repo.0, &["replace", "--graft", "HEAD"]);
    fails(&repo, "f-a/x.wa");
}

#[test]
fn a_grafts_file_fails_the_gate() {
    let repo = released();
    put(&repo, ".git/info/grafts", "");
    fails(&repo, "grafts");
}
