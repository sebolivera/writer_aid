//! Remembers where the writer is (`bridge.last_open`), at most once every few seconds, so
//! the next session can resume there.

use core::cell::RefCell;
use core::time::Duration;

use leptos::prelude::set_timeout;
use leptos::task::spawn_local;
use wa_api::{ApiError, SetLastOpen};
use wa_domain::PageId;

use crate::state::AppState;

/// How long a cursor position waits before it is sent; later ones replace it meanwhile.
const DELAY: Duration = Duration::from_secs(3);

thread_local! {
    static PENDING: RefCell<Option<SetLastOpen>> = const { RefCell::new(None) };
}

/// Notes that the cursor of page `page` is at byte `cursor`; sent after a short pause.
pub fn remember(app: AppState, page: PageId, cursor: u32) {
    let first = PENDING.with(|slot| {
        slot.try_borrow_mut().is_ok_and(|mut slot| {
            let idle = slot.is_none();
            *slot = Some(SetLastOpen { page, cursor });
            idle
        })
    });
    if first {
        set_timeout(move || flush(app), DELAY);
    }
}

/// Sends the newest position now, if one waits.
pub fn flush(app: AppState) {
    let pending = PENDING.with(|slot| slot.try_borrow_mut().ok()?.take());
    if let Some(call) = pending {
        spawn_local(async move {
            let _sent: Result<(), ApiError> = app.call(&call).await;
        });
    }
}
