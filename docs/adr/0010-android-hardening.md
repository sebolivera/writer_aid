# ADR 0010: Android hardening

- **Status:** accepted (2026-11-28), backlog WA-15 and WB-08
- **Context:** Tauri's Android template leaves Auto Backup on; Android assistants, autofill and keyboards can read or learn what is on screen.
- **Decision:** Manifest sets no cloud backup and no device-to-device transfer (`allowBackup=false` plus `dataExtractionRules` for both modes). `FLAG_SECURE` is on in release, with an "allow until next lock" toggle. WebView telemetry opt-out, autofill and content capture off for the WebView. Local vault in app-private storage. Selection menu drops Share/Search/Translate. v0.2: keyboard no-personalised-learning flag (WB-08, via a wry patch). Install with `adb install -r`, which is exempt from Google's 2027 developer verification.
- **Consequences:**
  - Blank recents and no screenshots in release; debug demos can switch it off.
  - A Kotlin `MainActivity` shim is required (insets, flags).
  - Accessibility services and rooted phones remain out of scope.
  - minSdk 29 or higher for an evergreen WebView.
- **Alternatives:** manifest-only `allowBackup=false` (misses device transfer); Play Store distribution (verification, review).
- **Details:** [research](../research/2026-11-sync-crypto.md), [Android guide](../guides/android.md).
