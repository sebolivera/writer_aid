//! Tauri glue: plugins, the `call` command, native folder pickers, events, app lifecycle.
//!
//! The opener and dialog plugins are used from Rust only; the UI gets no permission for them.

mod web;

use std::sync::Arc;

use serde_json::Value;
use tauri::plugin::TauriPlugin;
use tauri::{AppHandle, Emitter as _, Manager as _, RunEvent, Wry};
use wa_api::{ApiError, Call as _, DropboxBegin, OpenDropboxConsole, PickFolder, Request};

use crate::fence::Fence;
use crate::paths::Paths;
use crate::session::{Event, Notify, SessionManager};
use crate::timers;

/// What the shell hands to Tauri to manage.
struct Shell {
    manager: Arc<SessionManager>,
}

/// Builds the app and runs it until it exits.
pub(crate) fn run() {
    let builder = tauri::Builder::default()
        .plugin(log_plugin())
        .plugin(
            tauri_plugin_opener::Builder::new()
                .open_js_links_on_click(false)
                .build(),
        )
        .plugin(tauri_plugin_dialog::init())
        .setup(setup)
        .invoke_handler(tauri::generate_handler![call]);
    match watch_background(builder).build(context()) {
        Ok(app) => app.run(|handle, event| {
            if matches!(event, RunEvent::Exit)
                && let Some(shell) = handle.try_state::<Shell>()
            {
                shell.manager.shutdown();
            }
        }),
        Err(err) => log::error!("the app could not start: {err}"),
    }
}

/// The context generated from `tauri.conf.json` and the capabilities.
#[expect(
    clippy::disallowed_methods,
    clippy::disallowed_types,
    clippy::large_stack_frames,
    reason = "tauri::generate_context! expands to std::process::exit, a HashMap and a big closure"
)]
fn context() -> tauri::Context<Wry> {
    tauri::generate_context!()
}

/// Logs to stdout on desktop and to logcat on Android. Messages never carry writing.
fn log_plugin() -> TauriPlugin<Wry> {
    tauri_plugin_log::Builder::new()
        .clear_targets()
        .target(tauri_plugin_log::Target::new(
            tauri_plugin_log::TargetKind::Stdout,
        ))
        .level(log::LevelFilter::Info)
        .level_for("ureq", log::LevelFilter::Warn)
        .level_for("rustls", log::LevelFilter::Warn)
        .build()
}

/// Turns off core dumps, then opens the session manager on this build's data folder and
/// starts its threads.
///
/// Windows: the local folder (`%LOCALAPPDATA%`), never the roaming one, which a roaming
/// profile copies to a server and to every PC the writer signs in to. Elsewhere both are
/// the same folder.
fn setup(app: &mut tauri::App) -> Result<(), Box<dyn std::error::Error>> {
    crate::hardening::no_core_dumps();
    let fence = Fence::current();
    let app_data = if cfg!(windows) {
        app.path().app_local_data_dir()?
    } else {
        app.path().app_data_dir()?
    };
    let root = fence.data_root(&app_data);
    let handle = app.handle().clone();
    let notify: Notify = Box::new(move |event| emit(&handle, &event));
    let manager = Arc::new(SessionManager::start(
        Paths::within(app_data, root),
        fence,
        notify,
    )?);
    timers::spawn(&manager);
    if !app.manage(Shell { manager }) {
        log::warn!("the session manager was already set up");
    }
    web::open_windows(app)?;
    log::info!("Writer Aid started ({fence:?} build)");
    Ok(())
}

/// Forwards an event to the webview as `session` or `sync`.
fn emit(app: &AppHandle, event: &Event) {
    let sent = match event {
        Event::Session(status) => app.emit("session", status),
        Event::Sync(status) => app.emit("sync", status),
    };
    if let Err(err) = sent {
        log::warn!("the UI could not be notified: {err}");
    }
}

/// The single entry point for every UI call (see `wa-api`); runs off the main thread.
#[tauri::command]
async fn call(app: AppHandle, request: Request) -> Result<Value, ApiError> {
    tauri::async_runtime::spawn_blocking(move || answer(&app, request))
        .await
        .map_err(|_err| ApiError::Unsupported("the call was interrupted".to_owned()))?
}

