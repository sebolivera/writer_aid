# ADR 0011: Core-dump guard

- **Status:** accepted (2026-11-29), security review S1
- **Context:** While unlocked, decrypted writing and the vault key live in RAM. A crash with
  core dumps on (or `systemd-coredump`, or Android tombstones of a dumpable process) can write
  that memory to disk in plain text, breaking "no plaintext on disk". A dumpable process can
  also be attached to by any same-user process (`ptrace`).
- **Decision:** At startup on Linux and Android, `hardening::no_core_dumps` sets
  `RLIMIT_CORE` to 0 (soft and hard) and `PR_SET_DUMPABLE` to 0. It uses the safe API of
  `rustix` 1.1.6 (features `std`, `process`), already in `Cargo.lock` through `tempfile` and
  Tauri: a direct dependency of `wa-app` only on those targets, no new package, already vetted
  (`safe-to-deploy` exemption) and allowed by `cargo-deny`. No `unsafe` in our code.
  Android debug builds stay dumpable so the platform debugger works; they only open synthetic
  vaults (ADR 0009). Failures are logged and startup continues.
- **Consequences:**
  - No core files of the app; `gdb -p` or `strace -p` from another process fails
    (attach as root, or start the app under the debugger, which still works).
  - WebView processes are separate and not covered; they never hold the vault key.
  - `libc` directly was the alternative: it needs `unsafe` blocks for `setrlimit` and `prctl`.
- **Alternatives:** documentation only (`ulimit -c 0`; easily forgotten); `memfd_secret` or
  `mlock` for all text (not practical for a WebView app, noted for later).
