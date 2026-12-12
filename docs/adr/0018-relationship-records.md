# ADR 0018: Relationships are records of their own

- **Status:** accepted (2026-12-08), for backlog item WB-28
- **Context:** Writers want "Iris — sister of — Maren" on both pages. Links inside a page
  only go one way, and putting the pair on both pages makes two files say one thing.
- **Decision:**
  - A relationship is a record in its own file, `relations/<id>.wa`, envelope kind 5:
    `{"state": "live", id, from, to, label, back, note, start, end, conflict, created,
    updated}` plus unknown keys and the `lineage` stamp. `label` is what `from` is to `to`,
    `back` the other way. The app offers ready-made pairs (`RELATION_PAIRS`) or free text.
  - `start` and `end` are optional absolute story day numbers, **reserved**: nothing reads
    or edits them yet, and every rewrite keeps them. ADR 0017 (the story calendar) will
    give them a meaning.
  - **Many writers, like pages:** any device may edit or remove one. Lineage settles it
    ([ADR 0013](0013-page-lineage.md)); a version that lost is kept as a relationship
    flagged `conflict`, under an id every device derives alike. Never silent loss.
  - **Removal** writes `{"state": "gone", id, deleted}`, never a deletion
    ([ADR 0012](0012-missing-is-not-deleted.md)). It wins, as a page tombstone does.
  - **Purge:** purging a page writes markers for its relationships, and every unlock and
    round writes them for late ones, in the spirit of [ADR 0016](0016-snapshot-tombstones.md).
    Trash only hides them. **A copy flagged `conflict` is never marked** by a purge or a
    sweep: it holds an edit made meanwhile (one device purges Maren while another relabels
    "Iris, Maren"). It stays visible, its end shown as a missing page, and counts as an
    open conflict until the writer edits or removes it. Re-pointing it to the page's own
    conflict copy was rejected: nothing in a page's lineage ties that copy to a purge.
  - **Editing:** an end the relationship already has may be missing or in the trash
    (relabelling stays safe); a new end must be a page that is here and not in the trash.
  - **Additive, no new format** ([ADR 0014](0014-vault-format-2.md)): envelope layout,
    keys and every old file stay as they were. The new kind byte only appears in a new
    folder that older builds never list. Any other `state` is a record of a newer version.
- **Older builds (0.3.0 = `ce87fcf`):** its real code was built and run outside the
  repository on copies of fixture `format-2-d` (two live relationship files, one marker).
  As its own data folder: it unlocked, edited a page, purged a page a relationship names,
  synced three rounds to an empty folder place, locked and unlocked; all three files stayed
  byte for byte, none was uploaded. As a place joined by two 0.3.0 devices that edited,
  purged and synced: the place's three files stayed byte for byte, none was downloaded.
  Its unreadable and conflict counts were the same as without `relations/` (the snapshot
  marker and the page copy). So it never shows, syncs, changes or deletes them; a device
  on 0.3.0 simply does not see relationships until updated.
- **Consequences:**
  - Relationships survive renames (ids), and show on both pages from one file.
  - Plain-text backups (ADR 0015) do not hold relationships yet: that is a format change
    of its own.
  - Storage never shrinks: markers stay, as for pages.
- **Alternatives:** sheet link fields on both pages (two writers saying one thing, one
  direction each); links with labels in the text (one way, hard to edit); a list in
  each device's file (other devices could not edit it).
