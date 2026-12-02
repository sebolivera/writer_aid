//! The base rule, retries, and failures that never hold up other pages.

use wa_domain::{PageId, Timestamp};

use super::{Job, SaveQueue, rescued};
use crate::{EditableMeta, SaveBody, Saved};

fn page(n: u8) -> PageId {
    PageId::from_bytes([n; 16])
}

fn titled(title: &str) -> EditableMeta {
    EditableMeta {
        title: title.to_owned(),
        ..EditableMeta::default()
    }
}

/// The next call, which must be a body save.
fn body(queue: &mut SaveQueue) -> (Job, SaveBody) {
    match queue.take() {
        Some(Job::Body(call)) => (Job::Body(call.clone()), call),
        other => panic!("expected a body save, got {other:?}"),
    }
}

fn opened(text: &str) -> SaveQueue {
    let mut queue = SaveQueue::default();
    queue.load(page(1), text, &titled("T"));
    queue
}

#[test]
fn only_a_load_or_a_save_of_that_body_moves_its_base() {
    let mut queue = opened("a");
    assert!(queue.meta(page(1), titled("New")), "form changed");
    let meta = queue.take().unwrap();
    queue.finished(&meta, true);
    queue.body(page(1), "ab".to_owned());
    let (first, call) = body(&mut queue);
    assert_eq!(call.base, "a", "a details reply never moves it");
    queue.body(page(1), "abc".to_owned());
    assert!(queue.finished(&first, true), "typed meanwhile");
    let (_, second) = body(&mut queue);
    assert_eq!((second.base.as_str(), second.body.as_str()), ("ab", "abc"));
}

#[test]
fn a_failed_save_keeps_its_base_through_a_reload_and_newer_typing() {
    let mut queue = opened("old");
    queue.body(page(1), "typed".to_owned());
    let (failed, _) = body(&mut queue);
    assert!(!queue.finished(&failed, false), "not at once again");
    queue.close();
    let showing = queue.load(page(1), "synced", &titled("T"));
    assert_eq!(showing.body, "typed", "unsaved text stays on screen");
    assert!(showing.clash, "and the writer hears about the other one");
    queue.body(page(1), "typed more".to_owned());
    let (_, call) = body(&mut queue);
    assert_eq!(
        (call.base.as_str(), call.body.as_str()),
        ("old", "typed more")
    );
}

#[test]
fn a_load_during_a_save_keeps_the_text_and_saved_text_gives_way() {
    let mut queue = opened("a");
    queue.body(page(1), "ab".to_owned());
    let (job, _) = body(&mut queue);
    let showing = queue.load(page(1), "a", &titled("T"));
    assert_eq!((showing.body.as_str(), showing.clash), ("ab", false));
    queue.finished(&job, true);
    let synced = queue.load(page(1), "synced", &titled("T"));
    assert_eq!((synced.body.as_str(), synced.clash), ("synced", false));
    assert_eq!(queue.text(page(1)), Some("synced"), "and becomes the base");
    queue.close();
    assert_eq!(queue.text(page(1)), None, "saved text is forgotten");
}

#[test]
fn text_typed_back_to_its_base_during_a_failed_save_is_sent_again() {
    let mut queue = opened("a");
    queue.body(page(1), "ab".to_owned());
    let (job, _) = body(&mut queue);
    queue.body(page(1), "a".to_owned());
    queue.finished(&job, false);
    assert!(queue.unsaved(page(1)), "the failed save may have landed");
    queue.retry();
    assert_eq!(body(&mut queue).1.body, "a");
}

#[test]
fn a_page_that_cannot_be_saved_never_holds_up_another() {
    let mut queue = opened("a");
    queue.body(page(1), "ab".to_owned());
    queue.body(page(2), "never loaded".to_owned());
    let (stuck, _) = body(&mut queue);
    assert!(queue.take().is_none(), "one call at a time");
    assert!(queue.finished(&stuck, false), "page 2 can go");
    let (other, call) = body(&mut queue);
    assert_eq!((call.id, call.base.as_str()), (page(2), ""), "empty base");
    assert!(!queue.finished(&other, true), "page 1 waits for the writer");
    assert!(queue.waiting() && !queue.idle(), "still unsaved");
    queue.retry();
    assert_eq!(body(&mut queue).1.id, page(1), "tried again");
}

#[test]
fn unchanged_values_are_not_sent_and_saves_are_counted() {
    let mut queue = opened("a");
    assert!(!queue.body(page(1), "a".to_owned()), "same text");
    assert!(!queue.meta(page(1), titled("T")), "same form");
    assert!(queue.idle(), "nothing waits");
    queue.meta(page(1), titled("U"));
    let job = queue.take().unwrap();
    assert_eq!(job.id(), page(1));
    queue.finished(&job, true);
    assert_eq!(queue.saves(), 1, "a load sent before this is stale");
}

#[test]
fn a_text_the_editor_failed_to_show_is_never_a_base() {
    let mut queue = opened("old");
    queue.load(page(1), "synced", &titled("T"));
    queue.not_shown(page(1));
    assert!(queue.body(page(1), "old".to_owned()), "the editor's text");
    assert_eq!(body(&mut queue).1.base, "", "so the synced text is kept");
}

#[test]
fn a_save_moved_to_a_rescue_page_takes_everything_waiting_with_it() {
    let mut queue = opened("a");
    queue.body(page(1), "ab".to_owned());
    let (job, _) = body(&mut queue);
    queue.body(page(1), "abc".to_owned());
    let reply = Saved {
        words: 1,
        updated: Timestamp::from_millis(0),
        moved_to: Some(page(9)),
    };
    assert!(queue.finished_with(&job, &reply), "typed during the save");
    assert_eq!(queue.page(page(1)), page(9), "changes go there now");
    let (next, call) = body(&mut queue);
    assert_eq!(
        (call.id, call.base.as_str()),
        (page(9), "ab"),
        "on what was saved"
    );
    assert_eq!(call.body, "abc");
    queue.finished(&next, true);
    assert!(
        queue.meta(page(1), rescued(&titled("U"))),
        "the form still says page 1"
    );
    match queue.take() {
        Some(Job::Meta(details)) => {
            assert_eq!(
                (details.id, details.base.title.as_str()),
                (page(9), "T (conflict copy)")
            );
        },
        other => panic!("expected a details save, got {other:?}"),
    }
    assert_eq!(
        queue.text(page(1)),
        Some("abc"),
        "and the editor shows the same text"
    );
}
