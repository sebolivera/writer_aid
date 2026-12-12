//! The story calendar (`/timeline/calendar`): months, weekdays and how years read. Dates
//! are day numbers, so a change here changes how they read, never which day they are.

pub mod form;
pub mod months;
pub mod others;

use leptos::prelude::{
    AddAnyAttr, ClassAttribute, ElementChild, Get, GetUntracked, IntoAny, IntoView, Memo,
    OnAttribute, RwSignal, Set, Update, With, WithUntracked, component, view,
};
use leptos::task::spawn_local;
use wa_api::{CalendarView, GetCalendar, SetCalendar};
use wa_domain::StoryCalendar;

use self::form::Form;
use self::months::Months;
use self::others::Others;
use crate::components::{Button, FieldKind, TextField, TopBar};
use crate::screens::PaneBody;
use crate::state::{AppState, use_app};

/// What the screen holds: the calendar as stored, the form, the other versions.
#[derive(Clone, Copy, Debug)]
pub struct Editing {
    /// The calendar as last loaded or saved: what the form was edited from.
    pub base: RwSignal<StoryCalendar>,
    /// The form.
    pub form: RwSignal<Form>,
    /// What sync kept besides.
    pub view: RwSignal<Option<CalendarView>>,
}

impl Editing {
    /// Shows `view`: the form starts again from its calendar.
    pub fn show(self, view: CalendarView) {
        self.base.set(view.calendar.clone());
        self.form.set(Form::of(&view.calendar));
        self.view.set(Some(view));
    }
}

/// Loads the calendar into `editing`.
pub fn load(app: AppState, editing: Editing) {
    spawn_local(async move {
        match app.call(&GetCalendar).await {
            Ok(view) => editing.show(view),
            Err(error) => app.toasts.error(&error),
        }
    });
}

/// Saves `calendar` over the one the form was edited from.
pub fn save(app: AppState, editing: Editing, calendar: StoryCalendar) {
    let base = editing.base.get_untracked();
    spawn_local(async move {
        match app.call(&SetCalendar { calendar, base }).await {
            Ok(view) => {
                editing.show(view);
                app.toasts.show("Calendar saved.");
            },
            Err(error) => app.toasts.error(&error),
        }
    });
}

/// The calendar screen.
#[component]
pub fn CalendarScreen() -> impl IntoView {
    let app = use_app();
    let editing = Editing {
        base: RwSignal::new(StoryCalendar::default()),
        form: RwSignal::new(Form::default()),
        view: RwSignal::new(None),
    };
    load(app, editing);
    let made = Memo::new(move |_| {
        let base = editing.base.get();
        editing.form.with(|form| form.calendar(&base))
    });
    let preview = move || match made.get() {
        Ok(calendar) => format!("The first day reads “{}”.", calendar.day_name(0)),
        Err(problem) => problem.to_owned(),
    };
    let changed = move || made.with(|made| made.as_ref().ok() != Some(&editing.base.get()));
    let on_save = move |_| {
        if let Ok(calendar) = made.get_untracked() {
            save(app, editing, calendar);
        }
    };
    view! {
        <TopBar title="Story calendar" overline="Timeline" back="/timeline">
            <Button attr:disabled=move || !changed() || made.with(Result::is_err) on:click=on_save>"Save"</Button>
        </TopBar>
        <PaneBody>
            <div class="wa-calendar">
                <Others editing=editing />
                <p class="wa-calendar__note">
                    "Dates are kept as day numbers. Changing the calendar changes how they read, never which day they are. Without months, days read “Day 12”."
                </p>
                {move || match editing.view.get() {
                    Some(_) => view! { <Fields editing=editing /> }.into_any(),
                    None => view! { <p class="wa-calendar__note">"Opening the calendar…"</p> }.into_any(),
                }}
                <p class="wa-calendar__preview" class:wa-calendar__preview--error=move || made.with(Result::is_err)>{preview}</p>
            </div>
        </PaneBody>
    }
}

/// Years, weekdays and months.
#[component]
fn Fields(editing: Editing) -> impl IntoView {
    let field = |pick: fn(&mut Form) -> &mut String| {
        let value = RwSignal::new(
            editing
                .form
                .with_untracked(|form| pick(&mut form.clone()).clone()),
        );
        let sync = move |_| {
            let typed = value.get_untracked();
            editing.form.update(|form| *pick(form) = typed);
        };
        (value, sync)
    };
    let (format, on_format) = field(|form| &mut form.year_format);
    let (first, on_first) = field(|form| &mut form.first_year);
    let (weekdays, on_weekdays) = field(|form| &mut form.weekdays);
    view! {
        <div class="wa-calendar__fields">
            <div on:input=on_format>
                <TextField label="How years read" value=format support="# stands for the number: Year # of the Tide" autocomplete="off" />
            </div>
            <div on:input=on_first>
                <TextField label="Year of the first day" value=first kind=FieldKind::Exact autocomplete="off" />
            </div>
            <div on:input=on_weekdays>
                <TextField label="Days of the week" value=weekdays support="Names separated by commas; leave empty for none" autocomplete="off" />
            </div>
        </div>
        <Months editing=editing />
    }
}
