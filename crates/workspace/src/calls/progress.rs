//! `stats.week`, `stats.words`, `bridge.get`, `bridge.set`, `bridge.last_open`, `export.markdown`, `export.compile`.

use wa_api::{ApiError, ExportedFiles};
use wa_domain::{
    BridgeNote, DeviceState, LastOpen, PageId, WeekSummary, compile_manuscript, export_markdown,
    latest_bridge, week_summary,
};

use crate::ctx::Ctx;
use crate::state::State;

/// This week's words, summed over every device.
///
/// The first call after unlock fixes the writer's UTC offset until the next lock, so a
/// session's words never jump days when the clock changes (daylight saving, travel).
pub(crate) fn week(cx: &mut Ctx<'_>, utc_offset_minutes: i32) -> WeekSummary {
    let offset = *cx.state.utc_offset.get_or_insert(utc_offset_minutes);
    let devices: Vec<DeviceState> = cx.state.devices.values().cloned().collect();
    week_summary(&devices, cx.now.day(offset))
}

/// Words in every page outside the trash.
pub(crate) fn words(state: &State) -> u32 {
    state
        .pages
        .values()
        .filter(|page| page.meta.trashed.is_none())
        .fold(0, |sum, page| {
            sum.saturating_add(state.derived.words(page.id))
        })
}

/// The newest bridge note (none if the newest was cleared) and the newest last-open page.
pub(crate) fn bridge(state: &State) -> (Option<BridgeNote>, Option<LastOpen>) {
    let devices: Vec<DeviceState> = state.devices.values().cloned().collect();
    let note = latest_bridge(&devices)
        .filter(|note| !note.text.trim().is_empty())
        .cloned();
    let last = state
        .devices
        .values()
        .filter_map(|device| device.last_open.clone())
        .max_by_key(|open| open.at);
    (note, last)
}

/// Stores this device's answer to "what happens next?"; an empty one hides older notes.
pub(crate) fn set_bridge(
    cx: &mut Ctx<'_>,
    text: String,
    page: Option<PageId>,
) -> Result<(), ApiError> {
    let written = cx.now;
    cx.update_device(|device| {
        device.bridge = Some(BridgeNote {
            text,
            written,
            page,
            extra: wa_domain::Extra::new(),
        });
    })
}

/// Remembers where the writer is on this device.
pub(crate) fn last_open(cx: &mut Ctx<'_>, page: PageId, cursor: u32) -> Result<(), ApiError> {
    cx.state.page(page)?;
    let at = cx.now;
    cx.update_device(|device| {
        device.last_open = Some(LastOpen {
            page,
            cursor,
            at,
            extra: wa_domain::Extra::new(),
        });
    })
}

/// The Markdown export, built in memory.
pub(crate) fn markdown(state: &State) -> ExportedFiles {
    let files = export_markdown(&state.pages)
        .into_iter()
        .map(|file| (file.path, file.content))
        .collect();
    ExportedFiles { files }
}

/// The manuscript under `root` as one document.
pub(crate) fn compile(state: &State, root: PageId) -> Result<String, ApiError> {
    state.page(root)?;
    Ok(compile_manuscript(root, &state.pages))
}
