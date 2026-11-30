# Security policy

## Scope

Writer Aid is a personal writing app for one author (desktop Linux and Android).
There is no server, no accounts and no telemetry. The things worth protecting are
the author's encrypted vault and the keys that open it.

Supported: the latest commit on `main` and the latest release. Nothing else.

## Secrets and keys

- The vault is encrypted at rest. Decrypted text lives only in RAM; logs, errors
  and panics never contain writing, titles or passphrases.
- Passphrases and recovery phrases are never stored in the repo, in CI or in logs.
- Test and demo data is synthetic. No real vault or `*.wa` file belongs in git.
- CI uses no long-lived cloud credentials. Workflow tokens are read-only except in
  the release workflow, which runs in the protected `release` environment.
- Android signing keys exist only as secrets of the `release` environment
  (see the header of `.github/workflows/release.yml`). They are never committed.

## Supply-chain policy

- Free and open-source tools only; every new dependency needs an ADR.
- Every version (crates, npm packages, GitHub Actions, CI tools) must be at least
  14 days old. Cargo, pnpm and Dependabot enforce a cooldown, and
  `cargo xtask dep-age` checks `Cargo.lock` in CI.
- `cargo deny` gates advisories, licenses, bans, build scripts and sources.
  `cargo vet` records audits, importing public audit sets; remaining exemptions
  are counted in `quality/budget.toml`.
- GitHub Actions are pinned to full commit SHAs, workflows start with empty
  permissions, checkouts do not persist credentials, and zizmor and actionlint
  run on every change.
- Tool binaries are installed with exact versions and checksum verification.
- Release builds embed their dependency list (cargo-auditable), ship a CycloneDX
  SBOM and a signed build-provenance attestation, and never use caches.
- Daily scheduled runs re-check advisories (cargo deny, osv-scanner).

## Reporting a vulnerability

Do not open a public issue. Use GitHub private vulnerability reporting on the
repository (Security tab, "Report a vulnerability"). Include affected version,
steps to reproduce and impact. Expect a first reply within a week; this is a
one-person project, so fixes are best effort.
