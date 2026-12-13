//! In-memory state: pages, snapshots, devices, the search index and derived data.

mod derived;

use std::collections::BTreeMap;

use wa_api::{ApiError, PageSummary};
use wa_domain::{
    Behavior, DeviceId, DeviceState, Id, IdError, KindKey, MarkId, MarkRecord, Page, PageId,
    PageMeta, PageRecord, Rank, Relation, RelationId, Snapshot, SnapshotId, TemplateSpec,
    Timestamp, Tombstone, builtin, is_hidden_kind,
};
use wa_search::{Index, SearchDoc};

use self::derived::Derived;
use crate::text::plain;
use crate::workspace::Loaded;

/// Pages and everything kept alongside them while the vault is unlocked.
pub(crate) struct State {
    pub(crate) pages: BTreeMap<PageId, Page>,
    pub(crate) tombstones: BTreeMap<PageId, Tombstone>,
    pub(crate) snapshots: BTreeMap<SnapshotId, Snapshot>,
    pub(crate) devices: BTreeMap<DeviceId, DeviceState>,
    /// Reading marks, and markers of deleted ones (so a copy never reuses their id).
    pub(crate) marks: BTreeMap<MarkId, MarkRecord>,
    /// Live relationships; removed ones are not kept.
    pub(crate) relations: BTreeMap<RelationId, Relation>,
    pub(crate) me: DeviceId,
    pub(crate) device_name: String,
    /// The writer's UTC offset, fixed by the first `stats.week` after unlock (the desk
    /// sends it at once); word counts use UTC before that.
    pub(crate) utc_offset: Option<i32>,
    /// Conflict copies made by saves, until the app asks for them.
    pub(crate) copies: Vec<PageId>,
    /// The last version of each page purged since unlock, for text typed on it later.
    pub(crate) gone: BTreeMap<PageId, Page>,
    pub(crate) index: Index,
    pub(crate) derived: Derived,
    /// The open vault and whether it came from a re-key: stamped in this device's file.
    pub(crate) vault: Option<(wa_domain::VaultId, bool)>,
    /// Files changed in the old folder since the re-key, as the app last counted them.
    pub(crate) old_waiting: Option<u32>,
}

impl State {
    /// State holding what the vault held at unlock.
    pub(crate) fn load(loaded: Loaded, me: DeviceId, device_name: String) -> Self {
        let mut state = Self {
            pages: BTreeMap::new(),
            tombstones: loaded.tombstones.into_iter().map(|t| (t.id, t)).collect(),
            snapshots: loaded.snapshots.into_iter().map(|s| (s.id, s)).collect(),
            devices: loaded.devices.into_iter().map(|d| (d.device, d)).collect(),
            marks: loaded.marks.into_iter().map(|m| (m.id(), m)).collect(),
            relations: loaded.relations.into_iter().map(|r| (r.id, r)).collect(),
            me,
            device_name,
            utc_offset: None,
            copies: Vec::new(),
            gone: BTreeMap::new(),
            index: Index::new(),
            derived: Derived::default(),
            vault: None,
            old_waiting: None,
        };
        for page in loaded.pages {
            if !state.tombstones.contains_key(&page.id) {
                state.commit(page);
            }
        }
        state
    }

    /// The page with this id.
    pub(crate) fn page(&self, id: PageId) -> Result<&Page, ApiError> {
        self.pages.get(&id).ok_or(ApiError::NotFound)
    }

    /// The page with this id, refusing pages in the trash.
    pub(crate) fn live(&self, id: PageId) -> Result<&Page, ApiError> {
        let page = self.page(id)?;
        if page.meta.trashed.is_some() {
            return Err(invalid("that page is in the trash"));
        }
        Ok(page)
    }

    /// The template page defining `kind`, chosen like [`wa_domain::template_for`].
    pub(crate) fn template(&self, kind: &KindKey) -> Option<&Page> {
        let id = self.derived.template(kind)?;
        self.pages.get(&id)
    }

    /// The definition of `kind`, if a template defines it.
    pub(crate) fn spec(&self, kind: &KindKey) -> Option<&TemplateSpec> {
        self.template(kind)?.meta.template.as_ref()
    }

