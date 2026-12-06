# ADR 0007: Dependency policy

- **Status:** accepted (2026-11-28)
- **Context:** Supply-chain attacks hit fresh releases first. A Tauri tree has hundreds of crates; one person cannot read them all.
- **Decision:** crates.io only (no git dependencies). Every version is at least 14 days old: Cargo 1.100 `registry.global-min-publish-age = "14 days"` plus a lockfile age gate (`cargo xtask dep-age`), because Cargo keeps young versions already locked. `cargo-deny` checks advisories, licenses, bans, sources; `cargo-vet` imports public audits; osv-scanner covers GHSA-only Tauri advisories. Each exception counts against `quality/budget.toml`. A new dependency needs an ADR.
- **Consequences:**
  - Waiting fixes: `url` 2.5.9 (RUSTSEC-2026-0592) eligible 2026-12-04; `cookie` 0.18.3 (RUSTSEC-2026-0594) eligible 2026-12-07. Both low risk here. Security fixes: decided 2026-12-07, see below.
  - `cargo install` ignores the cooldown: install tools with `--locked --version`.
  - Unmaintained-crate notices (paste, GTK3, zbus) need reasoned ignores.
- **Alternatives:** no cooldown (fast but exposed); vendoring everything (unreviewable); Renovate-only age (misses transitive updates).
- **Details:** [research](../research/2026-11-tooling.md).
- **Amendment (2026-12-07):** Renovate replaces Dependabot version updates (its 14-day `minimumReleaseAge` matches the rule; Dependabot alerts stay on). A fix for a **high or critical** advisory may skip the cooldown, as a dated `dep-age` allowlist entry that expires when the version turns 14 days old, and an issue for the writer. A weekly Claude task may add `cargo vet` exemptions only for patch or minor bumps of crates already in use. Procedure: [dependency updates](../guides/dependency-updates.md).
