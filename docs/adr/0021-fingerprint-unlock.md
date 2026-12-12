# ADR 0021: Fingerprint unlock through the Android Keystore

- **Status:** accepted (2026-12-12), for backlog item WB-01. Number 0020 is kept for the re-key.
- **Context:** Typing a long passphrase on a phone many times a day pushes toward long
  auto-lock delays. A fingerprint could open the vault, but only if the key it releases is
  held by hardware that demands the fingerprint for each use, and only for as long as the
  passphrase it stands for is still the vault's.
- **Decision:**
  - **Device slot** (`wa_vault::device_slot`): a random 32-byte device secret seals the
    vault key with XChaCha20-Poly1305. Its AAD is the header **stamp**, SHA-256 of vault id,
    profile, key check and every keyslot. A new passphrase (here or synced in), a recovery
    or a new vault key (ADR 0020) changes the stamp, so the slot no longer opens: refused.
  - **Keystore key** (`UnlockKey.kt`): AES-256-GCM in the Android Keystore, StrongBox when the
    phone has one, user authentication on every use (`AUTH_BIOMETRIC_STRONG`, timeout 0),
    invalidated when a fingerprint is enrolled. It wraps the device secret; BiometricPrompt
    unlocks it through a `CryptoObject`, for that one operation.
  - `v2/local/biometric.json` (0600, never synced, no cloud backup) holds the stamp, the
    sealed vault key and the wrapped secret. Without the Keystore key and a finger it opens
    nothing. Forgetting the vault deletes it and the key.
  - Turning it on needs the open vault **and** the passphrase typed again (checked with
    Argon2id) and a fingerprint. The passphrase always works; cancelling, lockout or any
    error leaves the passphrase field. A stale stamp is refused before any prompt; a stale
    slot or an invalidated key is deleted and the writer told to turn it on again.
  - **Quick lock** (`Settings::quick_lock`, shown once fingerprint unlock is on): 30 seconds
    idle, and locked as soon as the app is in the background.
  - **A small Kotlin plugin in the repo** (`KeystorePlugin.kt`), framework APIs only
    (`android.hardware.biometrics`, `android.security.keystore`): no crate, no Maven artifact.
    Only Rust calls it (`run_mobile_plugin`); no capability grants it to the WebView.
- **Consequences:**
  - The device secret crosses JNI as hex in Java strings, which cannot be wiped; it lives
    there for one call. The vault key itself never leaves Rust.
  - Someone who can make the phone accept their finger (enrolled by the owner) can unlock.
    Enrolling a new finger turns the feature off.
  - Desktop: the calls answer `available: false`; the settings hide the switch.
- **Alternatives:** `tauri-plugin-biometric` (official): its `authenticate` answers yes or no
  without binding a Keystore key to the prompt, so the key would have to sit somewhere
  readable without a finger, and it would add a crate plus `androidx.biometric` (ADR 0007);
  storing the passphrase behind the Keystore (it opens the vault on every device and outlives a
  passphrase change); the key without a stamp (survives a passphrase change).
- **Details:** [vault format](../architecture/vault-format.md), [Android guide](../guides/android.md).
