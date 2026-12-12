//! The Android Keystore behind fingerprint unlock, through `KeystorePlugin.kt` (ADR 0021).
//!
//! Only Rust calls the plugin; no capability lets the WebView reach it. Desktop builds have
//! no key store: nothing is available and every prompt is
//! [`Refusal::Unavailable`](crate::biometric::Refusal::Unavailable).

#[cfg(target_os = "android")]
pub(super) use self::android::{available, forget, install, unwrap, wrap};
#[cfg(not(target_os = "android"))]
pub(super) use self::desktop::{available, forget, install, unwrap, wrap};

#[cfg(not(target_os = "android"))]
mod desktop {
    use tauri::{AppHandle, Wry};
    use wa_vault::{DeviceSecret, Zeroizing};

    use crate::biometric::Refusal;

    /// No plugin to install.
    pub(in crate::shell) const fn install(builder: tauri::Builder<Wry>) -> tauri::Builder<Wry> {
        builder
    }

    /// Never.
    pub(in crate::shell) const fn available(_app: &AppHandle) -> bool {
        false
    }

    /// No key store.
    pub(in crate::shell) const fn wrap(
        _app: &AppHandle,
        _secret: &DeviceSecret,
    ) -> Result<Vec<u8>, Refusal> {
        Err(Refusal::Unavailable)
    }

    /// No key store.
    pub(in crate::shell) const fn unwrap(
        _app: &AppHandle,
        _wrapped: &[u8],
    ) -> Result<Zeroizing<Vec<u8>>, Refusal> {
        Err(Refusal::Unavailable)
    }

    /// Nothing to delete.
    pub(in crate::shell) const fn forget(_app: &AppHandle) {}
}

#[cfg(target_os = "android")]
mod android {
    use serde::de::DeserializeOwned;
    use serde::{Deserialize, Serialize};
    use tauri::plugin::PluginHandle;
    use tauri::plugin::mobile::PluginInvokeError;
    use tauri::{AppHandle, Manager as _, Wry};
    use wa_vault::{DeviceSecret, Zeroizing};
    use zeroize::Zeroize as _;

    use crate::biometric::{Refusal, hex};

    /// The registered Kotlin plugin.
    struct Keystore(PluginHandle<Wry>);

    #[derive(Deserialize)]
    struct Status {
        available: bool,
    }

    #[derive(Serialize)]
    struct WrapArgs<'a> {
        secret: &'a str,
    }

    #[derive(Deserialize)]
    struct Wrapped {
        wrapped: String,
    }

    #[derive(Serialize)]
    struct UnwrapArgs<'a> {
        wrapped: &'a str,
    }

    /// The unwrapped device secret in hex; wiped when dropped.
    #[derive(Deserialize)]
    struct Unwrapped {
        secret: String,
    }

    impl Drop for Unwrapped {
        fn drop(&mut self) {
            self.secret.zeroize();
        }
    }

    /// Registers `KeystorePlugin.kt` as the plugin `keystore`.
    pub(in crate::shell) fn install(builder: tauri::Builder<Wry>) -> tauri::Builder<Wry> {
        let plugin = tauri::plugin::Builder::<Wry, ()>::new("keystore")
            .setup(|app, api| {
                let handle = api.register_android_plugin("dev.writeraid.app", "KeystorePlugin")?;
                if !app.manage(Keystore(handle)) {
                    log::warn!("the keystore plugin was already set up");
                }
                Ok(())
            })
            .build();
        builder.plugin(plugin)
    }

    /// Whether a strong biometric is enrolled.
    pub(in crate::shell) fn available(app: &AppHandle) -> bool {
        run::<Status, ()>(app, "status", ()).is_ok_and(|status| status.available)
    }

    /// Wraps `secret` behind a fingerprint with a new Keystore key.
    pub(in crate::shell) fn wrap(
        app: &AppHandle,
        secret: &DeviceSecret,
    ) -> Result<Vec<u8>, Refusal> {
        let text = Zeroizing::new(hex::encode(secret.as_bytes()));
        let reply: Wrapped = run(app, "wrap", WrapArgs { secret: &text })?;
        let bytes = hex::decode(&reply.wrapped).map_err(|_err| Refusal::Unavailable)?;
        Ok(bytes.to_vec())
    }

    /// Unwraps the device secret after a fingerprint.
    pub(in crate::shell) fn unwrap(
        app: &AppHandle,
        wrapped: &[u8],
    ) -> Result<Zeroizing<Vec<u8>>, Refusal> {
        let text = hex::encode(wrapped);
        let reply: Unwrapped = run(app, "unwrap", UnwrapArgs { wrapped: &text })?;
        hex::decode(&reply.secret).map_err(|_err| Refusal::Unavailable)
    }

    /// Deletes the Keystore key.
    pub(in crate::shell) fn forget(app: &AppHandle) {
        if run::<(), ()>(app, "forget", ()).is_err() {
            log::warn!("the fingerprint key could not be deleted");
        }
    }

    /// Runs one plugin command; blocks this worker thread, never the main one.
    fn run<T: DeserializeOwned, A: Serialize>(
        app: &AppHandle,
        command: &str,
        args: A,
    ) -> Result<T, Refusal> {
        let keystore = app.try_state::<Keystore>().ok_or(Refusal::Unavailable)?;
        keystore
            .0
            .run_mobile_plugin(command, args)
            .map_err(|err| match err {
                PluginInvokeError::InvokeRejected(rejected) => rejected
                    .code
                    .and_then(|code| serde_json::from_value(code.into()).ok())
                    .unwrap_or(Refusal::Unavailable),
                _ => Refusal::Unavailable,
            })
    }
}
