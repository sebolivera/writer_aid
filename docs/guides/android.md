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
| `cargo xtask android install` | `adb install -r` of the newest APK under `crates/app/gen/android/app/build/outputs/apk/` |
| `cargo xtask android run` | Boots `wa_phone` if no device is up, installs, launches |
| `cargo xtask android shot NAME` | Screenshot to `target/shots/android-NAME.png` |

Debug builds only open synthetic vaults ([ADR 0009](../adr/0009-dev-vault-fence.md)): everything lives under
`/data/user/0/dev.writeraid.app/dev/`, a new vault gets the demo world, and the privacy shield starts off.
Logs: `adb logcat --pid=$(adb shell pidof dev.writeraid.app)`. Web inspector: `chrome://inspect` (debug only).

## Install on your phone over USB

1. Settings → About phone → tap *Build number* seven times; then Developer options → *USB debugging*.
2. Plug in, accept the computer's key on the phone, check with `adb devices`.
3. `adb install -r writer-aid.apk` (`-r` keeps the app's data).

Google's developer verification (from 2026, worldwide in 2027) blocks apps of unregistered developers on
certified phones, but installs over `adb` stay allowed: keep installing Writer Aid this way
([ADR 0010](../adr/0010-android-hardening.md)).

## Release APK signed with your own key

Release builds open only real vaults, derive keys at full cost and start with the privacy shield on.

```sh
# Once: create the key (asks for a password; keep it in your password manager)
keytool -genkeypair -v -keystore ~/keys/writer-aid.jks -alias writer-aid \
  -keyalg RSA -keysize 4096 -validity 10000
# Each release: build for phones, align, sign, check, install
cd crates/app && cargo tauri android build --apk --target aarch64 -- --locked
APK=gen/android/app/build/outputs/apk/universal/release/app-universal-release-unsigned.apk
BT=~/Android/Sdk/build-tools/37.0.0
$BT/zipalign -f -P 16 4 "$APK" /tmp/wa-aligned.apk
$BT/apksigner sign --ks ~/keys/writer-aid.jks --ks-key-alias writer-aid \
  --out ~/writer-aid.apk /tmp/wa-aligned.apk
$BT/apksigner verify --print-certs ~/writer-aid.apk
adb install -r ~/writer-aid.apk
```

- Keep **two offline backups** of the keystore (for example two USB sticks in two places) and its password.
  Android only installs an update signed with the same key: without it you must uninstall, which deletes
  the phone's copy of the vault.
- Never commit it: `*.jks`, `*.keystore`, `key.properties` and `keystore.properties` are git-ignored.
  Nothing in the repository needs the key; signing happens outside Gradle.

## Hardening ([ADR 0010](../adr/0010-android-hardening.md))

| Where | What |
|---|---|
| Manifest | `allowBackup=false`, `fullBackupContent=false`, `dataExtractionRules` excluding every domain from cloud backup and device transfer, WebView metrics opt-out, `adjustResize`, only `INTERNET` (androidx adds its app-private, signature-level receiver permission; kept) |
| WebView | Autofill and content capture off, Safe Browsing off (local content only), no Share / Web search / Process text in the selection menu |
| Insets | The WebView ends at the keyboard's top edge (the page shrinks, nothing hides under the keyboard); `--wa-safe-top`, `--wa-safe-bottom`, `--wa-safe-left`, `--wa-safe-right` and `--wa-keyboard-inset` (0) are set on `<html>` in CSS px. The WebView's `env(safe-area-inset-bottom)` stays 0 above the gesture bar: use the variables |
| Back | Tauri's app plugin sends system back to the UI: close the sheet, else go back, else leave the app |
| Lock | The vault locks after 60 s in the background (Rust side) |

## Privacy shield

`FLAG_SECURE` hides the app from screenshots, screen recordings, the recent-apps preview and on-screen
assistants. It follows Settings → Security → *Privacy shield* (`privacy_shield` in
`<data>/[dev/]local/settings.json`). With no settings file yet it is on in release builds and off in debug
builds; an unreadable file turns it on. The activity reads the setting when it comes to the foreground
(and when it leaves), so **a change applies when the app comes back to the foreground**: switch to another
app and back. In debug builds, saving any setting stores the switch as shown; turn it off before taking
screenshots, or they come out black.

## Build hygiene

Gradle builds Tauri's Android library and the plugins' Android projects straight from the cargo registry.
The root `build.gradle.kts` sends their build output to `crates/app/gen/android/build/<module>` and compiles
every module for Java 17. Check after a build: `find ~/.cargo/registry/src -path '*android/build' -type d`
prints nothing. Files under `gen/android` that Tauri regenerates (`generated/`, `tauri.*.gradle*`, jniLibs)
and all build folders are git-ignored; `MainActivity.kt`, `PrivacyShield.kt`, `InsetBridge.kt`, the
manifest and `res/xml/data_extraction_rules.xml` are ours and committed.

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
