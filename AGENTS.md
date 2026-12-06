# Writer Aid — guide for AI agents and humans

Personal writing app (chapters, drafts, notes, character sheets, wiki) for desktop and Android.
Rust everywhere, except one small TypeScript module wrapping the CodeMirror editor.

## Golden rules

1. **Never touch real writing.** The writer's vault lives outside this repo, encrypted.
   Develop and test with synthetic vaults only (`cargo xtask demo`, test fixtures).
   Never open the app's real data folder, a Dropbox `Apps/` folder, or `*.wa` files you did not create.
2. **No plaintext on disk.** Decrypted text exists only in RAM. Logs, errors and panics
   never contain writing, titles or passphrases.
3. **Small and documented.** Code files ≤ 250 lines, docs ≤ 150 lines, functions ≤ 50 lines.
   Every public item has a short doc comment saying *what*, not *how*.
   No inline `//` comments unless something is genuinely surprising.
4. **Suppressions cost budget.** `#[allow]` is banned. Use `#[expect(lint, reason = "…")]`
   and raise `quality/budget.toml` in the same change; the gate fails otherwise.
5. **New dependency = ADR.** crates.io only, ≥ 14 days old (Cargo refuses younger versions),
   license allowed by `deny.toml`, recorded in `supply-chain/` (cargo-vet).
6. **Never break a vault.** Before changing anything that is stored, follow
   [this guide](docs/guides/change-the-vault-format.md) ([ADR 0014](docs/adr/0014-vault-format-2.md)).
   Golden fixtures are only ever added.
7. **One writer per file.** Never add a file two devices would both edit.
   See [data model](docs/architecture/data-model.md).

## Map

| Path | What lives there | Guide |
|---|---|---|
| `crates/domain` | Pure types: page, kind, link, rank, markers, stats | [AGENTS](crates/domain/AGENTS.md) |
| `crates/vault` | Encryption, keyslots, recovery phrase, file layout | [AGENTS](crates/vault/AGENTS.md) |
| `crates/sync` | Sync engine, remotes (folder, Dropbox) | [AGENTS](crates/sync/AGENTS.md) |
| `crates/search` | In-memory fuzzy + full-text index | [AGENTS](crates/search/AGENTS.md) |
| `crates/api` | Typed calls between UI and backend | [AGENTS](crates/api/AGENTS.md) |
| `crates/workspace` | Service layer answering calls | [AGENTS](crates/workspace/AGENTS.md) |
| `crates/app` | Tauri shell: desktop + Android, lock, sync loop | [AGENTS](crates/app/AGENTS.md) |
| `crates/ui` | Leptos UI, design system, demo backend | [AGENTS](crates/ui/AGENTS.md) |
| `editor/` | CodeMirror 6 island (TypeScript) | [AGENTS](editor/AGENTS.md) |
| `design/` | Design tokens, fonts, icons | [README](design/README.md) |
| `xtask/` | Quality gates and dev automation | [AGENTS](xtask/AGENTS.md) |
| `docs/` | Architecture, ADRs, plan & backlog, guides | [index](docs/README.md) |

## Commands

| Task | Command |
|---|---|
| Fast check before a commit | `cargo xtask quick` |
| Everything CI runs | `cargo xtask ci` |
| UI in a browser with demo data | `cargo xtask demo` |
| Desktop app in dev mode | `cargo tauri dev` (run inside `crates/app`) |
| Screenshots for review | `cargo xtask shots` |
| Android debug APK / install | `cargo xtask android build` / `install` |
| Android APK for real vaults / install | `cargo xtask android release --ks PATH` / `install-release` |
| Release a version (then push the tag) | `cargo xtask bump X.Y.Z` — [releases](docs/guides/releases.md) |

## Definition of done

- `cargo xtask ci` passes.
- The touched crate's `AGENTS.md` and any affected doc in `docs/` are up to date.
- UI changes: `cargo xtask shots` run and the screens reviewed (phone + desktop, light + dark).
- The backlog item in `docs/plan/` is ticked.

## Style

- Errors: one `thiserror` enum per crate. `anyhow` only in `xtask`.
- Prefer plain structs, enums and functions. Add a trait only when two real implementations exist.
- Tests sit next to the code (`#[cfg(test)] mod tests`). Property tests for invariants.
- Vocabulary: page, kind, template, binder, wiki, capture, inbox, loose end (TK/comment),
  snapshot, draft freeze, bridge note, remote, conflict copy.
