# ADR 0012: A missing file is never a deletion

- **Status:** accepted (2026-11-30), after a review reproduced data loss
- **Context:** Sync read "in the base but missing on one side" as a deletion. A wiped
  Dropbox folder, an unplugged drive or a lost `vault.json` therefore deleted the other side's
  only copy. The app itself never deletes a vault file: trash and purge write a page or
  a tombstone, and snapshots, device files and `vault.json` are only written.
- **Decision:**
  - A missing object is restored from the side that has it. The engine has no step that
    deletes an object or header, and `Vault` has no delete method. Only conflict files of
    sync tools are deleted, after their content is stored for good.
  - The one exception: after a re-key, "Remove the old folder" deletes the old key's
    objects, on the writer's explicit request once every device followed
    ([ADR 0020](0020-passphrase-change-and-rekey.md), section 5).
  - A remote without `vault.json` stops the round before any change, unless the writer just
    connected an empty location on purpose. A missing folder root is never created.
  - Tombstones win over live pages. Text a tombstone is not proven to be built on is kept as
    a conflict copy ([ADR 0013](0013-page-lineage.md)).
  - Two changed headers are merged, so no passphrase is silently lost. The exact bytes are
    checked before they are installed, and a round is bound to one vault id.
  - A sync base survives relinking only with proof of the same location.
- **Consequences:**
  - Deleting files by hand no longer removes anything, and storage never shrinks: tombstones stay for good.
  - A merged header opens with both passphrases until one is changed again. The vault key
    never changes, so an old passphrase and an old header already opened the vault.
  - Restoring is only safe with proof of which version is newer: ADR 0013. What is left is
    in [sync](../architecture/sync.md#what-is-not-guaranteed).
- **Alternatives:** thresholds for mass deletions (fail for small vaults and single files);
  deletion markers on the remote (new metadata for what tombstones already do).
