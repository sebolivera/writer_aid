# Android: build, install, sign

```mermaid
flowchart LR
    U["trunk build --release (crates/ui)"] --> R["cargo: libwa_app_lib.so per ABI"]
    R --> G["Gradle (crates/app/gen/android)"] --> A["APK"]
    A -->|"adb install -r"| P["emulator or phone"]
```

Needs `ANDROID_HOME=~/Android/Sdk`, NDK 29.0.14206865 (`NDK_HOME`), `JAVA_HOME=/usr/lib/jvm/temurin-21-jdk`,
the `aarch64-linux-android` and `x86_64-linux-android` targets, and the AVD `wa_phone` (Android 16, x86_64).
The xtask sets the three variables when they are missing. See [getting started](getting-started.md).

## Debug builds on the emulator

| Command | What it does |
|---|---|
| `cargo xtask android build` | UI with `trunk build --release`, then a universal debug APK for x86_64 + aarch64 |
| `cargo xtask android install` | `adb install -r` of the newest **debug** APK under `crates/app/gen/android/app/build/outputs/apk/` |
| `cargo xtask android run` | Boots `wa_phone` if no device is up, installs, launches |
| `cargo xtask android shot NAME` | Screenshot to `target/shots/android-NAME.png` |

Debug builds only open synthetic vaults ([ADR 0009](../adr/0009-dev-vault-fence.md)): everything lives under
`/data/user/0/dev.writeraid.app/dev/`, a new vault gets the demo world, and the privacy shield starts off.
Logs: `adb logcat --pid=$(adb shell pidof dev.writeraid.app)`. Web inspector: `chrome://inspect` (debug only).

## Debug or release?

| | Debug (`build`, `install`, `run`) | Release (`release`, `install-release`) |
|---|---|---|
| Vaults | Synthetic only, in `dev/`; **cannot open or join your real vault** | Real only |
| Signed with | Android's debug key | Your own key |
| Use | Emulator and development | Your phone |

## Release APK for your phone

Create the key once, outside the repository. `keytool` asks for a password: keep it in your
password manager.

```sh
mkdir -p ~/keys
keytool -genkeypair -v -keystore ~/keys/writer-aid.jks -alias writer-aid \
  -keyalg RSA -keysize 4096 -validity 10000
```

On the phone, once: Settings → About phone → tap *Build number* seven times, then Developer
options → *USB debugging*. Plug in, accept the computer's key, and check with `adb devices`.

| Each release | What it does |
|---|---|
| `cargo xtask android release --ks ~/keys/writer-aid.jks` | Locked aarch64 release build, `zipalign -P 16`, `apksigner sign` and `verify`; writes `target/android/writer-aid.apk` (`--alias` if yours is not `writer-aid`) |
| `cargo xtask android install-release` | `adb install -r` of exactly that APK; keeps the app's data |

- `apksigner` asks for the password on the terminal. It is never an argument, variable or file.
- If a debug build (or another key) is installed, the install fails. **Uninstalling deletes the
  phone's vault**, so it never happens automatically: sync first, and check the other device.
- Keep **two offline backups** of the keystore (for example two USB sticks in two places) and its
  password. Android only installs updates signed with the same key.
- Never commit it: `release` refuses a keystore in the repository, and `*.jks` and `*.keystore`
  are git-ignored.
- Then choose **Join my existing vault**: [Dropbox setup](dropbox-setup.md).

Google's developer verification (from 2026, worldwide in 2027) blocks apps of unregistered developers on
certified phones, but installs over `adb` stay allowed ([ADR 0010](../adr/0010-android-hardening.md)).

## Hardening ([ADR 0010](../adr/0010-android-hardening.md))

