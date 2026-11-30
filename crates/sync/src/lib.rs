//! Sync engine for Writer Aid: mirrors one device's encrypted vault files to a remote.
//!
//! [`sync_once`] runs one round, a three-way compare of the local working copy, the
//! remote listing and the base recorded in [`SyncState`]. Backends implement [`Remote`]:
//! [`FolderRemote`] for Syncthing or Dropbox-desktop folders, [`MemoryRemote`] for tests
//! and [`dropbox::DropboxRemote`] for the Dropbox HTTP API.
//!
//! Read `AGENTS.md` next to this crate before changing anything.

pub mod dropbox;
mod encode;
mod engine;
mod error;
mod folder;
mod http;
mod layout;
mod local;
mod memory;
mod remote;
mod state;
#[cfg(test)]
mod testkit;

pub use engine::{ConflictSink, SyncReport, sync_once};
pub use error::{RemoteError, SyncError};
pub use folder::FolderRemote;
pub use http::{Http, HttpResponse, UreqHttp};
pub use memory::{Fault, MemoryRemote};
pub use remote::{Expect, Remote, RemoteEntry};
pub use state::SyncState;
