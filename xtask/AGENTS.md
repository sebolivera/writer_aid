# xtask — quality gates and dev automation

`cargo xtask <command>` (alias in `.cargo/config.toml`). One module per command,
`gate.rs` prints the ✓/✗ line with timing, `util.rs` runs external tools.
Gates fail with a non-zero exit; tool-missing errors point to `cargo xtask setup`.

## Commands

| Command | What it does |
|---|---|
| `help` | List commands |
| `quick` | fmt check, budget, sizes, typos, clippy (workspace, all targets) |
| `ci [--fast]` | Every gate below plus summary table; `--fast` skips coverage and dep-age |
| `budget` | Suppression counts vs `quality/budget.toml` (prints "lower budget to N") |
| `sizes` | Code ≤ 250 lines, docs ≤ 150, per `quality/limits.toml` |
| `dep-age` | Locked crates ≥ 14 days old via the crates.io sparse index; `supply-chain/dep-age-allowlist.toml` |
| `fixtures` | Every commit reachable from HEAD, against each parent: a released fixture's files, manifest lines and pin are added once, never changed, deleted or renamed; the tree matches; fails without full git history (`fixtures/history.rs`) |
| `commit-msg <file>` | Conventional Commits header check (used by `.githooks`) |
| `editor` | pnpm install + build, vendor `wa-editor.js` into `crates/ui/vendor`, then `licenses` (Trunk's pre-build hook) |
| `licenses` | `crates/ui/vendor/third-party-licenses.txt` (gitignored): license files of the crates `wa-app`/`wa-ui` link (normal deps, no proc macros, `cargo metadata --offline`), the editor's prod npm packages, fonts, icons; texts equal up to spacing kept once; standard texts in `xtask/licenses/` when a crate ships none |
| `demo` | `editor`, then `trunk serve --features demo` on :8080 |
| `shots [--only NAME]` | Headless Chrome screenshots from `crates/ui/shots.toml` to `target/shots/` |
| `android build\|install\|run\|shot NAME` | Debug APK, adb install, emulator `wa_phone`, screenshot |
| `android release --ks PATH [--alias NAME]` | Signed aarch64 release APK at `target/android/writer-aid.apk`; apksigner asks for the password, the keystore must be outside the repo; unverified output is deleted on every failure |
| `android install-release` | `adb install -r` of exactly that APK; never uninstalls (`install` only picks debug APKs) |
| `bump X.Y.Z` | Clean tree only; version above the current one; sets `Cargo.toml`, `Cargo.lock`, `tauri.conf.json`; moves `## Unreleased` entries under `## X.Y.Z — date`; on a new branch `release/vX.Y.Z`, commits `chore(release): vX.Y.Z`; merging that PR tags and releases (`tag-release.yml`) |
| `setup` | Set `core.hooksPath`, check tool versions from `quality/tools.toml` |
| `tokens` | Design tokens (owned by the design agent) |

## What `ci` runs

```mermaid
flowchart TD
    A[fmt] --> B[clippy native]
    B --> C[clippy wasm32 wa-ui]
    C --> D[budget]
    D --> E[sizes]
    E --> E2[fixtures]
    E2 --> F[typos]
    F --> G[docs -D warnings]
    G --> H[nextest ci profile]
    H --> I[doctests]
    I --> J[deny]
    J --> K[vet]
    K --> L[shear]
    L --> M[editor check + test]
    M --> N{--fast?}
    N -- no --> O[coverage llvm-cov]
    O --> P[dep-age]
    N -- yes --> Q[zizmor]
    P --> Q
    Q --> R[summary table, exit code]
```

All gates run even after a failure. Cargo gates set `CARGO_BUILD_WARNINGS=deny`.
`vet` and `zizmor` skip with a warning when `supply-chain/` or `.github/` is absent.

## Rules for editing xtask

- Same lints as the app crates: no `unwrap`, indexing, `as`, `println!`, `process::exit`.
- Print with `util::say`/`util::warn`; write files with `util::write_atomic`.
- Add a gate as `fn() -> Result<Verdict, Failure>` and list it in `ci.rs`.
- Budget scanning of Rust ignores comments and string contents (`budget_rust.rs`).
- xtask runs on Linux (CI and the owner's machine); `cross-platform.yml` leaves it out.
  It still builds on Windows and macOS, and must: release packages run `cargo xtask editor`
  (Trunk's hook) on every desktop runner. `cmd("pnpm")` runs `pnpm.cmd` on Windows.
- Config: `.config/nextest.toml`, `.cargo/mutants.toml`, `typos.toml`, `quality/tools.toml`.
