# Vault format, version 2

One folder, synced as is; all but `vault.json` is encrypted. It is always the format folder
`v2/`: of a sync place, and `v2/vault/` in the app's data folder (`v2/local/` next to it never
syncs), so builds of other formats never see it. Before any change, read
[the guide](../guides/change-the-vault-format.md) and [ADR 0014](../adr/0014-vault-format-2.md).
Code: [`crates/vault`](../../crates/vault/AGENTS.md); vectors: `crates/vault/src/vectors.rs`, reproduced independently (Python, OpenSSL).
Format 3 ([ADR 0020](../adr/0020-passphrase-change-and-rekey.md)): `v3` labels, `WAV3`, this layout in `v3/vault.json` and `v3/<vault id>/`; `v2/vault.json` becomes the `moved` stub.

## Folder

| Path | Holds | Written by |
|---|---|---|
| `vault.json` | plain header: vault id, profile, key check, keyslots | create, recover, passphrase change |
| `pages/<id>.wa` | one page (`PageRecord`), the story calendar too ([ADR 0017](../adr/0017-story-dates-and-calendar.md)) | the device editing that page |
| `snapshots/<id>.wa` | one `SnapshotRecord`: a snapshot, or its marker once its page is purged | the device that took it; the marker: any device that purged the page ([ADR 0016](../adr/0016-snapshot-tombstones.md)) |
| `devices/<id>.wa` | one `DeviceState` | that device only |
| `relations/<id>.wa` | one `RelationRecord`: a relationship between two pages, or its marker | any device, like pages ([ADR 0018](../adr/0018-relationship-records.md)); builds 0.3.0 and older never list this folder |
| `marks/<id>.wa` | one `MarkRecord`: a reading mark, or its marker once deleted or its page purged | any device, with lineage ([ADR 0019](../adr/0019-reading-marks.md)) |

`<id>` is the 26-character text form of a 128-bit random id. Any other name (temp
`*.tmp-write`, conflict copies, stray files) is ignored by listing. Secrets sealed with
`Vault::seal` (remote tokens) use the same envelope but live outside the folder, as do device
slots ([ADR 0023](../adr/0023-fingerprint-unlock.md)): nonce 24 ‖ vault key ‖ tag 16 under a device secret, AAD
`writer-aid/v2/device-slot` ‖ SHA-256(`writer-aid/v2/header-stamp` ‖ vault id ‖ profile ‖ key_check ‖ keyslots JSON). A stamp's
unknown keys are kept, like those of every record (`lineage` next to `of` and `dots`).

## Keys

```mermaid
flowchart TD
    P["passphrase"] -->|"Argon2id: salt, m, t, p"| KEK["key-encryption key"]
    KEK -->|"XChaCha20-Poly1305 unwrap"| M["vault key: 32 random bytes"]
    R["24 recovery words"] <-->|"BIP39 English"| M
    M -->|"HKDF-SHA256 info writer-aid/v2/objects + profile"| O["objects key"]
    M -->|"HKDF-SHA256 info writer-aid/v2/check + profile"| C["check key"]
    C -->|"SHA-256, first 16 bytes"| KC["key_check in vault.json"]
    O -->|"XChaCha20-Poly1305, AAD = header"| E["every envelope"]
```

HKDF uses ikm = vault key, salt = the 16 vault id bytes, info = label ‖ profile byte,
32-byte output. The recovery
phrase *is* the vault key (BIP39: 256-bit entropy, checksum = first byte of SHA-256,
24 × 11 bits), so the folder stays readable even if `vault.json` is lost.

## Envelope v2 (`.wa` files and sealed secrets)

| Offset | Bytes | Field |
|---|---|---|
| 0 | 4 | magic `WAV2` (`57 41 56 32`) |
| 4 | 1 | kind: 1 page, 2 snapshot, 3 device, 4 secret, 5 relationship, 6 mark |
| 5 | 16 | vault id |
| 21 | 16 | object id (all zero for secrets) |
| 37 | 24 | nonce, random per write |
| 61 | P + 16 | XChaCha20-Poly1305 ciphertext of the plaintext, then the tag |

AAD = bytes 0 to 60. The plaintext is P bytes:

| Offset | Bytes | Field |
|---|---|---|
| 0 | 4 | payload length L, u32 little-endian (L ≤ 64 MiB) |
| 4 | L | payload (JSON of the record, with a `lineage` key: [ADR 0013](../adr/0013-page-lineage.md)) |
| 4 + L | P − 4 − L | zero bytes |

P = 4096 if 4 + L ≤ 4096, else Padmé(4 + L): with E = ⌊log2 x⌋ and S = ⌊log2 E⌋ + 1,
round x up to a multiple of 2^(E−S) (4097 → 4352, 10 000 → 10 240; overhead < 1/16).
Opening checks magic, kind, vault id and object id against the expected ones, the
size, the tag, P against L, and zero padding. Any failure is one error, `Damaged`.

