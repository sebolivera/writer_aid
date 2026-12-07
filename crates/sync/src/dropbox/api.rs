//! Dropbox endpoints: request arguments, reply shapes and status mapping.

use serde::Deserialize;
use serde::de::DeserializeOwned;
use serde_json::Value;

use crate::encode::header_json;
use crate::error::SyncError;
use crate::http::HttpResponse;
use crate::layout::HEADER;
use crate::remote::{Expect, RemoteEntry};
use crate::versioned::other_folder;

pub(super) const LIST: &str = "https://api.dropboxapi.com/2/files/list_folder";
pub(super) const LIST_CONTINUE: &str = "https://api.dropboxapi.com/2/files/list_folder/continue";
pub(super) const DOWNLOAD: &str = "https://content.dropboxapi.com/2/files/download";
pub(super) const UPLOAD: &str = "https://content.dropboxapi.com/2/files/upload";
pub(super) const DELETE: &str = "https://api.dropboxapi.com/2/files/delete_v2";
pub(super) const METADATA: &str = "https://api.dropboxapi.com/2/files/get_metadata";
pub(super) const TOKEN: &str = "https://api.dropboxapi.com/oauth2/token";

/// One page of a folder listing.
#[derive(Deserialize)]
pub(super) struct ListPage {
    pub(super) entries: Vec<Entry>,
    pub(super) cursor: String,
    pub(super) has_more: bool,
}

/// One listed item: a file or a folder.
#[derive(Deserialize)]
pub(super) struct Entry {
    #[serde(rename = ".tag")]
    tag: String,
    #[serde(default)]
    path_lower: Option<String>,
    #[serde(default)]
    rev: Option<String>,
    #[serde(default)]
    size: u64,
}

/// File metadata, as returned by an upload and in the download header.
#[derive(Deserialize)]
pub(super) struct Meta {
    pub(super) rev: String,
}

#[derive(Deserialize)]
struct ErrorReply {
    #[serde(default)]
    error_summary: String,
}

/// A JSON object from fixed keys.
fn object<const N: usize>(fields: [(&str, Value); N]) -> Value {
    Value::Object(
        fields
            .into_iter()
            .map(|(key, value)| (key.to_owned(), value))
            .collect(),
    )
}

/// The App-folder path of a vault path.
fn dropbox_path(path: &str) -> Value {
    Value::String(format!("/{path}"))
}

/// Body of the first listing request of the folder `path` (`""`: the App folder).
pub(super) fn list_arg(path: &str, recursive: bool) -> String {
    let fields = [
        ("path", Value::from(path)),
        ("recursive", Value::Bool(recursive)),
        ("include_deleted", Value::Bool(false)),
    ];
    object(fields).to_string()
}

/// Body of a metadata request for the App-folder path `path`.
pub(super) fn metadata_arg(path: &str) -> String {
    object([("path", Value::from(path))]).to_string()
}

/// Whether a metadata reply may describe a file: only another kind of entry (a folder)
/// rules it out. An odd reply cannot.
pub(super) fn may_be_file(body: &[u8]) -> bool {
    #[derive(Deserialize)]
    struct Tagged {
        #[serde(rename = ".tag")]
        tag: String,
    }
    !parse::<Tagged>(body, "metadata").is_ok_and(|meta| meta.tag != "file")
}

/// Of the entries at the top of the App folder: a format 1 header, listed as unreadable,
/// and the headers that other formats' folders may hold, to look for.
pub(super) fn others(entries: Vec<Entry>) -> (Option<RemoteEntry>, Vec<String>) {
    let mut header = None;
    let mut folders = Vec::new();
    for entry in entries {
        let Some(name) = entry
            .path_lower
            .as_deref()
            .and_then(|path| path.strip_prefix('/'))
        else {
            continue;
        };
        if entry.tag == "file" && name == HEADER {
            header = Some(RemoteEntry::unreadable(HEADER.to_owned()));
        } else if entry.tag == "folder" && other_folder(name) {
            folders.push(format!("{name}/{HEADER}"));
        }
    }
    (header, folders)
}

/// Body of a follow-up listing request.
pub(super) fn cursor_arg(cursor: &str) -> String {
    object([("cursor", Value::from(cursor))]).to_string()
}

