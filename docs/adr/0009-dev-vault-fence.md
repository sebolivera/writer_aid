# ADR 0009: Dev-vault fence

- **Status:** accepted (2026-11-28), backlog WA-02
- **Context:** AI coding agents and developers run debug builds on the same account that holds the real vault. One mistaken run could read or corrupt real writing.
- **Decision:** A vault carries a `profile` marker (`real` or `synthetic`) in its plaintext `vault.json`, bound into the keyslot's authenticated data, so editing it breaks unlock. **Debug builds refuse to open any vault without it**; release builds open real vaults. Demos and tests use `cargo xtask demo` and fixtures. Logs and errors never contain titles, text or passphrases.
- **Consequences:**
  - Agents cannot open the real vault by accident, even with the passphrase.
  - Real-data debugging is deliberately impossible; reproduce with a synthetic vault.
  - Does not stop an agent reading files directly: the real vault lives outside the repo, and agents are denied that path ([threat model](../security/threat-model.md)).
- **Alternatives:** convention only (fails silently); separate OS user (heavy for a hobby setup, still advised for agents).
