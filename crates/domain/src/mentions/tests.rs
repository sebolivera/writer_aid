use proptest::prelude::*;

use super::{find_mentions, is_word, link_spans};
use crate::ids::PageId;
use crate::links::{LinkTarget, find_links};

fn names(list: &[&str]) -> Vec<String> {
    list.iter().map(|name| (*name).to_owned()).collect()
}

/// The text of each mention found, with the index of its name.
fn found(body: &str, list: &[&str]) -> Vec<(String, usize)> {
    find_mentions(body, &names(list))
        .into_iter()
        .map(|m| {
            (
                body.get(m.start..m.end).unwrap_or_default().to_owned(),
                m.name,
            )
        })
        .collect()
}

fn texts(body: &str, list: &[&str]) -> Vec<String> {
    found(body, list)
        .into_iter()
        .map(|(text, _)| text)
        .collect()
}

#[test]
fn whole_words_only() {
    assert_eq!(
        texts("Iris, Irisa, Osiris, Iris.", &["Iris"]),
        ["Iris", "Iris"],
        "inside other words never"
    );
    assert_eq!(
        texts("Jean-Luc and Marie-Iris", &["Jean", "Iris"]),
        Vec::<String>::new(),
        "no compounds"
    );
    assert_eq!(
        texts("_Iris_ (Iris) «Iris»", &["Iris"]),
        ["Iris"; 3],
        "punctuation bounds words"
    );
    assert_eq!(
        texts("Élodie élodie", &["Élodie"]),
        ["Élodie"],
        "accents are letters"
    );
}

#[test]
fn case_is_kept_but_lowercase_names_may_start_a_sentence() {
    assert_eq!(
        texts("iris and Iris", &["Iris"]),
        ["Iris"],
        "a flower is not Iris"
    );
    assert_eq!(
        texts("The keeper waits. Ask the keeper.", &["the keeper"]),
        ["The keeper", "the keeper"],
        "capital first letter allowed"
    );
    assert_eq!(
        texts("THE KEEPER", &["the keeper"]),
        Vec::<String>::new(),
        "shouting differs"
    );
}

#[test]
fn possessives_and_elisions() {
    assert_eq!(
        texts("Iris's cup, Iris’ cup, Iris' cup", &["Iris"]),
        ["Iris"; 3],
        "possessives"
    );
    assert_eq!(
        texts("l’Archive, d'Archive, qu’Archive", &["Archive"]),
        ["Archive"; 3],
        "elisions"
    );
    assert_eq!(
        texts("O’Neill and O'Neill", &["Neill"]),
        Vec::<String>::new(),
        "a name part is not an elision"
    );
    assert_eq!(
        texts("'Iris,' she said", &["Iris"]),
        ["Iris"],
        "single quotes are quotes"
    );
}

#[test]
fn aliases_and_longest_name() {
    let list = ["Iris Vantongeren", "Iris", "the new girl"];
    assert_eq!(
        found("Iris Vantongeren met Iris, the new girl.", &list),
        [
            ("Iris Vantongeren".to_owned(), 0),
            ("Iris".to_owned(), 1),
            ("the new girl".to_owned(), 2)
        ],
        "each alias is found and the longest wins"
    );
    assert_eq!(
        texts("Iris", &["", "  ", "Iris"]),
        ["Iris"],
        "blank names are ignored"
    );
}

#[test]
fn links_are_not_mentions() {
    let body = "[[Iris]] and [[@0123456789abcdefghjkmnpqrs|Iris]] then Iris.";
    let mentions = find_mentions(body, &names(&["Iris"]));
    assert_eq!(mentions.len(), 1, "only the plain one");
    assert_eq!(
        mentions.first().map(|m| m.start),
        body.rfind("Iris"),
        "the last word"
    );
}

#[test]
fn linking_keeps_the_text() {
    let page = PageId::from_bytes([1; 16]);
    let body = "Iris's cup and the keeper.";
    let spans: Vec<_> = find_mentions(body, &names(&["Iris", "the keeper"]))
        .iter()
        .map(|m| (m.start, m.end))
        .collect();
    let linked = link_spans(body, &spans, page);
    assert_eq!(
        linked,
        format!("[[@{page}|Iris's]] cup and [[@{page}|the keeper]]."),
        "labels keep the prose"
    );
    assert_eq!(
        link_spans(body, &[(3, 2)], page),
        body,
        "a span that does not fit is skipped"
    );
}

fn word() -> impl Strategy<Value = String> {
    "[a-zA-Zé]{1,6}"
}

proptest! {
    #[test]
    fn mentions_stand_alone(parts in prop::collection::vec(prop_oneof![
        word(), Just(" ".to_owned()), Just("Ana".to_owned()), Just("'".to_owned()),
        Just("-".to_owned()), Just("[[".to_owned()), Just("]]".to_owned()), Just("l’".to_owned()),
    ], 0..30)) {
        let body = parts.concat();
        for mention in find_mentions(&body, &names(&["Ana"])) {
            prop_assert_eq!(body.get(mention.start..mention.end), Some("Ana"));
            let before = body.get(..mention.start).unwrap_or_default().chars().next_back();
            let after = body.get(mention.end..).unwrap_or_default().chars().next();
            prop_assert!(!before.is_some_and(is_word), "{body:?}");
            prop_assert!(!after.is_some_and(is_word), "{body:?}");
        }
    }

    #[test]
    fn linked_mentions_are_never_counted_again(parts in prop::collection::vec(prop_oneof![
        word(), Just(" ".to_owned()), Just("Ana".to_owned()), Just("Ana's".to_owned()),
        Just(", ".to_owned()), Just("[[".to_owned()), Just("]]".to_owned()),
    ], 0..30)) {
        let body = parts.concat();
        let list = names(&["Ana"]);
        let page = PageId::from_bytes([9; 16]);
        let spans: Vec<_> = find_mentions(&body, &list).iter().map(|m| (m.start, m.end)).collect();
        let before = find_links(&body).len();
        let linked = link_spans(&body, &spans, page);
        prop_assert!(find_mentions(&linked, &list).is_empty(), "{linked:?}");
        let ours = find_links(&linked)
            .into_iter()
            .filter(|link| link.target == LinkTarget::Page(page))
            .count();
        prop_assert_eq!(ours, spans.len());
        prop_assert!(find_links(&linked).len() >= before + spans.len(), "old links stay");
    }
}
