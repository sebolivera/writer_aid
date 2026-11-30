# ADR 0003: RustCrypto primitives, not `age`

- **Status:** accepted (2026-11-28)
- **Context:** Every page is encrypted on the device before it touches disk or a remote. Recovery must work even if the vault header is lost.
- **Decision:** XChaCha20-Poly1305 (random 192-bit nonce, AAD = vault id + page id + version), Argon2id for the passphrase, HKDF-SHA-256 for subkeys. A random vault key sits behind keyslots; the **recovery phrase is 24 BIP39 words encoding the vault key itself**. Format: [vault-format](../architecture/vault-format.md).
- **Consequences:**
  - 27 third-party packages versus 149 for `age` 0.12, and no duplicate crypto generation.
  - AAD binds ciphertext to its page id, so renamed or swapped files fail closed.
  - We own the format: it needs a spec, test vectors and a small standalone decrypt tool; no interoperability with the `age` CLI.
  - RustCrypto `argon2` has no published audit; `chacha20poly1305` had an NCC review in 2020.
- **Alternatives:** `age`/rage (pre-1.0, no AAD, per-file scrypt, i18n dependencies; may be an optional export format later); libsodium (C cross-compile pain).
- **Details:** [research](../research/2026-11-sync-crypto.md).
