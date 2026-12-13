//! Text shared from other apps (Android), without Tauri (ADR 0024): filed in the Inbox as
//! captures while unlocked, held in RAM while locked and filed right after the unlock.
//!
//! Held text is never written anywhere: closing the app before unlocking loses it.

use wa_api::{Capture, Request, SharedReport};
use wa_domain::Timestamp;
use zeroize::Zeroizing;

use crate::session::{Inner, Session, SessionManager};

/// Longest text kept, in characters; the rest is cut.
pub(crate) const MAX_CHARS: usize = 100_000;
/// Most texts held while locked; older ones give way.
pub(crate) const MAX_HELD: usize = 50;

/// Texts waiting for an unlock, and how many were filed since the UI last asked.
#[derive(Default)]
pub(crate) struct Shared {
    /// Wiped when dropped.
    held: Vec<Zeroizing<String>>,
    /// Captures filed since the last report.
    filed: u32,
    /// Texts dropped since the last report, here or in the plugin, as too many waited.
    dropped: u32,
}

/// `share.take`: adds `texts` (from the share plugin, which already dropped `dropped`),
/// files what it can, and reports.
pub(crate) fn receive(
    manager: &SessionManager,
    texts: Vec<String>,
    open_capture: bool,
    dropped: u32,
) -> SharedReport {
    let now = manager.clock.now();
    let mut inner = manager.lock();
    inner.shared.dropped = inner.shared.dropped.saturating_add(dropped);
    for text in texts {
        hold(&mut inner.shared, text);
    }
    file_held(&mut inner, now);
    let shared = &mut inner.shared;
    let report = SharedReport {
        filed: core::mem::take(&mut shared.filed),
        held: u32::try_from(shared.held.len()).unwrap_or(u32::MAX),
        dropped: core::mem::take(&mut shared.dropped),
        open_capture,
    };
    drop(inner);
    if report.filed > 0 || report.held > 0 {
        log::info!(
            "shared text: {} filed, {} held until unlock",
            report.filed,
            report.held
        );
    }
    report
}

/// Files every held text as a capture, if the vault is open. Called after each unlock.
pub(crate) fn file_held(inner: &mut Inner, now: Timestamp) {
    let Session::Unlocked(unlocked) = &mut inner.session else {
        return;
    };
    let before = unlocked.workspace.store().pending();
    let mut kept = Vec::new();
    for text in core::mem::take(&mut inner.shared.held) {
        let filed = Request::new(&Capture {
            text: text.as_str().to_owned(),
        })
        .and_then(|request| unlocked.workspace.handle(&request, now));
        match filed {
            Ok(_id) => inner.shared.filed = inner.shared.filed.saturating_add(1),
            Err(_err) => {
                log::warn!("a shared text could not be filed; it stays in memory");
                kept.push(text);
            },
        }
    }
    inner.shared.held = kept;
    if unlocked.workspace.store().pending() != before {
        inner.sync.last_write = Some(now);
    }
}

/// Keeps one text, cut to [`MAX_CHARS`]; blank text is dropped.
fn hold(shared: &mut Shared, text: String) {
    let text = Zeroizing::new(text);
    let trimmed = text.trim();
    if trimmed.is_empty() {
        return;
    }
    let cut: String = trimmed.chars().take(MAX_CHARS).collect();
    if shared.held.len() >= MAX_HELD {
        shared.held.remove(0);
        shared.dropped = shared.dropped.saturating_add(1);
    }
    shared.held.push(Zeroizing::new(cut));
}

#[cfg(test)]
mod tests;
