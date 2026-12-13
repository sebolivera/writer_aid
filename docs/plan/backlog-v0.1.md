# Backlog v0.1 — this build

Each item has an acceptance check ("done when"). Tick it in the same change that completes it.

| ID | Item | Done when | ✓ |
|---|---|---|---|
| WA-01 | Quality gates | `cargo xtask ci` runs every gate; a planted `unwrap()` or extra `#[expect]` fails it | ✓ |
| WA-02 | Dev-vault fence | Debug builds refuse to open a vault not marked synthetic | ✓ |
| WA-03 | Vault | Create/unlock with passphrase or 24 words; tampering fails closed; no plaintext in app dirs | ✓ |
| WA-04 | Lock | Lock button and idle timeout wipe keys, flush edits, return to unlock screen | ✓ |
| WA-05 | Binder | Book › Part › Chapter › Scene tree, status dots, synopsis, move/indent, trash; one file per change | ✓ |
| WA-06 | Editor | CodeMirror, focus column, TK and `%%comment%%` styling, autosave survives force-kill | ✓ |
| WA-07 | Thumb bar | Phone bar above keyboard: undo, em-dash, quotes, italics, TK, link | ✓ |
| WA-08 | Wiki & sheets | Character/Place/Lore/Note templates with fields; `[[` autocomplete; id links survive renames; backlinks | ✓ |
| WA-09 | Drafts | Snapshot a page, freeze "Draft N" for the manuscript, restore | ✓ |
| WA-10 | Capture & inbox | Capture in ≤ 2 taps; file into a page later | ✓ |
| WA-11 | Find | Fuzzy quick switcher with create-on-miss, full text, "Loose ends" list; < 100 ms on 1,000 pages | ✓ |
| WA-12 | Sync | Folder + Dropbox remotes, status chip; two-replica property test converges, losing nothing | ✓ |
| WA-13 | Return ritual | "What happens next?" on stop, shown next session on any device; words today · days this week | ✓ |
| WA-14 | Export | Obsidian-compatible Markdown folder + compiled manuscript `.md` | ✓ |
| WA-15 | Privacy shield | Android: no backup/device transfer, FLAG_SECURE toggle, no WebView telemetry/autofill | ✓ |
| WA-16 | Themes | Light/dark/system, editor font and size | ✓ |
| WA-17 | Android build | APK installs and runs on the emulator; back button walks sheet → page → home | ✓ |
| WA-18 | Docs | Root + per-crate AGENTS.md, diagrams reviewed, recipes for page kind / remote / screen / call | ✓ |
| WA-19 | Tour | Slide deck with desktop and phone screenshots | ✓ |
| WA-20 | Join an existing vault from a second device | A phone with no vault joins through real Dropbox, unlocks with the same passphrase, and edits travel both ways; a cut join can be finished | ✓ |

## Follow-ups noted during the build

| ID | Item | Why it waits | Effort |
|---|---|---|---|
| WA-F1 | ~~Bump `url` to 2.5.9 (RUSTSEC-2026-0592)~~ | done 2026-12-05 |  |
| WA-F2 | ~~Bump `cookie` to 0.18.3 (RUSTSEC-2026-0594)~~ | done 2026-12-08 (#21) |  |
| WA-F3 | ~~Set `cargo::unused_dependencies` back to `deny`~~ | Done 2026-11-29; nothing unused turned up |  |
| WA-F4 | Bump cargo-deny to ≥ 0.21 | Adds expiry dates on advisory ignores; eligible 2026-11-30 | S |
| WA-F5 | ~~Decide: may security fixes skip the 14-day cooldown?~~ | decided 2026-12-07: high/critical only, dated ([ADR 0007](../adr/0007-dependency-policy.md)) |  |
| WA-F6 | `withGlobalTauri` off; the UI imports the IPC instead of `window.__TAURI__` | Security review: deferred, touches the UI build | M |
| WA-F7 | Agent fence via a Bash deny rule for the real data folder | Security review: the writer's call | S + you |
| WA-F8 | ~~Vault format 2: bind `profile` to the vault key~~ | done 2026-12-01 (ADR 0014) |  |
| WA-F9 | ~~Body saves without a base are gone; `SaveBody` always carries the exact body shown~~ | done 2026-12-01 |  |
