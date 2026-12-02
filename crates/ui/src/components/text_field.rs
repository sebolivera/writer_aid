//! Outlined text fields: one line, a passphrase, or several lines.

use leptos::attr::custom::custom_attribute;
use leptos::html;
use leptos::prelude::{
    AddAnyAttr, AnyView, AriaAttributes, BindAttribute, ClassAttribute, Effect, ElementChild, Get,
    GlobalAttributes, IntoAny, IntoView, MaybeProp, NodeRef, NodeRefAttribute, RwSignal, Signal,
    TextProp, Update, component, view,
};
use wasm_bindgen::{JsCast as _, JsValue};
use web_sys::HtmlElement;

use super::{Icon, IconButton, aria_bool, join, next_id};

/// What a [`TextField`] holds.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum FieldKind {
    /// One line of text.
    #[default]
    Text,
    /// A passphrase: hidden, with a show/hide button, never spell-checked.
    Password,
    /// One line typed exactly, such as a key, code or path: never corrected.
    Exact,
    /// Several lines (a `<textarea>`).
    Multiline,
    /// Several lines of secret words, such as a recovery phrase: no spell check.
    Words,
}

/// An outlined field with a floating label and a support line, red with `error`.
#[component]
pub fn TextField(
    /// The label; it floats above the text once there is some.
    #[prop(into)]
    label: TextProp,
    /// The text, kept in step both ways.
    value: RwSignal<String>,
    /// One line, passphrase, or several lines.
    #[prop(optional)]
    kind: FieldKind,
    /// Help or error text under the field.
    #[prop(optional, into)]
    support: MaybeProp<String>,
    /// Shows the field as an error.
    #[prop(optional, into)]
    error: MaybeProp<bool>,
    /// The id of another element that explains an error.
    #[prop(optional, into)]
    described_by: MaybeProp<String>,
    /// Leading icon name.
    #[prop(optional)]
    icon: Option<&'static str>,
    /// The `autocomplete` hint, such as `off`.
    #[prop(optional)]
    autocomplete: Option<&'static str>,
    /// Focus it when it appears.
    #[prop(optional)]
    autofocus: bool,
    /// Extra classes on the field.
    #[prop(optional)]
    class: &'static str,
) -> impl IntoView {
    let field = NodeRef::<html::Div>::new();
    let shown = RwSignal::new(false);
    let invalid = Signal::derive(move || error.get().unwrap_or(false));
    let support_id = next_id("support");
    let control = Control {
        kind,
        value,
        shown,
        invalid,
        support,
        described_by,
        autocomplete,
    };
    if autofocus {
        Effect::new(move |_| focus_input(field.get()));
    }
    view! {
        <div class=join("wa-field", class) class:wa-field--error=move || invalid.get() node_ref=field>
            <label class="wa-field__box">
                {icon.map(|name| view! { <Icon name=name /> })}
                {control.view(support_id.clone())}
                <span class="wa-field__label">{move || label.get()}</span>
                {(kind == FieldKind::Password).then(|| view! {
                    <IconButton
                        icon=move || if shown.get() { "visibility_off" } else { "visibility" }
                        label=move || if shown.get() { "Hide text" } else { "Show text" }
                        pressed=shown
                        on:click=move |_| shown.update(|on| *on = !*on)
                    />
                })}
            </label>
            {move || support.get().map(|text| view! {
                <p class="wa-field__support" id=support_id.clone()>{text}</p>
            })}
        </div>
    }
}

/// The input element of a field and what it needs.
#[derive(Clone, Copy)]
struct Control {
    kind: FieldKind,
    value: RwSignal<String>,
    shown: RwSignal<bool>,
    invalid: Signal<bool>,
    support: MaybeProp<String>,
    described_by: MaybeProp<String>,
    autocomplete: Option<&'static str>,
}

impl Control {
    fn view(self, support_id: String) -> AnyView {
        let (kind, value, autocomplete) = (self.kind, self.value, self.autocomplete);
        let invalid = move || aria_bool(self.invalid.get());
        let (support, other) = (self.support, self.described_by);
        let described =
            move || describe(support.get().map(|_text| support_id.clone()), other.get());
        let plain = matches!(kind, FieldKind::Text | FieldKind::Multiline);
        let spellcheck = (!plain).then_some("false");
        let autocapitalize = (!plain).then_some("off");
        let autocorrect = autocapitalize;
        if matches!(kind, FieldKind::Multiline | FieldKind::Words) {
            return view! {
                <textarea
                    {..custom_attribute("autocorrect", autocorrect)}
                    class="wa-field__input"
                    placeholder=" "
                    rows="4"
                    autocomplete=autocomplete
                    spellcheck=spellcheck
                    autocapitalize=autocapitalize
                    aria-invalid=invalid
                    aria-describedby=described
                    bind:value=value
                ></textarea>
            }
            .into_any();
        }
        let hidden = move || kind == FieldKind::Password && !self.shown.get();
        view! {
            <input
                {..custom_attribute("autocorrect", autocorrect)}
                class="wa-field__input"
                placeholder=" "
                type=move || if hidden() { "password" } else { "text" }
                autocomplete=autocomplete
                spellcheck=spellcheck
                autocapitalize=autocapitalize
                aria-invalid=invalid
                aria-describedby=described
                bind:value=value
            />
        }
        .into_any()
    }
}

/// The `aria-describedby` value of the elements that describe a field, if any.
fn describe(support: Option<String>, other: Option<String>) -> Option<String> {
    let ids: Vec<_> = support.into_iter().chain(other).collect();
    (!ids.is_empty()).then(|| ids.join(" "))
}

/// Focuses the input inside a field, once it is in the page.
fn focus_input(field: Option<web_sys::HtmlDivElement>) {
    let input = field
        .and_then(|field| field.query_selector(".wa-field__input").ok().flatten())
        .and_then(|input| input.dyn_into::<HtmlElement>().ok());
    if let Some(input) = input {
        let _focused: Result<(), JsValue> = input.focus();
    }
}

#[cfg(test)]
mod tests {
    use super::describe;

    #[test]
    fn a_field_names_everything_that_describes_it() {
        let id = |text: &str| Some(text.to_owned());
        assert_eq!(describe(None, None), None, "nothing");
        assert_eq!(describe(id("a"), id("b")), id("a b"), "both");
        assert_eq!(describe(None, id("b")), id("b"), "only the error");
    }
}
