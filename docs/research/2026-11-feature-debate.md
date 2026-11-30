# Research: feature debate (2026-11-28)

Three personas proposed, one skeptic cut. Split: **phone = capture, draft, reread; desktop = structure, revise, compile.** Result: [backlog v0.1](../plan/backlog-v0.1.md), [v0.2](../plan/backlog-v0.2.md), [later](../plan/backlog-later.md), [rejected](../plan/rejected.md).

```mermaid
flowchart LR
    N["Novelist: craft"] --> S["Skeptic: ranks and cuts"]
    W["Worldbuilder: wiki"] --> S
    M["Mobile and security"] --> S
    S --> V1["v0.1"]
    S --> V2["v0.2"]
    S --> X["later / rejected"]
```

## What each persona pushed

| Persona | Core asks | Key bets |
|---|---|---|
| Novelist | Binder (Book > Part > Chapter > Scene), status dots, focus editor, thumb bar, TK markers, inbox, snapshots and drafts | Hemingway's bridge ("What happens next?"), darlings jar, setup/payoff ledger |
| Worldbuilder | Pages by template kind, ID links with aliases, backlinks, filtered search, order on the child, tombstones, nothing derived on disk | Name harvester, scene lens, interview mode |
| Mobile and security | Passphrase and recovery kit, auto-lock, privacy shield, leak-proof manifest, sync chip | Sealed inbox, dev-vault fence |

## Skeptic's verdict

| Decision | Outcome |
|---|---|
| v0.1 | Gates, dev fence, vault, lock, privacy shield, binder, editor and thumb bar, capture and inbox, find, sync (folder, Dropbox), return ritual, export |
| v0.2 | ID links and sheets, biometric unlock, sealed inbox and share target, snapshots view and draft freeze, 3-way merge, corkboard, Syncthing on Android, secure copy, import and EPUB |
| Top bets | 1 Hemingway's bridge (v0.1), 2 dev-vault fence (v0.1), 3 sealed inbox (v0.2: reserve its keyslot now) |
| Slot 14 | Buffer for Android surprises |

## Rejected, and why

| Idea | Reason |
|---|---|
| Built-in AI, cloud grammar | leaks the IP we protect |
| Graph view, maps | effort, procrastination value |
| Facts pinned to chapters | biggest data-model change |
| Canary-trap text variants | corrupts canonical text; paraphrase defeats it |
| Honeyfile | cloud previewers trip it |
| Presence / take-over | heartbeat churn, activity metadata |
| Yes/no biometric gate | stored key works without you |
| Global capture hotkey | no Wayland support |
| zxcvbn, UUIDv7/ULID, `age` | size and dependencies; time leaks; see [ADR 0003](../adr/0003-rustcrypto-not-age.md) |

## Day-one data-model decisions

1. Self-describing pages: random v4 ids, versioned envelope, AAD bound to id and version, JSON that round-trips unknown keys.
2. One writer per file, nothing derived on disk: order on the child, device-owned files for per-device state, tombstones.
3. Keyslots: random vault key under extensible slots (passphrase now; reserved for Keystore and sealed-inbox keys). Recovery phrase encodes the vault key.

Follow-ups: [data-model](../architecture/data-model.md), [ADR 0004](../adr/0004-one-file-per-page.md).

## Threat model input

Cloud provider, phone AI and capture, backups, keyboards and clipboard, coding agents, lost phone, and the likeliest risk of all: losing your own work. See [threat model](../security/threat-model.md).
