//! The contract between the Writer Aid UI and its backend.
//!
//! Every feature is a [`Call`]: a serializable request struct with a stable
//! [`Call::NAME`] and a typed [`Call::Reply`]. The UI sends a [`Request`];
//! the backend answers `Result<serde_json::Value, ApiError>`.
//! Adding a feature = add a call here, handle it in `wa-workspace` (or `wa-app`
//! for vault/sync/settings), call it from `wa-ui`.

mod biometric;
mod continuity;
mod devices;
mod dictionary;
mod export;
mod find;
mod folder;
mod history;
mod import;
mod inbox;
mod marks;
mod mentions;
mod organize;
mod pages;
mod progress;
mod rekey;
mod relations;
pub mod saving;
mod session;
mod settings;
mod share;
mod story;
mod sync;

use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};

pub use biometric::{
    BiometricOutcome, Biometrics, DisableBiometrics, EnableBiometrics, GetBiometrics,
    UnlockBiometrics,
};
pub use continuity::{Continuity, Finding, FindingKind, Severity, Why};
pub use devices::{DeviceList, DeviceRow, ListDevices, LockAnswer, LockOthers};
pub use dictionary::{AddWord, ClearDictionary, GetDictionary};
pub use export::{CompileManuscript, ExportBackup, ExportMarkdown, ExportToFolder, ExportedFiles};
pub use find::{LooseEndRow, LooseEnds, SearchText, SearchTitles, TextHit, TitleHit};
pub use folder::{OpenLink, PickFolder};
pub use history::{FreezeDraft, ListSnapshots, RestoreSnapshot, SnapshotInfo, TakeSnapshot};
pub use import::{ImportFiles, ImportFromFolder, ImportReport};
pub use inbox::{Capture, FileCapture, FileMode, ListInbox};
pub use marks::{
    AddMark, DeleteMark, EditMark, ListMarks, MarkRow, MarkSpan, PageMarks, ReadPage, ReadPages,
    SetMarkDone,
};
pub use mentions::{
    Appearance, Appearances, Excerpt, HarvestNames, LinkMentions, Linked, NameCandidate,
    NameExample, Spot,
};
pub use organize::{
    AllTitles, MovePage, PagePeek, PeekPage, PurgePage, RestorePage, TitleEntry, TrashPage,
};
pub use pages::{
    Backlink, Binder, CreatePage, Crumb, EditableMeta, GetPage, KindGroup, PageSummary, PageView,
    RefreshPage, SaveBody, SaveMeta, Saved, TreeNode, Wiki,
};
pub use progress::{GetBridge, SetBridge, SetLastOpen, WeekStats, WordTotal};
pub use rekey::{
    CancelRekey, ChangePassphrase, ConfirmNewWords, GetNewWords, GetRekey, RekeyStatus, RekeyStep,
    RemoveOldVault, ResumeRekey, StartRekey,
};
pub use relations::{
    AllRelations, ListRelations, RelationDraft, RelationGroup, RelationRow, RemoveRelation,
    SaveRelation,
};
pub use session::{
    CheckForget, CreateVault, CreatedVault, FORGET_WORD, ForgetCheck, ForgetVault, GetSession,
    LockVault, RecoverVault, SessionState, SessionStatus, UnlockVault,
};
pub use settings::{
    EditorFont, EditorPrefs, GetSettings, Hat, LayoutPrefs, LensLanguage, MarksInEditor, Markup,
    SetSettings, Settings, Spelling, Theme, Typography,
};
pub use share::{SharedReport, TakeShared};
pub use story::{
    AgeAt, CalendarView, GetCalendar, GetLens, GetTimeline, Lens, Neighbor, OtherCalendar,
    SetCalendar, Timeline, TimelineEntry, UseCalendar,
};
pub use sync::{
    ConnectFolder, DisconnectRemote, DropboxBegin, DropboxFinish, DropboxPending, DropboxStart,
    OpenDropboxConsole, RemoteKind, SyncNow, SyncPhase, SyncProblem, SyncStatus,
    UnreadableVersions, is_app_key,
};

/// A typed request from the UI to the backend.
pub trait Call: Serialize + DeserializeOwned {
    /// Stable wire name, such as `page.get`. Never reused for another call.
    const NAME: &'static str;
    /// What the backend answers.
    type Reply: Serialize + DeserializeOwned;
}

/// A call on the wire: its name and its arguments as JSON.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Request {
    /// [`Call::NAME`] of the call.
    pub name: String,
    /// The call struct, serialized.
    pub args: serde_json::Value,
}

impl Request {
    /// Packs a typed call.
    ///
    /// # Errors
    /// Returns [`ApiError::Invalid`] if the call cannot be serialized.
    pub fn new<C: Call>(call: &C) -> Result<Self, ApiError> {
        let args = serde_json::to_value(call).map_err(|err| ApiError::Invalid(err.to_string()))?;
        Ok(Self {
            name: C::NAME.to_owned(),
            args,
        })
    }
}

/// Why a call failed. Messages never contain the writer's text.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, thiserror::Error)]
#[serde(tag = "error", content = "detail", rename_all = "snake_case")]
pub enum ApiError {
    /// The vault is locked; unlock first.
    #[error("the vault is locked")]
    Locked,
    /// No vault exists on this device yet.
    #[error("no vault on this device")]
    NoVault,
    /// The passphrase or recovery phrase is wrong.
    #[error("wrong passphrase or recovery phrase")]
    BadSecret,
    /// The page, snapshot or other item does not exist.
    #[error("not found")]
    NotFound,
    /// The request is malformed or breaks a rule.
    #[error("invalid request: {0}")]
    Invalid(String),
    /// No handler knows this call name.
    #[error("unknown call: {0}")]
    UnknownCall(String),
    /// Reading or writing the local vault failed.
    #[error("storage error: {0}")]
    Storage(String),
    /// Talking to the sync remote failed.
    #[error("sync error: {0}")]
    Sync(String),
    /// This build or platform cannot do that.
    #[error("not supported here: {0}")]
    Unsupported(String),
}

/// Decodes the arguments of a request into the call type `C`.
///
/// # Errors
/// Returns [`ApiError::Invalid`] if the arguments do not match `C`.
pub fn decode_args<C: Call>(request: &Request) -> Result<C, ApiError> {
    serde_json::from_value(request.args.clone()).map_err(|err| ApiError::Invalid(err.to_string()))
}

/// Encodes a reply for the wire.
///
/// # Errors
/// Returns [`ApiError::Invalid`] if the reply cannot be serialized.
pub fn encode_reply<C: Call>(reply: &C::Reply) -> Result<serde_json::Value, ApiError> {
    serde_json::to_value(reply).map_err(|err| ApiError::Invalid(err.to_string()))
}
