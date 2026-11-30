# Research: sync, Android and encryption (2026-11-28)

Condensed from the sync/Android/crypto report. Items marked (secondary) were not confirmed in primary sources.

## Remotes compared

| Option | Cost / limits | Android | Provider sees | Risk |
|---|---|---|---|---|
| **Dropbox API, App folder** (v0.1) | 2 GB; API apps likely use 0 of 3 device slots (secondary) | HTTP only | ciphertext + metadata | deleted after 12 months idle; rate limits unpublished |
| **Local folder + Syncthing** (v0.1) | free | needs all-files access or SAF | nothing (P2P) | both devices online; Syncthing-Fork governance churn |
| Koofr WebDAV (v0.2) | 10 GB, no card | HTTP only | ciphertext + metadata | 2-year idle deletion; slow |
| Nextcloud WebDAV (v0.2) | own hardware | HTTP only | you | ops burden |
| Backblaze B2 / S3 (v0.2) | 10 GB, no card | HTTP only | ciphertext + metadata | static keys on device |
| Google Drive | 15 GB | extra Kotlin SDK | ciphertext + metadata | OAuth friction (7-day tokens in Testing) |
| Git hosting | free | heavy | ciphertext + history | poor fit |

Not usable: Proton Drive (no SDK), Cloudflare R2 (card), Filen (3-month idle deletion).

## Dropbox facts

- PKCE for public clients, `S256`, `token_access_type=offline`; no secret in the app. Without `redirect_uri`, Dropbox shows a code to copy: the zero-infrastructure flow we use.
- Development status allows the owner's account only: fine for one user.
- Optimistic concurrency via upload `mode: update(rev)`; changes via `list_folder` cursor / longpoll.
- `dropbox-sdk` 0.21.0 supports PKCE and refresh-token auth but is "not yet official". OpenDAL's Dropbox backend sends a client secret and overwrites blindly.
- With E2EE, provider AI only sees ciphertext. Still visible: object count, sizes, times, IPs.

## Sync model

Immutable, random-id objects; merge in the client (last writer per page or conflict copy); conditional writes only where offered. Works on every remote including Syncthing, which creates `.sync-conflict-*` files that become conflict copies.

## Android

| Topic | Finding | Our choice |
|---|---|---|
| Storage | Syncthing cannot write into app-private dirs; `tauri-plugin-fs` cannot list SAF trees | Vault in app-private storage; Dropbox over HTTP. Syncthing folder is v0.2 (WB-12, all-files access, opt-in) |
| Backup | Tauri template leaves Auto Backup on; `allowBackup=false` misses device transfer on Android 12+ | `dataExtractionRules` for cloud and device-transfer |
| Screen | `FLAG_SECURE` blocks screenshots and content capture; Circle to Search may work without it | on in release, toggle for demos |
| WebView | autofill and content capture off; metrics opt-out meta-data | set in Kotlin shim |
| Keyboard | WebView never sets `IME_FLAG_NO_PERSONALIZED_LEARNING` | v0.2 (WB-08) via wry class extension or patch |
| Install | ADB installs are exempt from developer verification (global rollout from Jan 2027); limited-distribution account is the free fallback (50 devices) | `adb install -r` |

## Encryption design

```mermaid
flowchart LR
    P["passphrase"] -->|"Argon2id"| K["key-encryption key"]
    R["24-word phrase"] -->|"encodes"| M
    K -->|"unwraps"| M["vault key (256-bit)"]
    M -->|"HKDF"| S["page subkey"]
    S -->|"XChaCha20-Poly1305 + AAD"| F["one file per page"]
```

- Random 24-byte nonces are safe across devices without a counter: the reason for XChaCha.
- AAD = vault id + object id + version: swapped or renamed files fail closed.
- Argon2id default m=64 MiB, t=3, p=4 (RFC 9106 second option); calibrate on the phone to 0.5-1.5 s, store params in the header. Enable the `parallel` feature or p>1 buys nothing.
- Padmé padding, 4 KiB floor, hides most size information at <= 12% overhead.
- `age` rejected: 149 vs 27 dependencies, no AAD, per-file scrypt, pre-1.0 ([ADR 0003](../adr/0003-rustcrypto-not-age.md)).
- Key storage: Linux Secret Service is readable by any same-user process, so default to asking for the passphrase per session. Biometric unlock (Keystore key, official plugin 2.5.0) is v0.2 (WB-01) and convenience only.
- Recovery: show phrase once, confirm 3 words, keep two paper copies; also keep a monthly offline ciphertext backup (sync propagates deletions).

## Open items

Verify on a device: Argon2 timing, Dropbox PKCE refresh from Android, Gboard flag behaviour, inotify on shared storage.

## Sources

- [Dropbox OAuth guide](https://docs.dropboxapi.com/dropbox-api/docs/oauth), [detecting changes](https://docs.dropboxapi.com/dropbox-api/docs/detecting-changes)
- [Android developer verification](https://developer.android.com/developer-verification/guides/faq)
- [Auto Backup](https://developer.android.com/identity/data/autobackup), [WebView privacy](https://developer.android.com/guide/webapps/webview-privacy)
- [RFC 9106](https://www.rfc-editor.org/rfc/rfc9106#section-4), [Padmé paper](https://petsymposium.org/popets/2019/popets-2019-0056.php)
- [RustCrypto AEADs](https://github.com/RustCrypto/AEADs), [age spec](https://github.com/C2SP/C2SP/blob/main/age.md)