/// Answers one call: folder pickers first, then the session manager.
fn answer(app: &AppHandle, request: Request) -> Result<Value, ApiError> {
    if request.name == PickFolder::NAME {
        let call = wa_api::decode_args::<PickFolder>(&request)?;
        return wa_api::encode_reply::<PickFolder>(&folders::choose(app, &call.title)?);
    }
    let manager = app
        .try_state::<Shell>()
        .map(|shell| Arc::clone(&shell.manager))
        .ok_or_else(|| ApiError::Unsupported("the app is still starting".to_owned()))?;
    let request = folders::prepare(app, request)?;
    if request.name == OpenDropboxConsole::NAME {
        web::open_console(app)?;
        return wa_api::encode_reply::<OpenDropboxConsole>(&());
    }
    let begin = request.name == DropboxBegin::NAME;
    let reply = manager.handle(request)?;
    if begin {
        web::open_sign_in(app, &reply)?;
    }
    Ok(reply)
}

/// Locks when the app stays in the background (mobile only).
#[cfg(mobile)]
fn watch_background(builder: tauri::Builder<Wry>) -> tauri::Builder<Wry> {
    builder.on_window_event(|window, event| {
        let Some(shell) = window.try_state::<Shell>() else {
            return;
        };
        if matches!(event, tauri::WindowEvent::Suspended) {
            shell.manager.backgrounded();
        } else if matches!(event, tauri::WindowEvent::Resumed) {
            shell.manager.foregrounded();
        }
    })
}

/// Desktops have no background state.
#[cfg(not(mobile))]
const fn watch_background(builder: tauri::Builder<Wry>) -> tauri::Builder<Wry> {
    builder
}

/// Folder calls: a native picker on desktop for an empty path; unsupported on mobile.
mod folders {
    use tauri::AppHandle;
    use wa_api::{ApiError, Call as _, ConnectFolder, ExportToFolder, ImportFromFolder, Request};

    /// The request with an empty folder path replaced by the folder the writer picks.
    #[cfg(desktop)]
    pub(super) fn prepare(app: &AppHandle, request: Request) -> Result<Request, ApiError> {
        match request.name.as_str() {
            ConnectFolder::NAME
                if wa_api::decode_args::<ConnectFolder>(&request)?
                    .path
                    .is_empty() =>
            {
                Request::new(&ConnectFolder { path: pick(app)? })
            },
            ExportToFolder::NAME => {
                let mut call = wa_api::decode_args::<ExportToFolder>(&request)?;
                if !call.path.is_empty() {
                    return Ok(request);
                }
                call.path = pick(app)?;
                Request::new(&call)
            },
            ImportFromFolder::NAME => {
                let mut call = wa_api::decode_args::<ImportFromFolder>(&request)?;
                if !call.path.is_empty() {
                    return Ok(request);
                }
                call.path = pick(app)?;
                Request::new(&call)
            },
            _ => Ok(request),
        }
    }

    /// Android has no folder paths to offer yet.
    #[cfg(mobile)]
    pub(super) fn prepare(_app: &AppHandle, request: Request) -> Result<Request, ApiError> {
        let folder_calls = [
            ConnectFolder::NAME,
            ExportToFolder::NAME,
            ImportFromFolder::NAME,
        ];
        if folder_calls.contains(&request.name.as_str()) {
            return Err(ApiError::Unsupported(
                "folders are not available on this device yet".to_owned(),
            ));
        }
        Ok(request)
    }

    /// A folder from the native picker, or an error when the writer cancels.
    #[cfg(desktop)]
    fn pick(app: &AppHandle) -> Result<String, ApiError> {
        choose(app, "Choose a folder")?
            .ok_or_else(|| ApiError::Invalid("no folder was chosen".to_owned()))
    }

    /// Shows the native folder picker; `None` when cancelled. Blocks this worker thread,
    /// never the main one.
    #[cfg(desktop)]
    pub(super) fn choose(app: &AppHandle, title: &str) -> Result<Option<String>, ApiError> {
        use tauri_plugin_dialog::DialogExt as _;
        let invalid = |reason: &str| ApiError::Invalid(reason.to_owned());
        let Some(picked) = app.dialog().file().set_title(title).blocking_pick_folder() else {
            return Ok(None);
        };
        let path = picked
            .into_path()
            .map_err(|_err| invalid("that folder cannot be used"))?;
        path.to_str()
            .map(|path| Some(path.to_owned()))
            .ok_or_else(|| invalid("that folder's name cannot be used"))
    }

    /// Android has no folder picker yet.
    #[cfg(mobile)]
    pub(super) fn choose(_app: &AppHandle, _title: &str) -> Result<Option<String>, ApiError> {
        Err(ApiError::Unsupported(
            "folders are not available on this device yet".to_owned(),
        ))
    }
}
