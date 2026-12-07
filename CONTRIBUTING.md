# Contributing

Writer Aid is a personal project. Issues (bugs, ideas) are welcome; please open one before a
pull request, as features outside the author's own writing needs may be declined.
Security problems: [SECURITY.md](SECURITY.md), never a public issue.

Read [AGENTS.md](AGENTS.md) first (golden rules, map). Develop only on synthetic vaults: `cargo xtask demo`.

## Add a feature in 5 steps

```mermaid
flowchart LR
    A["1 API call in wa-api"] --> B["2 Handler in wa-workspace (or wa-app)"]
    B --> C["3 UI in wa-ui"]
    C --> D["4 Tests next to the code"]
    D --> E["5 Docs, backlog tick, budget"]
```

| Step | Do | Recipe |
|---|---|---|
| 1 | Add a `Call` struct with `NAME` and a typed `Reply` | [add a call](docs/guides/add-a-call.md) |
| 2 | Answer it in `wa-workspace`; vault, sync and settings calls go in `wa-app` | [overview](docs/architecture/overview.md) |
| 3 | Screen or widget in `wa-ui`; the UI only sends calls | [crates/ui guide](crates/ui/AGENTS.md) |
| 4 | Unit tests beside the code; property tests for invariants; run `cargo xtask shots` for UI | |
| 5 | Update the crate's `AGENTS.md` and any affected doc; tick the item in `docs/plan/`; adjust `quality/budget.toml` only with a reason | |

Other recipe: [add a page kind](docs/guides/add-a-page-kind.md).

## Gates

| Command | When |
|---|---|
| `cargo xtask quick` | before every commit (also run by the git hook) |
| `cargo xtask ci` | before a pull request; runs lints, tests, sizes, budget, dep-age, deny, vet |

Limits: code files 250 lines, docs 150, functions 50. `#[allow]` is banned; `#[expect(lint, reason = "...")]` costs budget. A new dependency needs an [ADR](docs/adr/0007-dependency-policy.md), must be at least 14 days old, and crates.io only.

Enable hooks once: `git config core.hooksPath .githooks`.

## Commit convention

[Conventional Commits](https://www.conventionalcommits.org/): `type(scope): summary`, checked by the commit-msg hook.

| Type | Use |
|---|---|
| `feat`, `fix` | behaviour changes |
| `docs`, `test`, `refactor`, `perf` | no behaviour change (or perf only) |
| `build`, `ci`, `chore` | tooling, dependencies, housekeeping |

Scope is a crate or area: `feat(vault): recovery phrase`. Breaking changes add `!`.

## Definition of done

- [ ] `cargo xtask ci` passes.
- [ ] Touched crate `AGENTS.md` and affected docs updated, within size limits.
- [ ] UI change: `cargo xtask shots` reviewed (phone and desktop, light and dark).
- [ ] Backlog item ticked in `docs/plan/`.
- [ ] No real writing, titles or passphrases in code, tests, logs or fixtures.
