//! The index: documents, normalised titles and the inverted word index.

use std::borrow::Cow;
use std::collections::BTreeMap;

use wa_domain::{KindKey, PageId};

use crate::norm::Norm;
use crate::text::TextMatch;
use crate::titles::TitleMatch;
use crate::words::words;

/// What the index needs to know about one page.
#[derive(Clone, Debug)]
pub struct SearchDoc {
    /// The page.
    pub id: PageId,
    /// Title shown in results.
    pub title: String,
    /// Alternative names, matched like the title.
    pub aliases: Vec<String>,
    /// Kind of the page, used to filter full-text results.
    pub kind: KindKey,
    /// Plain body text.
    pub body: String,
}

/// Occurrences of a term in one page.
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct Posting {
    pub(crate) body: u32,
    pub(crate) in_title: bool,
}

/// A stored page with its precomputed normalised forms.
#[derive(Debug)]
pub(crate) struct Entry {
    pub(crate) doc: SearchDoc,
    pub(crate) title: Norm,
    pub(crate) aliases: Vec<Norm>,
    pub(crate) terms: Vec<String>,
}

/// In-memory fuzzy title and full-text index.
#[derive(Debug, Default)]
pub struct Index {
    pub(crate) docs: BTreeMap<PageId, Entry>,
    pub(crate) postings: BTreeMap<String, Vec<(PageId, Posting)>>,
}

fn count_terms(doc: &SearchDoc) -> Vec<(String, Posting)> {
    let mut keys: Vec<Cow<'_, str>> = words(&doc.body).map(|w| w.2).collect();
    keys.sort_unstable();
    let mut out: Vec<(String, Posting)> = Vec::new();
    let mut run = keys.into_iter().peekable();
    while let Some(key) = run.next() {
        let mut body: u32 = 1;
        while run.next_if(|k| *k == key).is_some() {
            body = body.saturating_add(1);
        }
        out.push((
            key.into_owned(),
            Posting {
                body,
                in_title: false,
            },
        ));
    }
    for (_, _, key) in words(&doc.title) {
        match out.binary_search_by(|(k, _)| k.as_str().cmp(&*key)) {
            Ok(at) => {
                if let Some(slot) = out.get_mut(at) {
                    slot.1.in_title = true;
                }
            },
            Err(at) => out.insert(
                at,
                (
                    key.into_owned(),
                    Posting {
                        body: 0,
                        in_title: true,
                    },
                ),
            ),
        }
    }
    out
}

fn add_posting(
    postings: &mut BTreeMap<String, Vec<(PageId, Posting)>>,
    term: &str,
    entry: (PageId, Posting),
) {
    if let Some(list) = postings.get_mut(term) {
        if list.last().is_none_or(|last| last.0 < entry.0) {
            list.push(entry);
        } else {
            let at = list.partition_point(|(id, _)| *id < entry.0);
            list.insert(at, entry);
        }
    } else {
        postings.insert(term.to_owned(), vec![entry]);
    }
}

impl Index {
    /// An empty index.
    pub fn new() -> Self {
        Self::default()
    }

    /// Number of indexed pages.
    pub fn len(&self) -> usize {
        self.docs.len()
    }

    /// Whether no page is indexed.
    pub fn is_empty(&self) -> bool {
        self.docs.is_empty()
    }

    /// Adds a page, replacing any previous version with the same id.
    pub fn upsert(&mut self, doc: SearchDoc) {
        self.remove(doc.id);
        let mut terms = Vec::new();
        for (term, posting) in count_terms(&doc) {
            add_posting(&mut self.postings, &term, (doc.id, posting));
            terms.push(term);
        }
        let title = Norm::new(&doc.title);
        let aliases = doc.aliases.iter().map(|a| Norm::new(a)).collect();
        self.docs.insert(
            doc.id,
            Entry {
                doc,
                title,
                aliases,
                terms,
            },
        );
    }

    /// Removes a page; unknown ids are ignored.
    pub fn remove(&mut self, id: PageId) {
        let Some(entry) = self.docs.remove(&id) else {
            return;
        };
        for term in entry.terms {
            if let Some(list) = self.postings.get_mut(&term) {
                list.retain(|(other, _)| *other != id);
                if list.is_empty() {
                    self.postings.remove(&term);
                }
            }
        }
    }

    /// Fuzzy title and alias search, best first.
    pub fn titles(&self, query: &str, limit: usize) -> Vec<TitleMatch> {
        crate::titles::search(self, query, limit)
    }

    /// Full-text search restricted to `kinds` (all kinds when empty).
    pub fn text(&self, query: &str, kinds: &[KindKey], limit: usize) -> Vec<TextMatch> {
        crate::text::search(self, query, kinds, limit)
    }
}