/// `Dropbox-API-Arg` header of a download.
pub(super) fn download_arg(path: &str) -> String {
    header_json(&object([("path", dropbox_path(path))]).to_string())
}

/// `Dropbox-API-Arg` header of an upload that never overwrites blindly.
pub(super) fn upload_arg(path: &str, expect: &Expect) -> String {
    let mode = match expect {
        Expect::Absent => object([(".tag", Value::from("add"))]),
        Expect::Rev(rev) => object([
            (".tag", Value::from("update")),
            ("update", Value::from(rev.as_str())),
        ]),
    };
    let fields = [
        ("path", dropbox_path(path)),
        ("mode", mode),
        ("autorename", Value::Bool(false)),
        ("mute", Value::Bool(true)),
        ("strict_conflict", Value::Bool(true)),
    ];
    header_json(&object(fields).to_string())
}

/// Body of a delete that only applies at revision `rev`.
pub(super) fn delete_arg(path: &str, rev: &str) -> String {
    object([
        ("path", dropbox_path(path)),
        ("parent_rev", Value::from(rev)),
    ])
    .to_string()
}

/// Parses a JSON reply; errors name `what`, never the content.
pub(super) fn parse<T: DeserializeOwned>(bytes: &[u8], what: &str) -> Result<T, SyncError> {
    serde_json::from_slice(bytes)
        .map_err(|err| SyncError::Protocol(format!("{what}: {:?} error", err.classify())))
}

/// The files of a listing page; folders are skipped.
///
/// Paths come from `path_lower`: vault file names are lowercase, and a case change made
/// in the Dropbox web UI must not turn a file into an unknown one. A file listed without
/// a revision is unreadable; one without a path cannot be placed, and is left out.
pub(super) fn files(entries: Vec<Entry>) -> Vec<RemoteEntry> {
    let files = entries.into_iter().filter(|entry| entry.tag == "file");
    let placed = files.filter_map(|entry| {
        let lower = entry.path_lower.as_deref()?.strip_prefix('/')?.to_owned();
        Some(match entry.rev {
            Some(rev) => RemoteEntry {
                path: lower,
                rev,
                size: entry.size,
                unreadable: false,
            },
            None => RemoteEntry::unreadable(lower),
        })
    });
    placed.collect()
}

/// Passes a success through and turns anything else into the matching error.
pub(super) fn check(response: HttpResponse, path: &str) -> Result<HttpResponse, SyncError> {
    match response.status {
        200..=299 => Ok(response),
        409 => Err(endpoint_error(&response.body, path)),
        401 | 403 => Err(SyncError::Auth),
        400 => Err(SyncError::Protocol(format!(
            "HTTP 400: {}",
            said(&response.body)
        ))),
        status => Err(status_error(status)),
    }
}

/// The start of a plain-text error reply, kept to letters, digits and a few signs: the
/// server's words, never file contents.
pub(super) fn said(body: &[u8]) -> String {
    let text = String::from_utf8_lossy(body.get(..160).unwrap_or(body));
    text.chars()
        .map(|ch| {
            if ch.is_ascii_alphanumeric() || " _/\"':.,-()".contains(ch) {
                ch
            } else {
                ' '
            }
        })
        .collect()
}

/// Rate limits and server errors are `Offline`; other statuses are `Protocol` errors.
pub(super) fn status_error(status: u16) -> SyncError {
    if status == 429 || status >= 500 {
        SyncError::Offline(format!("HTTP {status}"))
    } else {
        SyncError::Protocol(format!("HTTP {status}"))
    }
}

fn endpoint_error(body: &[u8], path: &str) -> SyncError {
    let summary = parse::<ErrorReply>(body, "error").map(|reply| reply.error_summary);
    let summary = summary.unwrap_or_default();
    if summary.contains("conflict") {
        SyncError::conflict(path)
    } else if summary.contains("not_found") {
        SyncError::not_found(path)
    } else if summary.contains("too_many") {
        SyncError::Offline("rate limited".to_owned())
    } else {
        let tags = summary
            .chars()
            .take_while(|ch| ch.is_ascii_lowercase() || matches!(ch, '_' | '/'));
        SyncError::Protocol(format!(
            "Dropbox error {}",
            tags.take(80).collect::<String>()
        ))
    }
}
