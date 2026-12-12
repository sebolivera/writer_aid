//! Other versions of the calendar that sync kept, when two devices changed it at once:
//! the writer uses one, or throws it away. None is ever dropped silently.

use leptos::prelude::{
    AddAnyAttr, ClassAttribute, CollectView, ElementChild, IntoView, With, component, view,
};
use leptos::task::spawn_local;
use wa_api::{OtherCalendar, TrashPage, UseCalendar};
use wa_domain::{PageId, StoryCalendar};

use super::{Editing, load};
use crate::components::{Button, ButtonStyle, Card, CardStyle};
use crate::state::{AppState, use_app};

/// A card per other version; nothing when there is none.
#[component]
pub fn Others(
    /// The screen's state.
    editing: Editing,
) -> impl IntoView {
    let app = use_app();
    let others = move || {
        editing.view.with(|view| {
            view.as_ref()
                .map_or_else(Vec::new, |view| view.others.clone())
        })
    };
    move || {
        let others = others();
        (!others.is_empty()).then(|| {
            view! {
                <Card variant=CardStyle::Outlined title="Another version of the calendar" icon="sync_problem"
                    subtitle="Kept when two devices changed it at once, or brought by an import or a restore. Nothing changes until you choose.">
                    <div class="wa-calendar__others">
                        {others.into_iter().map(|other| version(app, editing, other)).collect_view()}
                    </div>
                </Card>
            }
        })
    }
}

/// What a version says in one line.
pub fn summary(calendar: &StoryCalendar) -> String {
    let months = match calendar.months.len() {
        0 => "plain days".to_owned(),
        1 => "1 month".to_owned(),
        count => format!("{count} months"),
    };
    format!("{months} · first day “{}”", calendar.day_name(0))
}

fn version(app: AppState, editing: Editing, other: OtherCalendar) -> impl IntoView {
    let OtherCalendar { page, calendar } = other;
    let line = summary(&calendar);
    let take = move |_| use_it(app, editing, page);
    let discard = move |_| throw_away(app, editing, page);
    view! {
        <div class="wa-calendar__other">
            <p class="wa-calendar__note">{line}</p>
            <div class="wa-calendar__actions">
                <Button variant=ButtonStyle::Tonal on:click=take>"Use this one"</Button>
                <Button variant=ButtonStyle::Text on:click=discard>"Discard"</Button>
            </div>
        </div>
    }
}

/// Puts this version in use; the one it replaces stays as another version.
fn use_it(app: AppState, editing: Editing, page: PageId) {
    spawn_local(async move {
        match app.call(&UseCalendar { page }).await {
            Ok(view) => {
                editing.show(view);
                app.toasts
                    .show("That version is in use. The one it replaced is kept below.");
            },
            Err(error) => app.toasts.error(&error),
        }
    });
}

/// Moves the page of another version to the trash (it can come back from there).
fn throw_away(app: AppState, editing: Editing, page: PageId) {
    spawn_local(async move {
        match app.call(&TrashPage { id: page }).await {
            Ok(()) => {
                app.toasts.show("That version is in the trash.");
                load(app, editing);
            },
            Err(error) => app.toasts.error(&error),
        }
    });
}

#[cfg(test)]
mod tests {
    use wa_domain::StoryCalendar;

    use super::summary;

    #[test]
    fn a_version_reads_in_one_line() {
        let plain = StoryCalendar::default();
        assert_eq!(summary(&plain), "plain days · first day “Day 1”");
    }
}