| Where | What |
|---|---|
| Manifest | `allowBackup=false`, `fullBackupContent=false`, `dataExtractionRules` excluding every domain from cloud backup and device transfer, WebView metrics opt-out, `adjustResize`, only `INTERNET` (androidx adds its app-private, signature-level receiver permission; kept) |
| WebView | Autofill and content capture off, Safe Browsing off (local content only), no Share / Web search / Process text in the selection menu |
| Insets | The WebView ends at the keyboard's top edge (the page shrinks, nothing hides under the keyboard); `--wa-safe-top`, `--wa-safe-bottom`, `--wa-safe-left`, `--wa-safe-right` and `--wa-keyboard-inset` (0) are set on `<html>` in CSS px. The WebView's `env(safe-area-inset-bottom)` stays 0 above the gesture bar: use the variables |
| Back | Tauri's app plugin sends system back to the UI. It closes the top dialog, sheet or menu first. While unlocking or joining it goes to the previous step (from the Dropbox code to the App key; the sign-in is kept), and leaves the app only from Welcome or the locked vault. It stays on the 24 recovery words, during a running create, recover or connect, and on an unfinished join. Elsewhere: go back, else leave the app |
| Lock | The vault locks after 60 s in the background (Rust side); with **Lock sooner**, at once and after 30 s idle |
| Fingerprint | Settings → Security → *Unlock with fingerprint* (passphrase, then a finger). A Keystore key, StrongBox when present, wraps a device secret ([ADR 0023](../adr/0023-fingerprint-unlock.md)). The emulator: enrol a finger in its Settings, then `adb -e emu finger touch 1` |
| Share and shortcut | Share text or a link to *Writer Aid*: it becomes a capture; locked, it waits in memory until the unlock ([ADR 0024](../adr/0024-shared-text-in-memory.md)). Long-press the icon → *New capture*. Emulator: `adb shell am start -a android.intent.action.SEND -t text/plain --es android.intent.extra.TEXT hello dev.writeraid.app` |

## Privacy shield

`FLAG_SECURE` hides the app from screenshots, screen recordings, the recent-apps preview and on-screen
assistants. It follows Settings → Security → *Privacy shield* (`privacy_shield` in
`<data>/[dev/]v2/local/settings.json`; `SETTINGS` in `PrivacyShield.kt`, kept equal to `Paths::settings` by a
test in `paths.rs`). With no settings file yet it is on in release builds and off in debug builds; an
unreadable file turns it on. The activity reads the setting when it comes to the foreground
(and when it leaves), so **a change applies when the app comes back to the foreground**: switch to another
app and back. In debug builds, saving any setting stores the switch as shown; turn it off before taking
screenshots, or they come out black.

## Build hygiene

Gradle builds Tauri's Android library and the plugins' Android projects straight from the cargo registry.
The root `build.gradle.kts` sends their build output to `crates/app/gen/android/build/<module>` and compiles
every module for Java 17. Check after a build: `find ~/.cargo/registry/src -path '*android/build' -type d`
prints nothing. Files under `gen/android` that Tauri regenerates (`generated/`, `tauri.*.gradle*`, jniLibs)
and all build folders are git-ignored; `MainActivity.kt`, `PrivacyShield.kt`, `InsetBridge.kt`, the
manifest, `KeystorePlugin.kt`, `UnlockKey.kt` and `res/xml/data_extraction_rules.xml` are ours and committed.

## Troubleshooting

| Symptom | Fix |
|---|---|
| `beforeBuildCommand ... failed` | The UI does not compile: `cd crates/ui && trunk build --release` shows why |
| `no devices/emulators found` | `cargo xtask android run` boots `wa_phone`; on a phone, accept the USB debugging prompt |
| `INSTALL_FAILED_UPDATE_INCOMPATIBLE` | The installed app has another signature (debug vs release key). Uninstalling deletes its data: sync first |
| Black screenshots or recents | Privacy shield on: switch it off in Settings, then leave the app and come back |
| White screen | `adb logcat` for Rust panics; a stale `crates/ui/dist` from `cargo xtask demo` uses the browser demo backend |
| Gradle run directly fails to read CLI options | The Rust step needs the tauri CLI: build through `cargo xtask android build` |
| `android/build` folders in the registry | Built before the redirect: delete exactly the folders `find` lists |
