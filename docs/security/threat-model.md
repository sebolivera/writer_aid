# Threat model

Goal: nobody but the writer reads the manuscript, wiki or notes, and the writer never loses them.

## Trust boundaries

```mermaid
flowchart LR
    subgraph Device["Device (desktop or phone)"]
        W["WebView: Leptos UI + CodeMirror"]
        B["Rust backend: app, workspace, vault"]
        L[("Local encrypted copy")]
        W <-->|"typed calls only"| B
        B --> L
    end
    B -->|"ciphertext, random names"| R[("Remote: Dropbox App folder or folder")]
    A["Coding agents / other same-user processes"] -.->|"can read files, not keys"| L
    P["Phone OS: assistants, backup, keyboard"] -.-> W
    R -.-> C["Cloud provider and its AI"]
```

Plaintext exists only in the WebView and backend RAM. The WebView has no network access; only the backend talks to the remote.
It may load only the app's own origin (plus the dev server in debug builds), and every new window is refused. Rust opens two Dropbox
pages in the system browser: the sign-in and the fixed App Console. The UI can open nothing and has no opener permission.

## Threats

| Threat | In scope | Mitigation | Residual |
|---|---|---|---|
| Cloud provider, its AI, breach | yes | E2EE before upload, random names, Padmé padding, App-folder scope | provider sees count, sizes, times, IP, account |
| Tampering or rollback at the remote | yes | AEAD with AAD (vault, page, version); failure is closed; a missing file is restored, a missing or foreign `vault.json` stops sync | rollback, same-vault clones, replaced keyslots, races on dumb remotes ([limits](../architecture/sync.md#what-is-not-guaranteed)): keep backups |
| Phone assistants, screenshots, recents | yes | `FLAG_SECURE`, autofill and content capture off | accessibility services, root |
| Google backup, device transfer | yes | no backup, `dataExtractionRules` for both modes | none known |
| Keyboard learning, clipboard history | partly | v0.2: no-learning IME flag, secure copy | Gboard may ignore the flag |
| Coding agents and same-user processes | partly | dev-vault fence, key never in files or env, agents denied vault path, no core dumps, auto-lock | a determined same-user process can read RAM |
| Lost or stolen phone | yes | auto-lock, key wiped on lock, revoke Dropbox token | unlocked and seized device |
| Fingerprint unlock (Android, opt-in) | yes | Keystore key (StrongBox if present) needed for each unlock, dropped when a finger is enrolled; slot bound to the passphrase ([ADR 0021](../adr/0021-fingerprint-unlock.md)); passphrase to turn it on | a finger the phone accepts; a rooted phone |
| Text shared from other apps (Android) | yes | Filed as a capture when unlocked; while locked held in RAM only until the unlock ([ADR 0022](../adr/0022-shared-text-in-memory.md)) | lost if the app is closed first; a memory dump while it waits |
| Weak passphrase | yes | Argon2id (m=64 MiB, t=3), diceware advice | offline guessing on stolen ciphertext |
| Losing the work | yes (likeliest) | 24-word recovery phrase, no deletion by absence ([ADR 0012](../adr/0012-missing-is-not-deleted.md)), keep-both conflicts unless [lineage](../adr/0013-page-lineage.md) proves descent, both passphrases, tombstones, plain-text backup that imports back ([ADR 0015](../adr/0015-plaintext-backup-format.md)) | lost phrase and passphrase: unrecoverable; text whose last copy is gone; devices with older builds ([limits](../architecture/sync.md#what-is-not-guaranteed)) |
| Dropbox sign-in on a locked device | yes | only the PKCE verifier stays (RAM, 10 min, wiped); finishing needs an unlocked vault | a token obtained as the vault locks, or in a join, stays in RAM until unlock |
| Supply chain | yes | [dependency policy](../adr/0007-dependency-policy.md) | zero-day in a trusted crate |
| Logs and panics leaking text | yes | content-free logging rule, tests with canary strings | new code paths |

## What this does NOT protect against

- Malware, a rooted phone or an accessibility spy on an unlocked device.
- A targeted attacker with physical access and time, or who sees you type.
- Someone who obtains both the recovery phrase and the vault.
- Metadata the provider necessarily sees (activity times, sizes, IP).
- Beta-reader leaks after you export plaintext (watermarks are a later idea).
- Anyone who can open a plain-text backup folder: it is not encrypted, by the writer's choice.

## Windows and macOS desktop

- **File permissions.** On Unix, exports are 0600 and their new folders 0700. Windows has
  no such modes: the app keeps its data in `%LOCALAPPDATA%` (never the roaming profile,
  which a server copies), readable only by the user by the profile's default ACLs. An
  export folder the writer picks outside the profile keeps that folder's ACLs: choose one
  inside your user folder.
- **Core dumps.** The ADR 0011 hardening is Linux and Android only. macOS writes no core
  files unless enabled; Windows Error Reporting may keep a crash dump of a crashed app
  (with decrypted text in RAM) under the user's profile. Turn off WER dumps if that matters.
- **Names.** Export and sync names that Windows would read as a device (`CON`), a stream
  (`a:b`) or trims (`name.`) are refused (`fsx::plain_name`); such an export file is skipped.
- **Case.** The disks ignore case by default; vault file names are lowercase ids and export
  names are unique ignoring case, so none collide. Folder checks ignore case there too.

## Related

[ADR 0003](../adr/0003-rustcrypto-not-age.md), [0008](../adr/0008-no-ai-in-app.md), [0009](../adr/0009-dev-vault-fence.md), [0010](../adr/0010-android-hardening.md); [vault format](../architecture/vault-format.md); [research](../research/2026-11-sync-crypto.md).
