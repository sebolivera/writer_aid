# ADR 0004: One encrypted file per page, nothing derived on disk

- **Status:** accepted (2026-11-28)
- **Context:** Two devices sync through dumb storage (Dropbox, Syncthing). Shared files become conflict magnets and leak structure.
- **Decision:** Each page is one file named by a random 128-bit id, padded with Padmé (4 KiB floor) before encryption. Order is stored on the child (parent id + fractional rank). Deletion is a tombstone. Indexes, backlinks and search are rebuilt in RAM at unlock. Per-device state lives in device-owned files. See [data-model](../architecture/data-model.md).
- **Consequences:**
  - A move or edit rewrites exactly one file; concurrent edits to different pages never clash.
  - The provider sees object count, sizes (blurred), timestamps and IPs, never titles or hierarchy.
  - Unlock must scan every page (fine at ~1,000 pages; budget < 100 ms search).
  - Ids are random v4, never time-based (v7/ULID leak creation time).
- **Alternatives:** one manifest file (single point of conflict); SQLite file (binary merge impossible); pack files (v0.2+ if metadata leakage matters).
- **Details:** [research](../research/2026-11-sync-crypto.md).
