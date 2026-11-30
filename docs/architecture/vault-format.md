# Vault format, version 1

The vault is one folder, synced as is. Everything but `vault.json` is encrypted.
Code: [`crates/vault`](../../crates/vault/AGENTS.md); every vector below is a test in
`crates/vault/src/vectors.rs` and was reproduced independently (Python, OpenSSL).

## Folder

| Path | Holds | Written by |
|---|---|---|
| `vault.json` | plain header: vault id, profile, key check, keyslots | create, recover, passphrase change |
| `pages/<id>.wa` | one page (`PageRecord`) | the device editing that page |
| `snapshots/<id>.wa` | one snapshot | the device that took it |
| `devices/<id>.wa` | one `DeviceState` | that device only |

`<id>` is the 26-character text form of a 128-bit random id. Any other name (temp
`*.tmp-write`, conflict copies, stray files) is ignored by listing. Secrets sealed with
`Vault::seal` (remote tokens) use the same envelope but live outside the folder.

## Keys

```mermaid
flowchart TD
    P["passphrase"] -->|"Argon2id: salt, m, t, p"| KEK["key-encryption key"]
    KEK -->|"XChaCha20-Poly1305 unwrap"| M["vault key: 32 random bytes"]
    R["24 recovery words"] <-->|"BIP39 English"| M
    M -->|"HKDF-SHA256 info writer-aid/v1/objects"| O["objects key"]
    M -->|"HKDF-SHA256 info writer-aid/v1/check"| C["check key"]
    C -->|"SHA-256, first 16 bytes"| KC["key_check in vault.json"]
    O -->|"XChaCha20-Poly1305, AAD = header"| E["every envelope"]
```

HKDF uses ikm = vault key, salt = the 16 vault id bytes, 32-byte output. The recovery
phrase *is* the vault key (BIP39: 256-bit entropy, checksum = first byte of SHA-256,
24 × 11 bits), so the folder stays readable even if `vault.json` is lost.

## Envelope v1 (`.wa` files and sealed secrets)

| Offset | Bytes | Field |
|---|---|---|
| 0 | 4 | magic `WAV1` (`57 41 56 31`) |
| 4 | 1 | kind: 1 page, 2 snapshot, 3 device, 4 secret |
| 5 | 16 | vault id |
| 21 | 16 | object id (all zero for secrets) |
| 37 | 24 | nonce, random per write |
| 61 | P + 16 | XChaCha20-Poly1305 ciphertext of the plaintext, then the tag |

AAD = bytes 0 to 60. The plaintext is P bytes:

| Offset | Bytes | Field |
|---|---|---|
| 0 | 4 | payload length L, u32 little-endian (L ≤ 64 MiB) |
| 4 | L | payload (JSON of the record) |
| 4 + L | P − 4 − L | zero bytes |

P = 4096 if 4 + L ≤ 4096, else Padmé(4 + L): with E = ⌊log2 x⌋ and S = ⌊log2 E⌋ + 1,
round x up to a multiple of 2^(E−S) (4097 → 4352, 10 000 → 10 240; overhead < 1/16).
Opening checks magic, kind, vault id and object id against the expected ones, the
size, the tag, P against L, and zero padding. Any failure is one error, `Damaged`.

## Header `vault.json`

The test-vector header (real vaults use m ≥ 65536 KiB and t ≥ 3):

```json
{
  "format": 1,
  "vault_id": "5anananananananananananana",
  "profile": "synthetic",
  "created_ms": 1795824000000,
  "key_check": "97d1e23d9825923931359519604174e7",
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
      "wrapped_key": "973c3cb1f852276cc19a02bbd4fc35c0542a810c2935c5a7d3019fb91d689423590dee13445f39bca0df334350e1a86a"
    }
  ]
}
```

- Hex is lowercase. Unknown fields, another `format`, or costs out of range
  (lanes 1–64, t 1–64, 8 × lanes ≤ m ≤ 2 GiB) are refused before any work is done.
- KEK = Argon2id v19 (passphrase UTF-8, salt, m, t, p) → 32 bytes.
  `wrapped_key` = ciphertext ‖ tag of the vault key under the KEK, with
  AAD = `writer-aid/v1/keyslot` ‖ vault id ‖ profile byte (1 real, 2 synthetic).
- Unlock tries each slot; the unwrapped key must reproduce `key_check`.
- Real vaults need m ≥ 64 MiB and t ≥ 3. `KdfParams::calibrate` starts at 64 MiB,
  t = 3, p = 4 and raises t (at most 10) until one derivation takes the target time.

## Recovery

`Vault::recover` with the 24 words rewrites the passphrase slot. If `vault.json`
exists, its `key_check` must match. If it is missing or malformed, the vault id is
taken from the first envelope the key opens, and a new header marked `real` is
written: the fence errs on the side of protecting real writing.

## Threat notes

- **Visible to the cloud:** vault id, profile, creation time and KDF costs in
  `vault.json`; object count, padded sizes, write times. No titles or names.
- **Swaps fail closed:** a renamed, re-kinded or foreign file breaks the AAD.
- **Not detected:** rolling one file back to an older valid version, or deleting
  it. Sync history and backups cover those; format 1 has no version counters.
- **Dev-vault fence:** the profile is authenticated (keyslot AAD), not secret.
  Editing it breaks unlock. Debug builds must refuse `real` vaults.
- **Offline guessing:** one Argon2id derivation per guess at ≥ 64 MiB, t ≥ 3.
- **The words are the key:** whoever holds them and the folder reads everything;
  format 1 cannot rotate the vault key without re-encrypting every object.
- **Nonces:** random 192-bit per write, safe across devices without coordination.
- **RAM:** keys and decrypted buffers are wiped on drop and never `Debug`-printed;
  Argon2 memory is wiped. Library-internal copies (cipher, HKDF state) are not.
- **`vault.json` has many writers:** two simultaneous passphrase changes keep the
  last one; the recovery phrase always works.

## Test vectors

Vault key `000102…1f` (bytes 0 to 31), vault id `aa` × 16, passphrase
`correct horse battery staple`, Argon2id m = 256, t = 1, p = 1, salt `11` × 16,
keyslot nonce `22` × 24, page id `bb` × 16, envelope nonce `33` × 24,
payload `Call me Ishmael.` (16 bytes).

| Value | Hex or text |
|---|---|
| objects key | `55b44e332f18ea01a1671c627f354c118dd4233f5542963efdbc54daf2aa6233` |
| `key_check` | `97d1e23d9825923931359519604174e7` |
| KEK | `815e1dac74263b3a086d0000d620265888a2df906204a2ba9bb53a522813adff` |
| `wrapped_key` | `973c3cb1…50e1a86a` (full value in the header above) |
| envelope bytes 0–60 | `57415631 01` ‖ `aa` × 16 ‖ `bb` × 16 ‖ `33` × 24 |
| envelope length | 4173 = 61 + 4096 + 16 |
| tag (last 16 bytes) | `c823b9234ac46a896fa5a7a82b8915a0` |
| SHA-256 of envelope | `3bee6795e125acbf491d9b1802c3a87cbaf36d30e7443cb7e2c51ba220729786` |
| recovery words | abandon amount liar amount expire adjust cage candy arch gather drum bullet absurd math era live bid rhythm alien crouch range attend journey unaware |
