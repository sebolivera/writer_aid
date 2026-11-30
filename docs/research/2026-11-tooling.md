# Research: tooling and supply chain (2026-11-28)

Condensed from the tooling report. Goal: strict lints, a suppression budget, vetted dependencies, every version >= 14 days old, free tools only.

## Defence layers

```mermaid
flowchart TD
    A["Cargo global-min-publish-age = 14 days"] --> B["Lockfile age gate: cargo xtask dep-age"]
    B --> C["cargo-deny: advisories, licenses, bans, sources"]
    C --> D["cargo-vet: imported public audits"]
    D --> E["osv-scanner: RustSec + GHSA"]
    E --> F["Suppression budget: quality/budget.toml"]
```

## Why a lockfile gate

Cargo 1.100 ignores young versions when resolving, but **keeps young versions already in `Cargo.lock`** and `cargo install` ignores the setting. The gate reads `pubtime` from the crates.io sparse index for each locked crate and fails on anything younger than 14 days unless allowlisted with a reason and an expiry (the allowlist counts toward the budget). Tested locally with `smallvec`.

## Tool pins (newest >= 14 days on 2026-11-28)

| Tool | Pin | Note |
|---|---|---|
| Rust | 1.100.0 | 1.100.1 eligible 2026-12-11 |
| cargo-deny | 0.20.2 | 0.21 (advisory ignore expiry) eligible 2026-11-30 (WA-F4) |
| cargo-audit | 0.23.0 | optional beside deny |
| cargo-vet | 0.10.3 | imports: mozilla, google, bytecode-alliance, isrg, zcash, embark |
| cargo-shear | 1.14.1 | complements Cargo's `unused_dependencies` lint |
| cargo-nextest | 0.9.152 | does not run doctests; also `cargo test --doc` |
| typos-cli | 1.52.2 | |
| osv-scanner | 2.7.1 | scans Cargo.lock and npm lockfile |
| zizmor / pinact | 1.32.0 / 5.0.2 | for GitHub Actions later; avoid zizmor 1.27.0 |
| cargo-mutants, cargo-llvm-cov, cargo-fuzz | 27.1.0, 0.9.1, 0.13.2 | optional; fuzz needs nightly |

## Lints and budget

- Rustc groups denied; clippy `all` deny, `pedantic`/`nursery`/`cargo` warn, plus a curated `restriction` set. `unsafe_code = "forbid"` except one platform crate.
- `clippy::allow_attributes` denied: only `#[expect(lint, reason = "...")]`, which fails when stale.
- A ratchet script counts `#[expect]`, inner `#![allow]`, `unsafe`, deny/vet/typos ignores and dep-age exceptions against `quality/budget.toml`.
- CI sets `CARGO_BUILD_WARNINGS=deny`.

## Other ecosystems

| Tool | Setting |
|---|---|
| npm (11.10+) | `min-release-age=14` (days) |
| pnpm | `minimumReleaseAge: 20160` (minutes) |
| Dependabot | cooldown 14 days (security updates ignore it) |
| Renovate | `minimumReleaseAge: "14 days"`, set in package manager too |
| pinact | `--min-age 14 --verify-min-age` |

## GitHub Actions (when the repo moves to GitHub)

`permissions: {}` at top; pin actions by full SHA; `persist-credentials: false` (checkout v7 still defaults to true); zizmor + actionlint; install tools with exact versions. Local git hooks (`.githooks`, POSIX sh) run `cargo xtask commit-msg` and quick checks.

## Open items

- cargo-vet on a Tauri graph needs exemptions; count them in the budget.
- Git dependencies are not age-checked: policy bans them.

## Sources

- [Cargo config: min-publish-age](https://doc.rust-lang.org/stable/cargo/reference/config.html), [RFC 3923](https://rust-lang.github.io/rfcs/3923-cargo-min-publish-age.html)
- [cargo-deny book](https://embarkstudios.github.io/cargo-deny/), [cargo-vet](https://mozilla.github.io/cargo-vet/)
- [crates.io usage policy](https://crates.io/policies), [OSV scanner](https://google.github.io/osv-scanner/)
