//! Writing: focus mode, typewriter, rendered Markdown, French typography, edit lens language.

use leptos::prelude::{IntoView, Signal, With, component, view};
use wa_api::{LensLanguage, Markup, Typography};

use super::row::{Row, Section, SwitchRow};
use crate::components::Segmented;
use crate::state::use_app;

/// Focus mode, typewriter scrolling, rendered Markdown, French typography and the edit lens
/// language.
#[component]
pub fn Writing() -> impl IntoView {
    let app = use_app();
    view! {
        <Section id="writing" title="Writing">
            <SwitchRow
                title="Focus mode"
                detail="Dim every paragraph except the one you are writing."
                checked=Signal::derive(move || app.settings.with(|s| s.editor.focus_mode))
                on_toggle=move |on| app.edit_settings(|s| s.editor.focus_mode = on)
            />
            <SwitchRow
                title="Typewriter scrolling"
                detail="Keep the line you are writing in the middle of the screen."
                checked=Signal::derive(move || app.settings.with(|s| s.editor.typewriter))
                on_toggle=move |on| app.edit_settings(|s| s.editor.typewriter = on)
            />
            <RenderedRow />
            <SwitchRow
                title="French typography"
                detail="As you type: «\u{202f}guillemets\u{202f}» and no-break spaces before ;\u{a0}:\u{a0}!\u{a0}?"
                checked=Signal::derive(move || {
                    app.settings.with(|s| s.editor.typography == Typography::French)
                })
                on_toggle=move |on| {
                    app.edit_settings(|s| {
                        s.editor.typography = if on { Typography::French } else { Typography::English };
                    });
                }
            />
            <Row title="Edit lens language" detail="Word lists for repeated and filter words." stack=true>
                <Segmented
                    label="Edit lens language"
                    options=vec![
                        (LensLanguage::Auto, "Auto"),
                        (LensLanguage::English, "English"),
                        (LensLanguage::French, "French"),
                    ]
                    selected=Signal::derive(move || app.settings.with(|s| s.editor.lens_language))
                    on_select=move |chosen| app.edit_settings(|s| s.editor.lens_language = chosen)
                />
            </Row>
        </Section>
    }
}

/// Rendered Markdown on or off (on by default).
#[component]
fn RenderedRow() -> impl IntoView {
    let app = use_app();
    view! {
        <SwitchRow
            title="Rendered Markdown"
            detail="Hide * _ # > and link brackets, except on the line you are editing."
            checked=Signal::derive(move || app.settings.with(|s| s.editor.markup == Markup::Rendered))
            on_toggle=move |on| {
                app.edit_settings(|s| {
                    s.editor.markup = if on { Markup::Rendered } else { Markup::Shown };
                });
            }
        />
    }
}
