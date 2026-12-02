//! How a page made for text typed on a page that is gone looks.

use crate::EditableMeta;

/// The tag of every conflict copy, rescued text included.
pub const CONFLICT_TAG: &str = "conflict";
/// The end of the title of every conflict copy.
pub const COPY_SUFFIX: &str = " (conflict copy)";

/// The details of a page made to keep what was typed for a page that is gone: the same,
/// with [`COPY_SUFFIX`] and the tag [`CONFLICT_TAG`]. The backend and the queue agree on it.
pub fn rescued(meta: &EditableMeta) -> EditableMeta {
    let mut meta = meta.clone();
    meta.title.push_str(COPY_SUFFIX);
    if !meta.tags.iter().any(|tag| tag == CONFLICT_TAG) {
        meta.tags.push(CONFLICT_TAG.to_owned());
    }
    meta
}
