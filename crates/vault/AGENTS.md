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
| `envelope.rs` | `ObjectKind`, envelope v1 seal/open, address checks |
| `padding.rs` | Padmé sizes, `MAX_PAYLOAD` |
| `header.rs` | `Header` (`vault.json`), `Profile`; unlock against `key_check` |
| `keyslot.rs` | passphrase keyslot wrap/unwrap, keyslot AAD |
| `kdf.rs` | `KdfParams`: floor, `calibrate`, `fast_insecure`, bounded Argon2id |
| `keys.rs` | vault key, HKDF subkeys, cipher, randomness |
| `recovery.rs` | `RecoveryPhrase` (BIP39 English; `recovery/english.txt` is the official list) |
| `layout.rs` | paths, listing (`<id>.wa` only), bounded reads |
| `hex.rs` | lowercase hex for `vault.json` |
| `fsx.rs` | atomic writes, `write_new` (never replaces), `write_private` (0600/0700, exports); **public API used by `wa-sync`: keep it stable** |
| `vectors.rs` | fixed test vectors, mirrored in the format doc |
| `fuzzing.rs` | entry points for `fuzz/`, compiled only with `--cfg fuzzing` |

## API in one breath

`Vault::create(dir, pass, profile, kdf) -> (Vault, RecoveryPhrase)`, `exists`,
`read_header` (profile before unlock), `unlock`, `recover`, `change_passphrase`,
`reread_header` (after sync replaced `vault.json`), `profile`, `vault_id`, `dir`, `write/read/delete::<K>(kind, &Id<K>, …)`,
`list(kind) -> Vec<[u8; 16]>`, free fn `open_object(&Vault, kind, &Id<K>, sealed)`, `seal/open` for device-local secrets.
Decrypted bytes come back as `Zeroizing<Vec<u8>>`. Dropping a `Vault` is locking it.

## Rules

- Never `Debug`, log or put in an error: keys, passphrases, words, plaintext.
  `MasterKey`/`ObjectKey` have no `Debug`; `Vault` and `RecoveryPhrase` redact.
- Every write goes through `fsx::write_atomic`; every read is size-bounded. `create` writes
  `vault.json` with `write_new`, so of two racing creates exactly one wins.
- `Header::looks_synthetic`: profile synthetic and every keyslot below the floor. Format 1 does
  not bind the profile to the vault key, so it is a consistency check, not proof.
- Tampering of any kind is `VaultError::Damaged` or `BadSecret`, never a panic.
- The floor (64 MiB, t = 3) is never lowered; `fast_insecure` is synthetic-only.
- Format change = new magic or `format`, updated doc and vectors, old version still read.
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
- No rollback detection per file (format 1 has no counters).
