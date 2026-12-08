//! Random pages for `backup_meta_props`: every kind of metadata a page can hold.

use proptest::prelude::{Just, Strategy, any};
use proptest::{collection, option, prop_oneof};
use serde_json::json;
use wa_domain::{
    Behavior, Extra, FieldDef, FieldKey, FieldType, FieldValue, KindKey, Page, PageId, PageMeta,
    Rank, Snapshot, SnapshotId, Status, TemplateSpec, Timestamp, link_markup, starter_templates,
};

const KINDS: [&str; 6] = ["scene", "chapter", "character", "note", "place", "ship"];
const KEYS: [&str; 9] = [
    "home",
    "age",
    "title",
    "id",
    "snapshot-of",
    "field-title",
    "writer-aid",
    "kind",
    "label",
];

/// A piece of body text, then maybe a link to a page (by index), labelled or not.
type Piece = (String, Option<(usize, bool)>);

#[derive(Clone, Debug)]
enum Val {
    Text(String),
    Number(i64),
    Choice(String),
    Link(usize),
    Links(Vec<usize>),
}

#[derive(Clone, Debug)]
pub(super) struct Gen {
    kind: usize,
    parent: Option<usize>,
    title: String,
    status: Option<u8>,
    synopsis: String,
    tags: Vec<String>,
    aliases: Vec<String>,
    fields: Vec<(usize, Val)>,
    times: (i64, i64),
    body: Vec<Piece>,
    snapshots: Vec<(String, i64)>,
}

fn time() -> impl Strategy<Value = i64> {
    prop_oneof![
        Just(i64::MIN),
        Just(i64::MAX),
        Just(-62_167_219_200_000_i64),
        Just(253_402_300_799_999_i64),
        any::<i64>(),
        -100_000_000_000_000..100_000_000_000_000_i64,
    ]
}

fn val() -> impl Strategy<Value = Val> {
    prop_oneof![
        "(?s).{0,8}".prop_map(Val::Text),
        any::<i64>().prop_map(Val::Number),
        ".{0,6}".prop_map(Val::Choice),
        any::<usize>().prop_map(Val::Link),
        collection::vec(any::<usize>(), 0..3).prop_map(Val::Links),
    ]
}

/// One random page.
pub(super) fn page() -> impl Strategy<Value = Gen> {
    let words = || collection::vec("(?s).{0,6}", 0..3);
    let piece = (
        "[^\\[\\]]{0,12}",
        option::of((any::<usize>(), any::<bool>())),
    );
    (
        (
            0..KINDS.len(),
            option::of(any::<usize>()),
            "T\\PC{0,12}",
            option::of(0..4_u8),
        ),
        ("(?s).{0,10}", words(), words()),
        collection::vec((0..KEYS.len(), val()), 0..4),
        (time(), time()),
        collection::vec(piece, 0..4),
        collection::vec((".{0,6}", time()), 0..3),
    )
        .prop_map(
            |(
                (kind, parent, title, status),
                (synopsis, tags, aliases),
                fields,
                times,
                body,
                snapshots,
            )| Gen {
                kind,
                parent,
                title,
                status,
                synopsis,
                tags,
                aliases,
                fields,
                times,
                body,
                snapshots,
            },
        )
}

/// The template of `ship`, with a field and keys this version does not know.
fn ship(now: Timestamp) -> Page {
    let mut page = starter_templates(now).unwrap().swap_remove(0);
    let field = FieldDef {
        key: FieldKey::new("home").unwrap(),
        label: "Home port".into(),
        ty: FieldType::Text,
        help: String::new(),
        extra: Extra::new(),
    };
    let mut extra = Extra::new();
    extra.insert("future".into(), json!(true));
    let spec = TemplateSpec {
        kind: KindKey::new("ship").unwrap(),
        behavior: Behavior::Bible,
        fields: vec![field],
        icon: "x".into(),
        extra,
    };
    page.meta.title = "Ships".into();
    page.meta.template = Some(spec);
    page
}

/// The starter templates, the `ship` template, and a page (with its snapshots) per `Gen`.
pub(super) fn build(gens: &[Gen]) -> (Vec<Page>, Vec<Snapshot>) {
    let now = Timestamp::from_millis(1_764_000_000_000);
    let mut pages = starter_templates(now).unwrap();
    let mut ships = ship(now);
    let last = pages.iter().map(|p| p.meta.rank.clone()).max();
    ships.meta.rank = Rank::between(last.as_ref(), None);
    pages.push(ships);
    let ids: Vec<PageId> = (0..gens.len())
        .map(|n| PageId::from_bytes([u8::try_from(n + 1).unwrap(); 16]))
        .collect();
    let mut rank = pages.iter().map(|p| p.meta.rank.clone()).max();
    let mut snapshots = Vec::new();
    for (n, g) in gens.iter().enumerate() {
        let next = Rank::between(rank.as_ref(), None);
        rank = Some(next.clone());
        let parent = g.parent.filter(|_| g.kind < 2 && n > 0).map(|p| p % n);
        let parent = parent.filter(|p| gens[*p].kind < 2).map(|p| ids[p]);
        let page = one(g, ids[n], parent, next, &ids);
        for (s, (label, taken)) in g.snapshots.iter().enumerate() {
            snapshots.push(Snapshot {
                id: SnapshotId::from_bytes([u8::try_from(128 + n * 3 + s).unwrap(); 16]),
                page: page.id,
                label: label.clone(),
                taken: Timestamp::from_millis(*taken),
                meta: page.meta.clone(),
                body: format!("old {}", page.body),
                extra: Extra::new(),
            });
        }
        pages.push(page);
    }
    (pages, snapshots)
}

/// The page `g` describes.
fn one(g: &Gen, id: PageId, parent: Option<PageId>, rank: Rank, ids: &[PageId]) -> Page {
    let pick = |n: usize| ids[n % ids.len()];
    let fields = g.fields.iter().map(|(key, val)| {
        let value = match val {
            Val::Text(text) => FieldValue::Text(text.clone()),
            Val::Number(number) => FieldValue::Number(*number),
            Val::Choice(text) => FieldValue::Choice(text.clone()),
            Val::Link(to) => FieldValue::Link(pick(*to)),
            Val::Links(to) => FieldValue::Links(to.iter().map(|t| pick(*t)).collect()),
        };
        (FieldKey::new(KEYS[*key]).unwrap(), value)
    });
    let statuses = [Status::Idea, Status::Draft, Status::Revised, Status::Final];
    let links = g.body.iter().map(|(text, link)| {
        let link = link.map(|(to, label)| link_markup(pick(to), label.then_some("a name")));
        format!("{text}{}", link.unwrap_or_default())
    });
    let mut extra = Extra::new();
    extra.insert("later".into(), json!({"deep": [1, "é"]}));
    let meta = PageMeta {
        kind: KindKey::new(KINDS[g.kind]).unwrap(),
        title: g.title.clone(),
        parent,
        rank,
        status: g.status.map(|s| statuses[usize::from(s)]),
        synopsis: g.synopsis.clone(),
        tags: g.tags.clone(),
        aliases: g.aliases.clone(),
        fields: fields.collect(),
        template: None,
        created: Timestamp::from_millis(g.times.0),
        updated: Timestamp::from_millis(g.times.1),
        trashed: None,
        story_date: None,
        calendar: None,
        extra,
    };
    let mut outer = Extra::new();
    outer.insert("outer".into(), json!(2));
    Page {
        id,
        meta,
        body: links.collect(),
        extra: outer,
    }
}
