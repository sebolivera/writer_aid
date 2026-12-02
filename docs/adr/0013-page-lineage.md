# ADR 0013: Page lineage

- **Status:** accepted (2026-11-30)
- **Context:** Sync took "untouched here, changed there" as proof that theirs was built on
  ours. It is not: a device that missed the newest text can put an old copy back where a
  remote file vanished, and edit it. That replaced newer text without a copy. Clocks cannot
  settle it. Nor can `{device: counter}`: a restored backup or a clone counts on from an old
  number, so two texts share a name and a vector can falsely dominate.
- **Decision:** Every record written (page, tombstone, snapshot, device state) gets a
  top-level `lineage` key in its encrypted JSON: `{"of": hash, "dots": [[chain, n], …]}`.
  - A **dot** names one write: a random 128-bit chain id and a counter. A chain is one
    unbroken series of writes to one record by one session. Only RAM says that a chain may
    go on. A restart, a download, a failed write or counter overflow starts a new one.
  - `dots` holds the last dot of each chain the version is built on, its own last. "Built
    on" means only: a writer had that version open and changed it.
  - `of` is the SHA-256 of the record without the stamp. If it does not match, or the stamp
    is missing or malformed, the version proves nothing and nothing proves it.
  - Theirs may replace ours silently only if it lists our own dot (that chain, that number
    or later) and not the other way round, or if both say exactly the same. Otherwise
    **both are kept**. The base only picks which one stays in place.
  - A kept version is a separate object. Its id comes from its content and a number, so
    all devices use the same copy. **A copy counts only while it holds exactly that
    version**, checked on disk. Once it was edited or purged, the next number is used.
    Before a remote version goes, the copy is downloaded and must equal ours: a listing can
    be out of date. The writer can act during such a call, so both are checked again after.
  - No stamp ever claims a version that lost, or one its writer had not seen: a claim could
    outlive the copy it relied on (the model found this). A stale save has no parent.
- **Why it is sound:** a dot never names two versions, so listing one proves descent. Each
  silent step replaces text its writer had open. Everything else needs an existing copy.
  Cutting old dots (over 100 kept) can only remove proofs.
- **Why it settles:** objects one side lacks are exchanged first. An untouched device takes
  theirs unless ours is proven newer or a tombstone; an edited one sends once and is then
  untouched. Proven order has no cycles, tombstones are final, and copies have fixed ids.
- **Consequences:**
  - Every record of format 2 is stamped ([ADR 0014](0014-vault-format-2.md)). At about 40
    bytes a dot, a stamp is at most 4 KiB before padding.
  - An edit by anything else (a damaged stamp, another tool) keeps both versions, and so
    does the first edit after it.
  - A local upload first downloads the current remote version. Without the key, versions
    that differ wait. Only an unopened join takes theirs, after setting ours aside.
  - A page edited in more than 100 sessions since a device last saw it gets an extra copy.
- **Limit:** copying a *running* session's memory (a VM snapshot) copies its chains too.
- **Alternatives:** device vectors with a saved incarnation id (backups copy the id); merge
  stamps that also claim the loser (unsound, see above); a full hash chain (unbounded).
