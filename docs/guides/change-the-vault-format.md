# Change what the vault stores

Read this before you change a type in `crates/domain` that is saved, or anything in
`crates/vault`. The reasons are in [ADR 0014](../adr/0014-vault-format-2.md), the bytes in
[vault format](../architecture/vault-format.md). A mistake here can cost a novel.

The plain-text backup (export and import) is a stored format too, with its own fixtures
under `export-*`: see [plain-text backup](plaintext-backup.md#change-the-export-format).

## 1. Which kind of change is it?

```mermaid
flowchart TD
    A["I want to change what is saved"] --> B{"Only a new, optional key?"}
    B -- yes --> C["Additive: section 2"]
    B -- no --> D{"Only a new enum variant, and may older apps<br/>stop showing records that use it?"}
    D -- yes --> C
    D -- no --> E["New format: section 4"]
```

| Change | Kind |
|---|---|
| New key with `#[serde(default)]` | additive |
| New struct | additive, if it has `extra` and hangs under a new key |
| New `Status`, `FieldValue`, `FieldType`, `Behavior` or record `state` | additive, but older apps cannot open records that use it |
| New key next to `type` in a `FieldValue` or `FieldType` | same as a new variant |
| Rename, remove, require, or change the type or meaning of a key | new format |
| Keys, ciphers, padding, the envelope, `vault.json`, file names, the stamp's `of`/`dots` | new format |
| New key inside a `lineage` stamp | additive (kept on every rewrite) |
| New record kind: its own folder and envelope kind byte, records with `state` and `extra` | additive, once the last release's real code is shown to skip the folder and never touch it ([ADR 0018](../adr/0018-relationship-records.md)). Add it to `ObjectKind::SYNCED` and `layout::DIRS` together |

Old apps must still be right about the old keys. If a new key changes what an old key
means, that is a new format.

## 2. An additive change

1. Add the key to the struct:

   ```rust
   /// What the weather is like.
   #[serde(default)]
   pub weather: Option<String>,
   ```

   Every new struct also gets this:

   ```rust
   /// Keys this version does not know; written back untouched.
   #[serde(flatten)]
   pub extra: Extra,
   ```

2. Put data about a page into `PageMeta`, never next to `body`: snapshots only copy `meta`.
3. To edit a record, clone it and change fields. Never build it anew: that drops `extra`.
   A bridge note or a last position is replaced as a whole, which is fine.
4. Add the key or variant to `crates/domain/tests/round_trip.rs`.
5. Run `cargo test -p wa-domain -p wa-app --locked`. Every old fixture must still pass. If
   one fails, your change is not additive.
6. Add a fixture (section 3), and say in the release notes to update every device.

## 3. Add a golden fixture

A fixture is a sync place's format folder (`v2/`) written by one release, with made-up
text and **test-only** passphrases and words, in `crates/app/fixtures/golden/`. Each
release must open all of them read-only, with each passphrase and the words, join them
from a place and edit them. `format-2-a` has every record shape (two keyslots, a copy,
three chains, a stamp key it does not know, a page over 4 KiB, non-integer numbers);
`format-2-real` is the real profile, so only a release build opens it.

**Only ever add fixtures. Never change, rename or remove one, and never edit a line of
`MANIFEST.sha256` by hand.** If a test fails on an old fixture, the code is wrong.

1. Use what you added in `crates/app/src/tests/golden/cases.rs`.
2. Pick a new name, such as `format-2-b`, and run (`WA_GOLDEN_REAL=1` for a real one):

   ```sh
   WA_NEW_GOLDEN=format-2-b cargo test -p wa-app --lib --locked golden::add -- --ignored
   ```

3. Add the name and the hash the test `every_released_fixture_is_pinned_in_code` asks
   for to `RELEASED` in `crates/app/src/tests/golden.rs`.
4. Run `cargo test -p wa-app --lib --locked golden` and `cargo xtask fixtures`, then
   `git status`: only new files and new lines in the manifest. Commit them together.

Three locks: the manifest lists the hash of each file; `RELEASED` pins each fixture's
manifest lines in code; and `cargo xtask fixtures` (in `xtask ci` and the CI Hygiene job)
checks git history. It looks at **every** commit reachable from HEAD against each of its
parents, merges and octopus merges included, with nothing simplified. Each file of a fixture
ever pinned, its manifest lines and its pin are added by one commit, and no commit may
change, delete or rename them after (binary files too; a rename is a delete). A merge may
only take a version another of its parents holds. The working tree must equal that, with
nothing untracked, and a pin may never leave `RELEASED`. It needs the full history: a
shallow clone fails (`git fetch --unshallow`; CI checks out with `fetch-depth: 0`).

**What it cannot see:** history that was rewritten. If the commit that first added a
fixture is amended or rebased, the rewritten one becomes "the first", and nothing local can
tell. Nor does anything stop a machine that skips the gate. Once the repository is hosted,
protect `main` (no force pushes, required CI) so released commits cannot be rewritten.

## 4. A new format

Do not start this alone or in a hurry. It needs its own ADR.

1. Raise `FORMAT` (`header.rs`), `MAGIC` (`envelope.rs`), all `v2` labels (`keys.rs`,
   `keyslot.rs`) and `FORMAT_DIR` (`crates/sync/src/versioned.rs`: `v3`) together. The
   new format gets its own folder in every place and on every device; never reuse one.
   Update the vectors, and check them with a second program.
2. Keep reading every earlier format that can hold real writing, starting with format 2.
   Its fixtures have to keep passing. Only format 1 was dropped.
3. Write the migration by these rules, and test it from **every** fixture:
   - Never change a vault in place. Make a backup, open it, compare every record, and only
     then go on. Keep the backup.
   - Write the new vault into its new format folder, and switch to it in one step at the end.
   - It can be killed at any moment (`kill -9` in a test), and then goes on or starts over.
   - Records it cannot read stop it. They are never skipped.
   - Sync every device first, until all are done. Update all of them. Migrate on **one**;
     it uploads into the new folder of the same place, and the others join there.
4. Test that the last release refuses the new format and changes nothing, with its real
   code: check out its commit, and give it a new fixture.

## Why each format has its own folder

A build cannot obey rules newer than itself. The format 1 build of commit `4344034` treats
a place without its own `vault.json` as empty, and acts on it. So format 2 keeps all its
files in `v2/`, which that build never lists (folder) or ignores (Dropbox: not its
layout). We ran its real code against places written by the format 2 build:

| Reported harm (review 3) | What the format 1 build did with format 2 in `v2/` |
|---|---|
| Copying into an empty place | Saw the place as empty and put its own 47 files at the root; `v2/` unchanged. On a data folder holding format 2 in `v2/`, it saw no vault and sent nothing |
| Deleting its own files on a reused place | Its root files went as before; `v2/` of the place and of its data folder unchanged |
| Deleting a format 2 conflict file | Removed its own root conflict file, kept the one in `v2/pages/` |
| Uploading a format 1 vault new devices refuse | New devices join `v2/`, are told about the other vault, leave its 47 files alone |

The same for its Dropbox code against its fake server: all 48 files under `/v2/` unchanged.

So an old place can be reused, and old and new devices can share it while updating: each
format syncs only its own folder. The new build tells the writer when the place also holds
another format's vault, and never uses or removes it. Format 1 files stay at the root until
the writer deletes them by hand.
