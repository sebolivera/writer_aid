//! The months of the calendar form: a name and a day count each, in order.

use leptos::prelude::{
    AddAnyAttr, AriaAttributes, ClassAttribute, CollectView, ElementChild, Get, GlobalAttributes,
    IntoView, Memo, OnAttribute, PropAttribute, Update, With, component, event_target_value, view,
};

use super::Editing;
use super::form::{MonthRow, twelve};
use crate::components::{Button, ButtonStyle, IconButton};

/// The month rows, with Add and Remove.
#[component]
pub fn Months(
    /// The screen's state.
    editing: Editing,
) -> impl IntoView {
    let count = Memo::new(move |_| editing.form.with(|form| form.months.len()));
    let rows = move || (0..count.get()).map(|at| row(editing, at)).collect_view();
    let add = move |_| {
        editing.form.update(|form| {
            let number = form.months.len() + 1;
            form.months.push(MonthRow {
                name: format!("Month {number}"),
                days: "30".to_owned(),
                ..MonthRow::default()
            });
        });
    };
    let start = move |_| editing.form.update(|form| form.months = twelve());
    view! {
        <section class="wa-calendar__months">
            <h2 class="wa-calendar__heading">"Months"</h2>
            {move || (count.get() == 0).then(|| view! {
                <p class="wa-calendar__note">"No months: days read “Day 1”, “Day 2”…"</p>
                <Button variant=ButtonStyle::Tonal icon="add" on:click=start>"Start with twelve months"</Button>
            })}
            <ol class="wa-calendar__rows">{rows}</ol>
            {move || (count.get() > 0).then(|| view! {
                <Button variant=ButtonStyle::Text icon="add" on:click=add>"Add a month"</Button>
            })}
        </section>
    }
}

/// Month `at`: its name, its days and a Remove button.
fn row(editing: Editing, at: usize) -> impl IntoView {
    let read = move |pick: fn(&MonthRow) -> String| {
        move || {
            editing
                .form
                .with(|form| form.months.get(at).map_or_default(pick))
        }
    };
    let write = move |pick: fn(&mut MonthRow) -> &mut String| {
        move |event| {
            let typed = event_target_value(&event);
            editing.form.update(|form| {
                if let Some(month) = form.months.get_mut(at) {
                    *pick(month) = typed;
                }
            });
        }
    };
    let remove = move |_| {
        editing.form.update(|form| {
            if at < form.months.len() {
                form.months.remove(at);
            }
        });
    };
    let number = at + 1;
    view! {
        <li class="wa-calendar__row">
            <input
                class="wa-sheet-field__input wa-calendar__name"
                aria-label=format!("Name of month {number}")
                autocomplete="off"
                prop:value=read(|month| month.name.clone())
                on:input=write(|month| &mut month.name)
            />
            <input
                class="wa-sheet-field__input wa-calendar__days"
                aria-label=format!("Days in month {number}")
                inputmode="numeric"
                autocomplete="off"
                prop:value=read(|month| month.days.clone())
                on:input=write(|month| &mut month.days)
            />
            <span class="wa-calendar__unit">"days"</span>
            <IconButton icon="delete" label=format!("Remove month {number}") on:click=remove />
        </li>
    }
}
