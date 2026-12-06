# ADR 0014: Vault format 2, and how it may change

- **Status:** accepted (2026-12-01)
- **Context:** No vault of format 1 held real writing, so format 2 is a clean break with no
  migration. From now on vaults do hold it, and no version of the app may harm a vault made
  by another one. The steps are in [the guide](../guides/change-the-vault-format.md).
- **Format 2:** `vault.json` says `"format": 2`, envelopes start with `WAV2`, and all key
  labels say `v2`, so neither format can be mistaken for the other. The profile is part of
  the objects key and the key check: changing it by hand fits no key (WA-F8). Every record
  has a lineage stamp. A missing or bad one proves nothing, so both versions are kept.
- **Each format has its own folder** (review 3): format 2 lives in `v2/` of every sync place
  (`v2/vault.json`, `v2/pages/…`) and of the app's data folder (`v2/vault/`, `v2/local/`).
  A build lists, reads and writes only its own folder, so the format 1 build of `4344034`
  never sees format 2 files, and format 2 never touches its. **Format 3 uses `v3/`**, and
  so on: a new format never shares a folder with an old one. A `vault.json` of another
  format in the place (at its root, or in another `vN/`: `v` or `V` and a number without
  leading zeros, so `V3` but not `v02`) is only looked for, never read, used or changed;
  links are not followed. The writer is told (`SyncStatus.other_versions`), and joining a
  place with only that is refused. Only `v2/` is listed, so another format cannot stop it.
- **A new place gets `vault.json` first**, then the objects. A place is claimed for one vault
  before anything else arrives, and a cut first upload leaves no objects without a header.
  The cost: a device joining at that moment opens a vault with fewer pages, and gets the
  rest from the next rounds.
- **One gate:** the format number. Another format, older or newer, is refused before
  anything is written, here or on a remote. There is no list of features: each change is
  either additive, or a new format.
- **Additive** changes keep the format: a new optional key in any stored object. Every
  stored struct has `extra`, which keeps the keys it does not know. Data of a page goes
  into `meta`, so snapshots have it too.
- **Anything else needs a new format:** a changed meaning, type, name, key derivation or
  envelope, a required key, and a removed key. A new enum variant (status, field, behavior)
  is additive only if it may pause: see the next rule.
- **What a version cannot write back whole, it does not change.** A record is used only if
  all of its values come back when it is written again. Any other record is refused, its
  bytes stay, the store never writes over it, and the app shows how many there are. It
  travels as opaque bytes. Where both sides differ, that path waits for an update.
- **Golden fixtures:** vaults written by each release that changes what is stored are
  committed, and every later release must open all of them. They are only ever added: the
  hash of each one's manifest lines is pinned in code (`RELEASED`), and `cargo xtask
  fixtures` (in CI, every commit and merge parent) fails if any commit but the first
  changes a fixture file, its manifest lines or its pin, or a pin left `RELEASED`. A
  rewritten first commit cannot be seen locally: protect `main` once it is hosted.
- **A migration**, when one is first needed: never in place without a checked backup, can
  be stopped and resumed at any point, is tested from every fixture, and starts only once
  all devices have the new app. It writes to a fresh sync location. None is built now.
- **Consequences:** an older app may show fewer pages until it is updated, but never harms
  them. Keys inside a value of a sheet field or type also make a record unreadable to it.
- **Limit:** a build cannot obey rules that are newer than itself. Folders are what protect
  newer formats from older builds: run against format 2 places, the format 1 build changed
  nothing in `v2/` ([evidence](../guides/change-the-vault-format.md#why-each-format-has-its-own-folder)).
  It still acts on its own files at the root as it always did.
- **Alternatives:** an authenticated list of required features (a second gate for the same
  job); keeping unknown JSON beside each record (loses its place when lists change).
