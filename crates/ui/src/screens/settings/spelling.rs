//! Spelling: which bundled dictionaries check this vault's pages, and the words added on this
//! device.

use leptos::prelude::{AddAnyAttr, IntoView, Signal, With, component, view};
use wa_api::Spelling;

use super::row::{Row, Section};
use crate::components::{Button, ButtonStyle, Segmented};
use crate::state::use_app;

/// The dictionaries to use, and how many words were added (with a way to clear them).
#[component]
pub fn SpellingSection() -> impl IntoView {
    let app = use_app();
    let added = move || app.settings.with(|s| s.editor.dictionary.len());
    let detail = Signal::derive(move || match added() {
        0 => "None yet. Right-click (or long press) an underlined word to add it.".to_owned(),
        1 => "1 word, kept on this device only.".to_owned(),
        n => format!("{n} words, kept on this device only."),
    });
    view! {
        <Section id="spelling" title="Spelling">
            <Row
                title="Dictionaries"
                detail="Checked on this device with bundled dictionaries; your text never leaves it."
                stack=true
            >
                <Segmented
                    label="Spelling dictionaries"
                    options=vec![
                        (Spelling::Off, "Off"),
                        (Spelling::English, "English"),
                        (Spelling::French, "French"),
                        (Spelling::Both, "Both"),
                    ]
                    selected=Signal::derive(move || app.settings.with(|s| s.editor.spelling))
                    on_select=move |chosen| app.edit_settings(|s| s.editor.spelling = chosen)
                />
            </Row>
            <Row title="Added words" detail=detail>
                <Button
                    variant=ButtonStyle::Text
                    attr:disabled=move || added() == 0
                    on:click=move |_| app.edit_settings(|s| s.editor.dictionary.clear())
                >
                    "Clear"
                </Button>
            </Row>
        </Section>
    }
}
