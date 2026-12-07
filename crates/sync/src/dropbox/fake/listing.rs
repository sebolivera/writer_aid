//! How the fake server lists folders and answers metadata requests.

use serde_json::{Value, json};

use super::{PAGE_SIZE, Server, reply};
use crate::HttpResponse;

/// A listing page; a cursor holds where the next page starts, how and what is listed.
pub(super) fn list(server: &mut Server, arg: &Value) -> HttpResponse {
    let (start, recursive, path) = if let Some(cursor) = arg["cursor"].as_str() {
        let (start, rest) = cursor.split_once('|').unwrap();
        let (recursive, path) = rest.split_once('|').unwrap();
        (start.parse().unwrap(), recursive == "true", path.to_owned())
    } else {
        let path = arg["path"].as_str().unwrap().to_owned();
        let recursive = arg["recursive"].as_bool().unwrap();
        server.lists.push((path.clone(), recursive));
        (0, recursive, path)
    };
    let Some(entries) = entries(server, &path, recursive) else {
        return reply(409, &json!({"error_summary": "path/not_found/.."}));
    };
    let end = (start + PAGE_SIZE).min(entries.len());
    let page = &entries[start..end];
    let cursor = format!("{end}|{recursive}|{path}");
    reply(
        200,
        &json!({"entries": page, "cursor": cursor, "has_more": end < entries.len()}),
    )
}

/// The folders, then the files, in the folder `path`; `None` if there is no such folder.
fn entries(server: &Server, path: &str, recursive: bool) -> Option<Vec<Value>> {
    let inside = format!("{}/", path.to_lowercase());
    let mut folders = std::collections::BTreeSet::new();
    let mut files = Vec::new();
    for (file, (bytes, rev)) in &server.files {
        let lower = file.to_lowercase();
        let Some(rest) = lower.strip_prefix(&inside) else {
            continue;
        };
        if let Some((folder, _)) = rest.split_once('/') {
            let shown: String = file
                .chars()
                .take(inside.chars().count() + folder.chars().count())
                .collect();
            folders.insert((shown, format!("{inside}{folder}")));
            if !recursive {
                continue;
            }
        }
        files.push(
            json!({".tag": "file", "path_display": file, "path_lower": lower,
            "rev": rev, "size": bytes.len(), "content_hash": "unused"}),
        );
    }
    if !path.is_empty() && files.is_empty() && folders.is_empty() {
        return None;
    }
    let folders = folders.into_iter().map(
        |(shown, lower)| json!({".tag": "folder", "path_display": shown, "path_lower": lower}),
    );
    Some(folders.chain(files).collect())
}

/// The metadata of a file; folders are not looked for.
pub(super) fn metadata(server: &mut Server, arg: &Value) -> HttpResponse {
    let path = arg["path"].as_str().unwrap().to_lowercase();
    server.probes.push(path.clone());
    if let Some(summary) = server.refusals.get(&path) {
        return reply(409, &json!({"error_summary": summary}));
    }
    if server.files.keys().any(|file| file.to_lowercase() == path) {
        reply(200, &json!({".tag": "file", "path_lower": path}))
    } else {
        reply(409, &json!({"error_summary": "path/not_found/.."}))
    }
}
