//! Dropbox endpoints: request arguments, reply shapes and status mapping.

use serde::Deserialize;
use serde::de::DeserializeOwned;
use serde_json::Value;

use crate::encode::header_json;
use crate::error::SyncError;
use crate::http::HttpResponse;
use crate::remote::{Expect, RemoteEntry};

pub(super) const LIST: &str = "https://api.dropboxapi.com/2/files/list_folder";
pub(super) const LIST_CONTINUE: &str = "https://api.dropboxapi.com/2/files/list_folder/continue";
pub(super) const DOWNLOAD: &str = "https://content.dropboxapi.com/2/files/download";
pub(super) const UPLOAD: &str = "https://content.dropboxapi.com/2/files/upload";
pub(super) const DELETE: &str = "https://api.dropboxapi.com/2/files/delete_v2";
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

/// Body of the first listing request: the whole App folder.
pub(super) fn list_arg() -> String {
    let fields = [
        ("path", Value::from("")),
        ("recursive", Value::Bool(true)),
        ("include_deleted", Value::Bool(false)),
    ];
    object(fields).to_string()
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
/// in the Dropbox web UI must not turn a file into an unknown one.
pub(super) fn files(entries: Vec<Entry>) -> Result<Vec<RemoteEntry>, SyncError> {
    let missing = |what: &str| SyncError::Protocol(format!("listed file without {what}"));
    entries
        .into_iter()
        .filter(|entry| entry.tag == "file")
        .map(|entry| {
            let lower = entry
                .path_lower
                .as_deref()
                .and_then(|text| text.strip_prefix('/'));
            let path = lower.ok_or_else(|| missing("path"))?.to_owned();
            let rev = entry.rev.ok_or_else(|| missing("rev"))?;
            Ok(RemoteEntry {
                path,
                rev,
                size: entry.size,
            })
        })
        .collect()
}

/// Passes a success through and turns anything else into the matching error.
pub(super) fn check(response: HttpResponse, path: &str) -> Result<HttpResponse, SyncError> {
    match response.status {
        200..=299 => Ok(response),
        409 => Err(endpoint_error(&response.body, path)),
        401 | 403 => Err(SyncError::Auth),
        status => Err(status_error(status)),
    }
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
