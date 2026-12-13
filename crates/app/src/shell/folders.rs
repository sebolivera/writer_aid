//! Folder calls: a native picker on desktop for an empty path; unsupported on mobile.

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