    /// How pages of `kind` behave: from its template, else from the built-in kinds.
    pub(crate) fn behavior(&self, kind: &KindKey) -> Behavior {
        self.spec(kind)
            .map_or_else(|| builtin_behavior(kind), |spec| spec.behavior)
    }

    /// The page as shown in lists and trees.
    pub(crate) fn summary(&self, page: &Page) -> PageSummary {
        PageSummary {
            id: page.id,
            title: page.meta.title.clone(),
            kind: page.meta.kind.clone(),
            status: page.meta.status,
            synopsis: page.meta.synopsis.clone(),
            words: self.derived.words(page.id),
            updated: page.meta.updated,
        }
    }

    /// This device's state under its current name, or a fresh one.
    pub(crate) fn my_device(&self) -> DeviceState {
        let mut device = self
            .devices
            .get(&self.me)
            .cloned()
            .unwrap_or_else(|| DeviceState::new(self.me, String::new()));
        device.name.clone_from(&self.device_name);
        device
    }

    /// Puts a page into memory, the index and derived data. Writes nothing.
    pub(crate) fn commit(&mut self, page: Page) {
        if let Some(old) = self.pages.get(&page.id) {
            self.derived.remove(old);
        }
        self.derived.insert(&page);
        if page.meta.trashed.is_some() || is_hidden_kind(&page.meta.kind) {
            self.index.remove(page.id);
        } else {
            self.index.upsert(search_doc(&page));
        }
        self.tombstones.remove(&page.id);
        self.pages.insert(page.id, page);
    }

    /// Drops a page from memory, the index and derived data. Writes nothing.
    pub(crate) fn forget(&mut self, id: PageId) {
        if let Some(old) = self.pages.remove(&id) {
            self.derived.remove(&old);
            self.gone.insert(id, old);
        }
        self.index.remove(id);
    }

    /// Applies a record that sync brought in.
    pub(crate) fn apply(&mut self, record: PageRecord) {
        match record {
            PageRecord::Live(page) => self.commit(*page),
            PageRecord::Gone(tombstone) => {
                self.forget(tombstone.id);
                self.tombstones.insert(tombstone.id, *tombstone);
            },
        }
    }
}

fn builtin_behavior(kind: &KindKey) -> Behavior {
    match kind.as_str() {
        builtin::BOOK | builtin::PART | builtin::CHAPTER | builtin::SCENE => Behavior::Manuscript,
        builtin::CHARACTER | builtin::PLACE | builtin::LORE => Behavior::Bible,
        builtin::CAPTURE => Behavior::Capture,
        builtin::TEMPLATE => Behavior::Template,
        _ => Behavior::Note,
    }
}

fn search_doc(page: &Page) -> SearchDoc {
    SearchDoc {
        id: page.id,
        title: page.meta.title.clone(),
        aliases: page.meta.aliases.clone(),
        kind: page.meta.kind.clone(),
        body: plain(&page.body),
    }
}

/// Metadata of a new top-level page with nothing filled in yet.
pub(crate) fn blank_meta(kind: KindKey, title: String, now: Timestamp) -> PageMeta {
    PageMeta {
        kind,
        title,
        parent: None,
        rank: Rank::initial(),
        status: None,
        synopsis: String::new(),
        tags: Vec::new(),
        aliases: Vec::new(),
        fields: BTreeMap::new(),
        template: None,
        created: now,
        updated: now,
        trashed: None,
        story_date: None,
        calendar: None,
        extra: BTreeMap::new(),
    }
}

/// An [`ApiError::Invalid`] with a fixed message (never the writer's text).
pub(crate) fn invalid(reason: &str) -> ApiError {
    ApiError::Invalid(reason.to_owned())
}

/// A built-in kind key.
pub(crate) fn kind_key(key: &str) -> Result<KindKey, ApiError> {
    KindKey::new(key).map_err(|err| ApiError::Invalid(err.to_string()))
}

/// The error for ids that could not be drawn.
pub(crate) fn random_error(err: &IdError) -> ApiError {
    ApiError::Unsupported(err.to_string())
}

/// A fresh random id.
pub(crate) fn fresh<K>() -> Result<Id<K>, ApiError> {
    Id::random().map_err(|err| random_error(&err))
}
