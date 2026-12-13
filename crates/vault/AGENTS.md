# wa-vault — encryption, keyslots, recovery phrase, file layout

Turns records into encrypted files and back. One random vault key encrypts every
object; the passphrase (Argon2id keyslot) and the 24-word recovery phrase both lead
to it. The byte format is the contract: [vault format](../../docs/architecture/vault-format.md).

## Map

| File | What lives there |
|---|---|
| `vault.rs` | `Vault`: the one public entry point (single `impl`, thin methods) |
| `vault/peek.rs` | `open_object`: decrypt bytes as a given object, no file touched |
| `vault/recover.rs` | header to keep or rebuild when unlocking with the phrase |
| `vault/device.rs` | device slots ([ADR 0023](../../docs/adr/0023-fingerprint-unlock.md)): `device_slot`, `header_stamp`, `unlock_with_device`; the vault key sealed under a `DeviceSecret`, bound to the header stamp (`Header::stamp`: key check + keyslots) |
| `format.rs` | `Format` (2, or 3 for a re-keyed vault): labels, magic; one folder layout ([ADR 0020](../../docs/adr/0020-passphrase-change-and-rekey.md)) |
| `vault/rekey.rs` | `rekey` (new key and id, every object copied and compared, one `vault.json` write), `open_previous` (an older generation, read-only), `moved_stub`, `moved_stub_of`, `recovery_phrase` |
| `header/join.rs` | format 3 slot removal: tombstones tagged by the vault key, `retire_all`, the keyed `join` behind `merge_header` and `rolled_back` (the sync guard), keyless `widened` |
| `header/v3.rs` | format 3 `predecessor`, `previous_keys` (older keys wrapped under the current one), the `Moved` stub |
| `envelope.rs` | `ObjectKind`, envelope seal/open (magic from the key's format), address checks |
| `padding.rs` | Padmé sizes, `MAX_PAYLOAD` |
| `header.rs` | `Header` (`vault.json`), `Profile`; unlock against `key_check` |
| `header/merge.rs` | `merge_headers` (keeps every passphrase), `same_vault` |
| `keyslot.rs` | passphrase keyslot wrap/unwrap, keyslot AAD |
| `kdf.rs` | `KdfParams`: floor, `calibrate`, `fast_insecure`, bounded Argon2id |
| `keys.rs` | vault key, HKDF subkeys, cipher, randomness |
| `recovery.rs` | `RecoveryPhrase` (BIP39 English; `recovery/english.txt` is the official list) |
| `layout.rs` | paths, listing (`<id>.wa` only), bounded reads |
| `survey.rs` | `has_objects`, `has_foreign_objects`, `named_vault`: told without a key |
| `hex.rs` | lowercase hex for `vault.json` |
| `fsx.rs` | atomic writes, `write_new` (never replaces; locks the folder, no hard link: Android forbids them; Windows cannot lock a folder, so there a hard link from a temp file of its own decides), `write_existing` (never creates folders), `write_private` (0600/0700 on Unix; Windows relies on the per-user profile folder), renames retried on Windows while another program holds the file; `fsx/name.rs` `plain_name` (also no `:`, device names, trailing dots on Windows); **public API used by `wa-sync`: keep it stable** |
| `vectors.rs` | fixed test vectors, mirrored in the format doc |
| `fuzzing.rs` | entry points for `fuzz/`, compiled only with `--cfg fuzzing` |

## API in one breath

`Vault::create(dir, pass, profile, kdf) -> (Vault, RecoveryPhrase)`, `exists`,
`read_header` (profile before unlock), `unlock`, `recover`, `change_passphrase`,
`reread_header` (after sync replaced `vault.json`), `profile`, `vault_id`, `dir`, `write/read::<K>(kind, &Id<K>, …)` (there is no delete, see ADR 0012),
`list(kind) -> Vec<[u8; 16]>`, free fn `open_object(&Vault, kind, &Id<K>, sealed)`, `seal/open` for device-local secrets,
free fns `device_slot(&Vault)`, `header_stamp(dir)`, `unlock_with_device(dir, &DeviceSecret, sealed)` (fingerprint unlock),
`rekey(&old, new_dir, pass, kdf)`, `open_previous(&current, dir, old_id)`, `moved_stub(&old)`, `seal_object`,
`Header::parse_in(bytes, format)`, `Header::follows`; `read_header` and `unlock` read both formats: callers check `format()`.
Decrypted bytes come back as `Zeroizing<Vec<u8>>`. Dropping a `Vault` is locking it.

## Rules

- Never `Debug`, log or put in an error: keys, passphrases, words, plaintext.
  `MasterKey`/`ObjectKey` have no `Debug`; `Vault` and `RecoveryPhrase` redact.
- Every write goes through `fsx::write_atomic`; every read is size-bounded. `create` writes
  `vault.json` with `write_new`, so of two racing creates exactly one wins.
- The profile is part of every subkey, so one changed by hand fits neither passphrase nor words.
- Formats 2 and 3 are read; others are refused before anything is written (`OldFormat`,
  `NewerFormat`, `is_other_format`); the stub of a moved vault is `Moved`, never a header.
  `create` still makes format 2; only `rekey` writes format 3, and never into a `v2/` folder.
- Tampering of any kind is `VaultError::Damaged` or `BadSecret`, never a panic.
- The floor (64 MiB, t = 3) is never lowered; `fast_insecure` is synthetic-only.
- **Any change to what is stored:** first read [ADR 0014](../../docs/adr/0014-vault-format-2.md)
  and [the guide](../../docs/guides/change-the-vault-format.md). Golden fixtures are only added
  (pinned in code; `cargo xtask fixtures` checks them against the commit that added them).
- Tests use synthetic vaults in temp dirs only. Never point this crate at real data.

## Commands

| Task | Command |
|---|---|
| Tests | `cargo test -p wa-vault --locked` |
| Fuzz build | `cargo +nightly fuzz build` (in `crates/vault`) |
| Fuzz run | `cargo +nightly fuzz run open_envelope -- -max_total_time=60` (or `parse_header`) |

`fuzz/` is its own workspace with its own `Cargo.lock`; it depends on `libfuzzer-sys` only.

## Known gaps

- `chacha20poly1305`, `argon2` and `hmac` run without their `zeroize` features, so
  their internal key copies are not wiped; argon2 runs without `parallel` (p = 4 is serial).
- No rollback detection per file (format 2 has no counters).
