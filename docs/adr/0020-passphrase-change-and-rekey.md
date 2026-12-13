# ADR 0020: A real passphrase change: retired slots, locking other devices, re-key
- **Status:** accepted (2026-12-12), WB-20: A (slot removal) **and** B (full re-key), with
  "lock other devices". Built in three PRs (below), all done (2026-12-13).
## Today (v0.4.1)
- No "change passphrase" screen exists. `change_passphrase` and `recover` write one new
  slot; the vault key never changes. Sync replaces a header changed on one side; changed on
  both, `merge_headers` keeps **every** slot. So an old slot survives: (1) on a device until
  it syncs; (2) when two devices change or recover at once; (3) after a recovery on a device
  with no sync base for `vault.json` (new, relinked): it counts as edited and is merged;
  (4) when an old `vault.json` is put back on the remote: it is installed as "theirs".
- **Always:** the old passphrase plus *any* old `vault.json` (Dropbox history, a backup, an
  unsynced device) gives the vault key, so every file, past and future. The 24 words *are*
  the key ([format](../architecture/vault-format.md#keys)): only a new key changes them.

## Decision
### 1. Format 3, in `v3/` (needed, per [ADR 0014](0014-vault-format-2.md))
`Header` and `Keyslot` use `deny_unknown_fields`, so v0.4.1 calls any new key "damaged".
A re-key rewrites every byte anyway. So: **format 3** = format 2's crypto with `v3` labels
and magic `WAV3`, in `v3/` of every place and of the data folder. Each key generation is
a vault of its own, with a fresh vault id: objects live in `v3/<vault id>/<kind>/<id>.wa`,
and `v3/vault.json` names the current one. Builds keep reading format 2 (guide, §4).
The header adds `retired` (tombstones: slot id = first 16 bytes of SHA-256(nonce ‖ wrapped
key), and a tag = HKDF of the vault key on `v3 retired` ‖ id; grows only), `predecessor` (`vault_id`, `key_check` of the replaced key) and
`previous_keys` (older vault keys wrapped under this one, to read a stale device's writes).
### 2. Slot removal (A) that sync never resurrects
- Change = add a new slot, retire every slot this device sees. Recovery does the same.
- **Merge is a join, with the key:** tombstones whose tag fails are dropped (someone who
  can only write the remote retires nothing); slots = union − retired; `retired` = union. It is
  commutative and idempotent, so two devices changing at once both keep their **new**
  passphrase and the old one goes. Never "last change wins": it would lock a writer out.
- The join is never empty (a slot is retired only by a change adding a newer one); an
  empty result is refused, never written. **Rollback guard:** the engine never installs a
  header lacking ids it knows; it sends the join back (fixes cases 3 and 4). Locked, a
  round only adds slots and tombstones to the local header and leaves the join for later.
- Later, maybe: after a recovery that rebuilt the header, "2 passphrases open this vault"
  with **Keep only mine**.
### 3. Devices and "Lock other devices" (built; additive in format 2)
`DeviceState` (`devices/<id>.wa`, one writer per file) gains `build`, `seen`,
`lock_request {epoch, at}`, `lock_ack {epoch, by, at, stayed_open}` and `extra`; part 3
adds `vault` (the key generation it writes in, so the list shows who followed). Every write of the file stamps `build` and `seen`; before each sync round
it is rewritten if older than an hour or another build's. A device that never wrote its file
is not listed until it writes (opening a page does).

- **Device list** (Settings › Devices): name, last active, version (none: *an older version
  of the app*), and after a request *Waiting*, *Locked* or *Answered, still open*.
- **Signal:** `lock_request` with epoch = highest seen + 1 (epochs over 1000 above every
  other device's are ignored), in the asker's **own** file. Ordered by (epoch, device id); a
  device obeys the highest one above all it asked or answered, never its own, so of two made
  at once one asker stays open. One already in this device's files at unlock came **before**
  this session (never clocks): answered `stayed_open`. Any a round brings later binds.
  A later one: the UI hears `lock_asked_by`, saves the open text, sends `vault.lock`; the app
  syncs, writes `lock_ack` only once nothing waits to leave, syncs it, locks. Offline or cut
  short, it locks anyway and answers after the next round that sends everything. Without the
  UI, the timer thread obeys alone after 30 s (never the main thread).
- **Honest limit:** cooperative. An offline, stolen, modified or v0.4.1 device never obeys.
  The lock is for **no lost writes**; the **security** comes from the re-key (the new key
  only ever travels wrapped under the new passphrase or as the new words).
- **0.4.1:** keys it does not know stay in `extra`, and it never writes another device's
  file. Its own golden tests, run from tag `v0.4.1` outside the repo on fixture `format-2-f`
  (two devices, a request and its answer), pass: it opens the fixture read-only with each
  passphrase and the words, joins it from a place, edits and keeps every record whole.
### 4. Re-key (B)
Lock others (section 3, a plain request) → wait for acks → stage → upload into
`v3/<new id>/` → switch (`v3/vault.json`) → close the old one → show the new words.
**From format 2 only** for now: the local layout holds one `v3` generation, so a second
re-key waits for a later PR; a format 3 vault changes its passphrase with A.
- **Go without a device** (warned): "Phone has not answered. What it wrote since its last
  sync comes back as copies once it unlocks with the new passphrase. Nothing is lost."
- **Stage** (data folder `v3/local/rekey/`, never synced): envelope level, so records of
  newer versions pass through unread; a damaged one **stops** the re-key. Ids and lineage
  stamps are kept. Every new envelope is opened and compared before going on.
- **Resumable:** a journal (`v3/local/rekey.json`: new vault id, file count, whether the
  switch is done; no key) holds the step. After a crash or a lost connection, Settings shows
  "A re-key stopped: Resume / Cancel"; resuming asks for the **new** passphrase, which must
  open the stage. Files already sent are kept (equal bytes count as sent). Until the switch
  nothing is referenced, so cancel only leaves an unused folder.
- **Switch:** one write of `v3/vault.json` (`Expect::Absent`, atomic in the folder remote):
  one of two racing re-keys wins; the loser drops its staging, stays on `v2/` and follows the
  winner. `active` only after winning; a stub found missing is written again (part 3).
- **Close the old one:** `v2/vault.json` becomes a stub `{"format": 3, "moved": "v3",
  "vault_id", "key_check"}`. v0.4.1 reads format 3 and refuses the round *before any write*
  with "…holds files of another version of the app. Nothing there was changed… update the
  app". Within `v3/`, the switched header itself tells stale devices.
- **Recovery words:** a new key means new words, always. They are shown **after** the
  switch, from the new vault: after a crash the new passphrase unlocks and Settings shows
  "Confirm your new recovery words". Three words at different positions are typed back. Old words then open only old copies ("replaced on <date>"). The re-keying
  device is read-only meanwhile (a progress screen).

### 5. Stale writers: no silent loss, no overwrite
- An old-key file never lands in the new generation: other folder, vault id and key.
- A stale **new build** sees the stub, or a `v3/vault.json` claiming its key: sync stops and
  it says "re-keyed on another device" (no lock-out: the old passphrase still opens the copy
  here). It follows only when the new passphrase opens the header **and** its wrapped old
  key is this vault's (`open_previous`). Then every version of its old copy (conflicts too)
  is sealed under the new key and imported: what the new vault holds or is built on adds
  nothing ([ADR 0013](0013-page-lineage.md)), the rest becomes conflict copies. This is
  also the **catch-up**: writes that reached `v2/` after the cut are in the copy of the
  device that made them, which brings them when it follows. Repeating the import adds
  nothing, so a crash is harmless.
- **v0.4.1** stops syncing safely; its edits wait for an update.
- **Remove the old folder** (Settings, confirmed): the one exception to
  [ADR 0012](0012-missing-is-not-deleted.md). Refused until every device in the list has
  followed and this device's late writes are imported; deletes the place's `v2/` objects
  (the stub stays) and the local v2 copy. Until then the device list counts late writes.

**Honest limits.** Removing a slot or re-keying never revokes what was already copied: an
old `vault.json` plus the old passphrase (or old words) still opens every file up to the
switch, also in Dropbox's file history. B protects only what is written **after** the switch.
Whoever can write to the remote can still add a slot or a lock request (a nuisance, not a read).

**Cost of a re-key** (150k words, estimates): ~300 pages and 3,000–6,000 snapshots, 30–60
MB. Re-encrypting and comparing: seconds. Dropbox, one request per file: ~10–40 min up, then
every other device downloads it all (30–60 MB, also on a phone's data). Folder remote: about
a minute. Storage doubles until the writer removes old folders.

## Older builds and updating
- v0.4.1 never lists `v3/`, only notes another version (`other_versions`). On `v2/vault.json`
  it refuses the stub before writing. Lock keys in device files are kept (`extra`).
- **Devices need not update together**, but all should be on a format-3-aware build
  **before the first re-key**; the device list warns about older ones. A slot-only change
  (A) exists in format 3 only, so v0.4.1 never meets a header it cannot read.
- Golden fixtures, only added: `format-2-f` (done: a request and its answer), `format-3-a`
  (two generations, retired slots, `previous_keys`), `format-2-moved` (stub + `v3/`).
  Every earlier fixture is re-keyed in a test and compared record by record. The v0.4.1
  build's real code is run against `format-2-moved` (evidence, as in ADR 0016).

## UI
- **Settings → Security → Change passphrase:** current passphrase, new twice (the existing
  strength rule), **Also protect against old copies (re-key)** (forced on format 2), the
  honest limits; then Lock the other devices with **Go without**, progress, the new words
  and three typed back. Both A and B turn fingerprint unlock off.
- Other devices: an open session works until it locks (or obeys a lock request); the
  next unlock needs the new passphrase (old one: "changed on Desktop"); after a re-key the
  unlock screen explains the move and the download.

## Tests
Header join properties (`vault/src/header/join/tests.rs`); re-key of every fixture; stale
writers and the stub (`app/src/tests/rekey/`: three devices end to end, go without, a cut
or a crash resumed or cancelled, A on two devices at once, rollback, recovery); shots.

## Build order (each PR shippable and reviewed)
1. ✓ **Devices and lock** (format 2, additive): list, request and answer, `format-2-f`.
2. ✓ **Format 3 reader and stale-writer import:** re-key as a library function (every fixture),
   stub, `v3/` sync, following and joining, unsent work as copies, `format-2-moved`, `format-3-a`.
   No UI starts a re-key yet: this release lets every device understand one.
3. ✓ **Passphrase change and re-key flow:** Settings screens, journal and resume, slot join
   (A), new words, remove the old folder, docs. Not built: lock-request `purpose`.

**Alternatives:** A alone (the key stays with whoever has an old header); re-key in `v2/`
(two keys in one folder); new keys in a format 2 header (v0.4.1 says "damaged").
