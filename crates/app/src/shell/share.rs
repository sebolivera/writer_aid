//! `share.take`: text other apps shared, through `SharePlugin.kt` (Android, ADR 0024).
//!
//! Only Rust calls the plugin; no capability lets the WebView reach it. Desktop builds have
//! no share sheet: `share.take` reports nothing.

use serde_json::Value;
use tauri::AppHandle;
use wa_api::{ApiError, Request, TakeShared};

use crate::session::{SessionManager, reply};
use crate::shared;

#[cfg(target_os = "android")]
pub(super) use self::android::{install, take};
#[cfg(not(target_os = "android"))]
pub(super) use self::desktop::{install, take};

/// Answers `share.take`: takes what the plugin holds and files or holds it.
pub(super) fn answer(
    app: &AppHandle,
    manager: &SessionManager,
    request: &Request,
) -> Result<Value, ApiError> {
    reply(request, |TakeShared| {
        let (texts, open_capture, dropped) = take(app);
        Ok(shared::receive(manager, texts, open_capture, dropped))
    })
}

#[cfg(not(target_os = "android"))]
mod desktop {
    use tauri::{AppHandle, Wry};

    /// No plugin to install.
    pub(in crate::shell) const fn install(builder: tauri::Builder<Wry>) -> tauri::Builder<Wry> {
        builder
    }

    /// Nothing is ever shared.
    pub(in crate::shell) const fn take(_app: &AppHandle) -> (Vec<String>, bool, u32) {
        (Vec::new(), false, 0)
    }
}

#[cfg(target_os = "android")]
mod android {
    use serde::Deserialize;
    use tauri::plugin::PluginHandle;
    use tauri::{AppHandle, Manager as _, Wry};

    /// The registered Kotlin plugin.
    struct Share(PluginHandle<Wry>);

    /// What `SharePlugin.take` hands over.
    #[derive(Deserialize)]
    struct Taken {
        texts: Vec<String>,
        open_capture: bool,
        #[serde(default)]
        dropped: u32,
    }

    /// Registers `SharePlugin.kt` as the plugin `share`.
    pub(in crate::shell) fn install(builder: tauri::Builder<Wry>) -> tauri::Builder<Wry> {
        let plugin = tauri::plugin::Builder::<Wry, ()>::new("share")
            .setup(|app, api| {
                let handle = api.register_android_plugin("dev.writeraid.app", "SharePlugin")?;
                if !app.manage(Share(handle)) {
                    log::warn!("the share plugin was already set up");
                }
                Ok(())
            })
            .build();
        builder.plugin(plugin)
    }

    /// Everything shared since the last call, and whether the shortcut was used.
    pub(in crate::shell) fn take(app: &AppHandle) -> (Vec<String>, bool, u32) {
        let Some(share) = app.try_state::<Share>() else {
            return (Vec::new(), false, 0);
        };
        match share.0.run_mobile_plugin::<Taken>("take", ()) {
            Ok(taken) => (taken.texts, taken.open_capture, taken.dropped),
            Err(_err) => {
                log::warn!("shared text could not be taken");
                (Vec::new(), false, 0)
            },
        }
    }
}
