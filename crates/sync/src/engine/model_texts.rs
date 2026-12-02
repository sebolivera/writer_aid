//! What the model counts as lost: every text, in every place it was written.

use std::collections::{BTreeMap, BTreeSet};

use crate::layout::{self, HEADER};
use crate::testkit::{GONE, Replica, text};

/// A text and the page it is a version of. A conflict file belongs to its page, and a
/// tombstone to one page, whichever of them it is.
pub(super) type Placed = (String, String);

/// The placed text of a file.
pub(super) fn placed(path: &str, bytes: &[u8]) -> Placed {
    let place = layout::shadowed(path).unwrap_or_else(|| path.to_owned());
    let text = text(bytes);
    if text.starts_with(GONE) {
        let label = gone(&place);
        (place, label)
    } else {
        (place, text)
    }
}

/// The text of every tombstone of `place`.
pub(super) fn gone(place: &str) -> String {
    format!("{GONE} {place}")
}

/// The placed texts of `files`, headers aside.
pub(super) fn all(files: &BTreeMap<String, Vec<u8>>) -> impl Iterator<Item = Placed> {
    let objects = files.iter().filter(|(path, _)| *path != HEADER);
    objects.map(|(path, bytes)| placed(path, bytes))
}

/// The placed texts a device holds, also in versions set aside.
pub(super) fn held(device: &Replica) -> Vec<Placed> {
    let aside = device.kept.set_aside();
    let aside = aside.iter().map(|(_, path, bytes)| placed(path, bytes));
    all(&device.files()).chain(aside).collect()
}

/// Which text a writer put in place of which. This never covers other places: editing a
/// copy says nothing about the page it was made of.
#[derive(Default)]
pub(super) struct Edits(BTreeMap<Placed, BTreeSet<String>>);

impl Edits {
    /// A writer who had `old` open replaced it with `new`.
    pub(super) fn add(&mut self, old: Placed, new: String) {
        self.0.entry(old).or_default().insert(new);
    }

    /// Whether `left` still holds exactly this text anywhere, or what a writer replaced it
    /// with. A replacement that is destroyed itself excuses nothing.
    fn is_safe(&self, (place, text): &Placed, left: &BTreeSet<String>) -> bool {
        left.contains(text)
            || self
                .0
                .get(&(place.clone(), text.clone()))
                .is_some_and(|all| {
                    all.iter()
                        .any(|next| self.is_safe(&(place.clone(), next.clone()), left))
                })
    }

    /// A text of `before` that is neither in `after` nor rightly replaced.
    pub(super) fn lost<'a>(
        &self,
        before: &'a BTreeSet<Placed>,
        after: &BTreeSet<Placed>,
    ) -> Option<&'a Placed> {
        let left = after.iter().map(|(_, text)| text.clone()).collect();
        before.iter().find(|it| !self.is_safe(it, &left))
    }
}
