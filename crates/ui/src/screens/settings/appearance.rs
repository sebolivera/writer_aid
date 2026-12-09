//! Appearance (theme, editor typeface and size) and Writing (focus mode, typewriter, French,
//! edit lens language).

use leptos::prelude::{
    AddAnyAttr, AriaAttributes, ClassAttribute, ElementChild, GlobalAttributes, IntoView, Signal,
    With, component, view,
};
use wa_api::{EditorFont, LensLanguage, Theme, Typography};

use super::row::{Row, Section, SwitchRow};
use crate::components::{IconButton, IconButtonStyle, Segmented};
use crate::state::use_app;

/// Smallest and largest editor text size offered, in CSS pixels.
const SIZES: (u8, u8) = (12, 32);

/// Theme, typeface with a live preview line, text size.
#[component]
pub fn Appearance() -> impl IntoView {
    let app = use_app();
    let theme = Signal::derive(move || app.settings.with(|s| s.theme));
    let font = Signal::derive(move || app.settings.with(|s| s.editor.font));
    view! {
        <Section id="appearance" title="Appearance">
            <Row title="Theme" stack=true>
                <Segmented
                    label="Theme"
                    options=vec![(Theme::System, "System"), (Theme::Light, "Light"), (Theme::Dark, "Dark")]
                    selected=theme
                    on_select=move |chosen| app.edit_settings(|s| s.theme = chosen)
                />
            </Row>
            <Row title="Editor typeface" stack=true>
                <Segmented
                    label="Editor typeface"
                    options=vec![(EditorFont::Serif, "Serif"), (EditorFont::Sans, "Sans"), (EditorFont::Mono, "Mono")]
                    selected=font
                    on_select=move |chosen| app.edit_settings(|s| s.editor.font = chosen)
                />
                <p class="wa-settings__preview">
                    "The letter had been folded so often that the creases had gone soft, like cloth."
                </p>
            </Row>
            <Row title="Text size" detail="For the editor; the rest follows your system.">
                <TextSize />
            </Row>
        </Section>
    }
}

/// A − / + stepper for the editor text size.
#[component]
fn TextSize() -> impl IntoView {
    let app = use_app();
    let size = move || app.settings.with(|s| s.editor.font_size);
    let step = move |delta: i8| {
        app.edit_settings(|s| {
            s.editor.font_size = s
                .editor
                .font_size
                .saturating_add_signed(delta)
                .clamp(SIZES.0, SIZES.1);
        });
    };
    view! {
        <div class="wa-stepper" role="group" aria-label="Text size">
            <IconButton
                icon="horizontal_rule"
                label="Smaller"
                variant=IconButtonStyle::Outlined
                on:click=move |_| step(-1)
            />
            <span class="wa-stepper__value" aria-live="polite">{move || format!("{} px", size())}</span>
            <IconButton icon="add" label="Larger" variant=IconButtonStyle::Outlined on:click=move |_| step(1) />
        </div>
    }
}

/// Focus mode, typewriter scrolling, French typography and the edit lens language.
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