## Header `vault.json`

The test-vector header (real vaults use m ≥ 65536 KiB and t ≥ 3):

```json
{
  "format": 2,
  "vault_id": "5anananananananananananana",
  "profile": "synthetic",
  "created_ms": 1795824000000,
  "key_check": "80f5838a5cc683cd67242ded09f765f5",
  "keyslots": [
    {
      "type": "passphrase",
      "kdf": {
        "algorithm": "argon2id",
        "version": 19,
        "memory_kib": 256,
        "iterations": 1,
        "lanes": 1,
        "salt": "11111111111111111111111111111111"
      },
      "nonce": "222222222222222222222222222222222222222222222222",
      "wrapped_key": "973c3cb1f852276cc19a02bbd4fc35c0542a810c2935c5a7d3019fb91d68942372ce2eeb980082c2467a28928ec72c72"
    }
  ]
}
```

- Hex is lowercase. Another `format` is refused first. Unknown fields or costs out of range
  (lanes 1–64, t 1–64, 8 × lanes ≤ m ≤ 2 GiB) are refused before any work is done.
- KEK = Argon2id v19 (passphrase UTF-8, salt, m, t, p) → 32 bytes.
  `wrapped_key` = ciphertext ‖ tag of the vault key under the KEK, with
  AAD = `writer-aid/v2/keyslot` ‖ vault id ‖ profile byte (1 real, 2 synthetic).
- Unlock tries each slot; the unwrapped key must reproduce `key_check`.
- Real vaults need m ≥ 64 MiB and t ≥ 3. `KdfParams::calibrate` starts at 64 MiB,
  t = 3, p = 4 and raises t (at most 10) until one derivation takes the target time.

## Recovery

`Vault::recover` with the 24 words rewrites the passphrase slot. If `vault.json`
exists, its `key_check` must match. If it is missing or malformed, the vault id is
and the profile are taken from the first envelope the key opens.

## Threat notes

- **Visible to the cloud:** vault id, profile, creation time and KDF costs in
  `vault.json`; object count, padded sizes, write times. No titles or names.
- **Swaps fail closed:** a renamed, re-kinded or foreign file breaks the AAD.
- **Not detected:** rolling one file back to an older valid version, or deleting
  it. Sync history and backups cover those; format 2 has no version counters.
- **Dev-vault fence:** the profile is public, and part of every key. Editing it breaks
  unlocking and recovery. Debug builds must refuse `real` vaults.
- **Offline guessing:** one Argon2id derivation per guess at ≥ 64 MiB, t ≥ 3.
- **The words are the key:** whoever holds them and the folder reads everything; only a
  re-key (format 3, a new key and new words) changes them.
- **Nonces:** random 192-bit per write, safe across devices without coordination.
- **RAM:** keys and decrypted buffers are wiped on drop and never `Debug`-printed;
  Argon2 memory is wiped. Library-internal copies (cipher, HKDF state) are not.
- **`vault.json` has many writers:** format 2 merges slots (both passphrases work). Format 3
  `retired`: tombstones `{id: SHA-256(nonce ‖ wrapped)[..16], tag}`, tag from the vault key. A
  change retires every other slot; sync joins headers with the key (forged tags retire nothing).

## Test vectors

Vault key `000102…1f` (bytes 0 to 31), vault id `aa` × 16, passphrase
`correct horse battery staple`, Argon2id m = 256, t = 1, p = 1, salt `11` × 16,
keyslot nonce `22` × 24, page id `bb` × 16, envelope nonce `33` × 24,
payload `Call me Ishmael.` (16 bytes).

| Value | Hex or text |
|---|---|
| objects key | `6af2d1d4a2db75445d22172564f38ba66693215b935ebc48c6dd7f3ee7e6ddde` |
| `key_check` | `80f5838a5cc683cd67242ded09f765f5` |
| KEK | `815e1dac74263b3a086d0000d620265888a2df906204a2ba9bb53a522813adff` |
| `wrapped_key` | `973c3cb1…8ec72c72` (full value in the header above) |
| envelope bytes 0–60 | `57415632 01` ‖ `aa` × 16 ‖ `bb` × 16 ‖ `33` × 24 |
| envelope length | 4173 = 61 + 4096 + 16 |
| tag (last 16 bytes) | `74b480c12432133735bfd744829e48d8` |
| SHA-256 of envelope | `14efd58fe1c57b107a44d3fcbd15f2d2d4fa7e77c8858362325c4023a5125443` |
| recovery words | abandon amount liar amount expire adjust cage candy arch gather drum bullet absurd math era live bid rhythm alien crouch range attend journey unaware |
