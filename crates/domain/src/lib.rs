//! Pure data model for Writer Aid.
//!
//! Plain data plus pure functions: no files, no network, no clock (callers pass
//! "now" in). Other crates encrypt, persist, index and sync these types.
//! Read `AGENTS.md` next to this crate before changing anything.

mod calendar;
mod device;
mod export;
mod ids;
mod import;
mod kind;
mod links;
mod mark;
mod markers;
mod mentions;
mod names;
mod page;
mod rank;
mod relation;
mod slug;
mod snapshot;
mod starter;
mod stats;
mod story_date;
mod time;
mod words;

pub use calendar::{
    CalendarDate, MAX_DAY, MAX_MONTH_DAYS, MAX_MONTHS, MAX_WEEKDAYS, Month, StoryCalendar,
    from_plain_day, plain_day,
};
pub use device::lock::{
    LockAck, LockDue, LockOrder, LockRequest, MAX_EPOCH_JUMP, ack_order, answered, lock_due,
    next_lock_epoch, request_order,
};
pub use device::{BridgeNote, DeviceState, LastOpen, WeekSummary, latest_bridge, week_summary};
pub use export::{
    BackupMark, BackupOptions, EXPORT_FORMAT, ExportFile, ExportManifest, ExportScope,
    MANIFEST_FILE, MARKS_FILE, compile_manuscript, export_backup, export_backup_marked,
    export_markdown,
};
pub use ids::{
    DeviceId, DeviceTag, ID_TEXT_LEN, Id, IdError, MarkId, MarkTag, PageId, PageTag, RelationId,
    RelationTag, SnapshotId, SnapshotTag, VaultId, VaultTag,
};
pub use import::{
    ReadBackup, ReadPage, ReadSnapshot, SkippedFile, read_backup, rebind, rebind_marks,
};
pub use kind::{
    Behavior, FieldDef, FieldType, TemplateSpec, builtin, is_hidden_kind, template_for,
};
pub use links::{Link, LinkTarget, find_links, link_markup};
pub use mark::{Anchor, Mark, MarkKind, MarkRecord, MarkTombstone};
pub use markers::{LooseEnd, LooseEndKind, loose_ends, strip_comments};
pub use mentions::{Mention, find_mentions, link_spans};
pub use names::{Found, Harvested, harvest_names};
pub use page::{Extra, FieldValue, Page, PageMeta, PageRecord, Status, Tombstone};
pub use rank::{Rank, RankError};
pub use relation::{RELATION_PAIRS, Relation, RelationRecord, RelationTombstone};
pub use slug::{FieldKey, KEY_MAX_LEN, KeyError, KindKey};
pub use snapshot::{Snapshot, SnapshotRecord, SnapshotTombstone};
pub use starter::starter_templates;
pub use story_date::{DAY_PARTS, StoryDate, StoryMoment, minutes};
pub use time::{DayKey, Timestamp};
pub use words::count_words;
