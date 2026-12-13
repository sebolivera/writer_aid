# Documentation map

Start with the [root README](../README.md) for the pitch, [AGENTS.md](../AGENTS.md) for the rules.

```mermaid
flowchart LR
    R["README"] --> G["guides"]
    R --> A["architecture"]
    A --> D["adr"]
    A --> S["security"]
    P["plan"] --> D
    X["research"] --> D
```

| Area | File | What it answers |
|---|---|---|
| Plan | [ROADMAP](plan/ROADMAP.md) | Phases and status |
| Plan | [v0.1](plan/backlog-v0.1.md), [v0.2](plan/backlog-v0.2.md), [cross-platform](plan/backlog-cross-platform.md), [later](plan/backlog-later.md), [rejected](plan/rejected.md) | What is built, next, maybe, never |
| Architecture | [overview](architecture/overview.md) | Crates, request flow |
| Architecture | [data-model](architecture/data-model.md) | Pages, kinds, links, ranks, tombstones |
| Architecture | [vault-format](architecture/vault-format.md) | Files, keyslots, encryption layout |
| Architecture | [sync](architecture/sync.md) | Engine, remotes, conflicts |
| Security | [threat-model](security/threat-model.md) | What we defend, what we do not |
| Decisions | [adr/](adr/) | ADRs 0001 to 0024 |
| Research | [stack](research/2026-11-stack.md), [tooling](research/2026-11-tooling.md), [sync-crypto](research/2026-11-sync-crypto.md), [feature-debate](research/2026-11-feature-debate.md) | Evidence behind the ADRs |
| Guides | [install](guides/install.md) | Install, first start, the warnings: for friends |
| Guides | [getting-started](guides/getting-started.md) | Set up a Fedora/Nobara machine |
| Guides | [dropbox-setup](guides/dropbox-setup.md) | Connect Dropbox; your own app; register the shared app |
| Guides | [releases](guides/releases.md) | Publish a version; go back to an older one |
| Guides | [dependency updates](guides/dependency-updates.md) | Renovate, the weekly task, security exceptions |
| Guides | [GitHub settings](guides/github-settings.md) | Settings for the public repository: rulesets, Actions, security |
| Guides | [add a call](guides/add-a-call.md), [add a page kind](guides/add-a-page-kind.md), [change the vault format](guides/change-the-vault-format.md), [plain-text backup](guides/plaintext-backup.md), [add a remote](architecture/sync.md), add a screen (in `crates/ui/AGENTS.md`), [Android](guides/android.md) | Recipes for common changes |

## ADR index

| # | Title |
|---|---|
| [0001](adr/0001-tauri-leptos.md) | Tauri 2 + Leptos CSR |
| [0002](adr/0002-codemirror-island.md) | CodeMirror island |
| [0003](adr/0003-rustcrypto-not-age.md) | RustCrypto, not age |
| [0004](adr/0004-one-file-per-page.md) | One file per page |
| [0005](adr/0005-pluggable-remotes-dropbox-first.md) | Pluggable remotes, Dropbox first |
| [0006](adr/0006-material3-ink-theme.md) | Material 3 + Ink theme |
| [0007](adr/0007-dependency-policy.md) | Dependency policy |
| [0008](adr/0008-no-ai-in-app.md) | No AI in the app |
| [0009](adr/0009-dev-vault-fence.md) | Dev-vault fence |
| [0010](adr/0010-android-hardening.md) | Android hardening |
| [0011](adr/0011-core-dump-guard.md) | Core dump guard |
| [0012](adr/0012-missing-is-not-deleted.md) | A missing file is never a deletion |
| [0013](adr/0013-page-lineage.md) | Page lineage |
| [0014](adr/0014-vault-format-2.md) | Vault format 2, and how it may change |
| [0015](adr/0015-plaintext-backup-format.md) | The plain-text backup is a stored format |
| [0016](adr/0016-snapshot-tombstones.md) | Snapshot tombstones: a purge takes the page's snapshots |
| [0017](adr/0017-story-dates-and-calendar.md) | Story dates on a custom calendar |
| [0018](adr/0018-relationship-records.md) | Relationships are records of their own |
| [0019](adr/0019-reading-marks.md) | Reading marks, a record kind of their own |
| [0020](adr/0020-passphrase-change-and-rekey.md) | Real passphrase change: lock other devices (built), re-key (planned) |
| [0021](adr/0021-rendered-markdown.md) | Rendered Markdown is a decoration layer |
| [0022](adr/0022-offline-spelling.md) | Offline spelling with bundled Hunspell dictionaries |
| [0023](adr/0023-fingerprint-unlock.md) | Fingerprint unlock through the Android Keystore |
| [0024](adr/0024-shared-text-in-memory.md) | Shared text waits in memory, never on disk |

## Doc rules

Docs at most 150 lines (ADRs 40). One diagram plus a table beats paragraphs. Mermaid labels with special characters are quoted. Mark v0.2 items clearly.
| Tour | [v0.1 slide deck](tour/index.html) (open in a browser, arrow keys) | What the app looks like, desktop and phone |
