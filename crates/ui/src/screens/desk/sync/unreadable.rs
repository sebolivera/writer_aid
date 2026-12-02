//! Files this app could not read: how many, and that they are kept; files the last sync
//! could not reach, by name; and a vault of another version of the app in the sync place,
//! which is left alone.

use leptos::prelude::{
    ClassAttribute, ElementChild, Get, IntoView, RwSignal, Set, With, component, view,
};
use leptos::task::spawn_local;
use wa_api::UnreadableVersions;

use super::super::super::search::kit::count;
use crate::state::use_app;

/// The line about `versions` unreadable ones; none, no line.
pub fn unreadable_line(versions: u32) -> Option<String> {
    let counted = count(
        usize::try_from(versions).unwrap_or(usize::MAX),
        "file could not be read",
        "files could not be read",
    );
    (versions > 0).then(|| format!("{counted}. Nothing was changed or thrown away. Update the app on this device, then look here again."))
}

/// The line about files the last round could not read or write; none, no line.
pub fn failed_line(files: &[String]) -> Option<String> {
    let first = files.first()?;
    let named = match files.len() {
        1 => format!("1 file could not be synced: {first}."),
        many => format!("{many} files could not be synced, such as {first}."),
    };
    Some(format!(
        "{named} It is left as it is on both sides, and everything else syncs. Check that the app may read and write it in the sync place."
    ))
}

/// Said while the sync place also holds a vault of another version of the app.
pub const OTHER_VERSIONS: &str = "Your sync place also holds a vault of another version of Writer Aid. This version leaves it as it is and syncs only its own folder there, v2. Devices with the other version do not see what you write here: update the app on them.";

/// Asks once, when it appears.
#[component]
pub fn Unreadable() -> impl IntoView {
    let app = use_app();
    let versions = RwSignal::new(0);
    let asked = app.call(&UnreadableVersions);
    spawn_local(async move {
        if let Ok(reply) = asked.await {
            versions.set(reply);
        }
    });
    let others = move || {
        app.sync
            .with(|sync| sync.as_ref().is_some_and(|it| it.other_versions))
    };
    let failed = move || {
        app.sync
            .with(|sync| failed_line(&sync.as_ref()?.failed_files))
    };
    view! {
        {move || {
            unreadable_line(versions.get())
                .map(|line| view! { <p class="wa-syncpanel__note">{line}</p> })
        }}
        {move || others().then(|| view! { <p class="wa-syncpanel__note">{OTHER_VERSIONS}</p> })}
        {move || failed().map(|line| view! { <p class="wa-syncpanel__note">{line}</p> })}
    }
}

#[cfg(test)]
mod tests {
    use super::{failed_line, unreadable_line};

    #[test]
    fn files_sync_could_not_reach_are_counted_and_named() {
        assert_eq!(failed_line(&[]), None, "nothing to say");
        let one = failed_line(&["pages/0000000000000000000000000z.wa".to_owned()]).unwrap();
        assert!(
            one.starts_with("1 file could not be synced: pages/0000000000000000000000000z.wa."),
            "{one}"
        );
        assert!(one.contains("everything else"), "{one}");
        let two = ["pages/a.wa".to_owned(), "pages/b.wa".to_owned()];
        let two = failed_line(&two).unwrap();
        assert!(
            two.starts_with("2 files could not be synced, such as pages/a.wa."),
            "{two}"
        );
    }

    #[test]
    fn it_speaks_only_when_needed_and_says_they_are_kept() {
        assert_eq!(unreadable_line(0), None, "nothing to say");
        let line = unreadable_line(2).unwrap_or_default();
        assert!(line.starts_with("2 files"), "{line}");
        assert!(line.contains("Nothing was changed"), "{line}");
    }
}
