//! What a brand-new vault starts with.

use wa_api::{ApiError, CreatePage};
use wa_domain::{PageId, builtin, starter_templates};

use crate::calls::pages::create;
use crate::ctx::Ctx;
use crate::state::{kind_key, random_error};

/// Writes the starter templates, then "My Book" › "Chapter 1" › "Scene 1".
pub(crate) fn starter(cx: &mut Ctx<'_>) -> Result<(), ApiError> {
    for template in starter_templates(cx.now).map_err(|err| random_error(&err))? {
        cx.put_page(template)?;
    }
    let book = place(cx, builtin::BOOK, "My Book", None)?;
    let chapter = place(cx, builtin::CHAPTER, "Chapter 1", Some(book))?;
    place(cx, builtin::SCENE, "Scene 1", Some(chapter))?;
    Ok(())
}

fn place(
    cx: &mut Ctx<'_>,
    kind: &str,
    title: &str,
    parent: Option<PageId>,
) -> Result<PageId, ApiError> {
    let call = CreatePage {
        kind: kind_key(kind)?,
        title: title.to_owned(),
        parent,
        after: None,
    };
    create(cx, &call)
}
