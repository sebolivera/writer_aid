//! One finding: its kind and severity, the page, a sentence, the text around the spot,
//! and "Open" and "Hide".

use leptos::prelude::{AddAnyAttr, ClassAttribute, ElementChild, IntoView, component, view};
use wa_api::{Finding, Severity};

use super::hide;
use super::text::{explain, kind_label, open_href, severity_label};
use crate::components::{Button, ButtonStyle, Icon};
use crate::screens::page::text::shown_title;

/// A finding as a card.
#[component]
pub fn FindingCard(
    /// The finding.
    found: Finding,
) -> impl IntoView {
    let (kind, icon) = kind_label(found.kind);
    let badge = match found.severity {
        Severity::Check => "wa-lint__badge wa-lint__badge--check",
        Severity::Info => "wa-lint__badge",
    };
    let (text, href, title) = (explain(&found), open_href(&found), found.page.title.clone());
    let severity = severity_label(found.severity);
    let key = found.key;
    let excerpt = found.excerpt.map(|excerpt| {
        view! {
            <p class="wa-lint__excerpt">
                {excerpt.before}<mark class="wa-hit">{excerpt.found}</mark>{excerpt.after}
            </p>
        }
    });
    view! {
        <article class="wa-lint__card">
            <header class="wa-lint__head">
                <span class="wa-lint__kind"><Icon name=icon />{kind}</span>
                <span class=badge>{severity}</span>
            </header>
            <h2 class="wa-lint__title">{shown_title(&title)}</h2>
            <p class="wa-lint__text">{text}</p>
            {excerpt}
            <div class="wa-lint__actions">
                <a class="wa-btn wa-btn--tonal" href=href>"Open"</a>
                <Button variant=ButtonStyle::Text icon="visibility_off" on:click=move |_| hide(&key)>
                    "Hide"
                </Button>
            </div>
        </article>
    }
}
