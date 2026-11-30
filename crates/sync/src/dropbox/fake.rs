//! An in-process stand-in for the Dropbox API, for contract tests.

use std::cell::{RefCell, RefMut};
use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::rc::Rc;

use serde_json::{Value, json};
use sha2::{Digest as _, Sha256};

use super::api::{DELETE, DOWNLOAD, LIST, LIST_CONTINUE, TOKEN, UPLOAD};
use crate::encode::{base64url, header_json};
use crate::{Http, HttpResponse, SyncError};

/// The app key every test client uses.
pub(super) const APP_KEY: &str = "test-app-key";
/// The code Dropbox "shows" to the user.
pub(super) const CODE: &str = "pasted-code";
/// Entries per listing page, small enough to force follow-up requests.
const PAGE_SIZE: usize = 2;

/// What the fake server holds, and how it misbehaves.
#[derive(Debug, Default)]
pub(super) struct Server {
    /// Files by Dropbox path: content and revision.
    pub(super) files: BTreeMap<String, (Vec<u8>, String)>,
    /// Access tokens accepted; clear it to expire them all.
    pub(super) access: BTreeSet<String>,
    /// The only refresh token accepted.
    pub(super) refresh: String,
    /// The PKCE challenge of the pending sign-in.
    pub(super) challenge: String,
    /// Statuses returned, in order, before anything else is looked at.
    pub(super) statuses: VecDeque<u16>,
    /// Refuse every access token, even fresh ones.
    pub(super) refuse_access: bool,
    /// Tokens granted so far.
    pub(super) grants: u32,
    /// URLs requested so far, with their lowercase headers.
    pub(super) requests: Vec<(String, BTreeMap<String, String>)>,
    writes: u64,
}

/// An [`Http`] answering like Dropbox; clones share one [`Server`].
#[derive(Debug, Clone)]
pub(super) struct Fake(Rc<RefCell<Server>>);

impl Fake {
    pub(super) fn new() -> Self {
        let server = Server {
            refresh: "refresh-0".to_owned(),
            ..Server::default()
        };
        Self(Rc::new(RefCell::new(server)))
    }

    pub(super) fn server(&self) -> RefMut<'_, Server> {
        self.0.borrow_mut()
    }
}

impl Http for Fake {
    fn post(
        &mut self,
        url: &str,
        headers: &[(&str, &str)],
        body: &[u8],
    ) -> Result<HttpResponse, SyncError> {
        let lowercase = headers
            .iter()
            .map(|(name, value)| (name.to_ascii_lowercase(), (*value).to_owned()));
        Ok(self.server().answer(url, &lowercase.collect(), body))
    }
}

impl Server {
    fn answer(
        &mut self,
        url: &str,
        headers: &BTreeMap<String, String>,
        body: &[u8],
    ) -> HttpResponse {
        assert!(
            headers.values().all(|value| value.is_ascii()),
            "headers are ASCII"
        );
        self.requests.push((url.to_owned(), headers.clone()));
        if let Some(status) = self.statuses.pop_front() {
            return reply(status, &json!({"error_summary": "too_many_requests/.."}));
        }
        if url == TOKEN {
            return self.token(body);
        }
        let token = headers["authorization"].strip_prefix("Bearer ").unwrap();
        if self.refuse_access || !self.access.contains(token) {
            return reply(401, &json!({"error_summary": "expired_access_token/"}));
        }
        let content_type = headers.get("content-type").map(String::as_str);
        match url {
            LIST | LIST_CONTINUE | DELETE => {
                assert_eq!(content_type, Some("application/json"), "JSON endpoint");
                let arg: Value = serde_json::from_slice(body).unwrap();
                match url {
                    LIST => self.list(&arg, 0),
                    DELETE => self.delete(&arg),
                    _ => self.list(&arg, arg["cursor"].as_str().unwrap().parse().unwrap()),
                }
            },
            DOWNLOAD => {
                assert_eq!(content_type, None, "downloads send no body");
                self.download(&serde_json::from_str(&headers["dropbox-api-arg"]).unwrap())
            },
            UPLOAD => {
                assert_eq!(content_type, Some("application/octet-stream"), "raw upload");
                self.upload(
                    &serde_json::from_str(&headers["dropbox-api-arg"]).unwrap(),
                    body,
                )
            },
            other => panic!("unexpected endpoint {other}"),
        }
    }

    fn list(&self, arg: &Value, start: usize) -> HttpResponse {
        if start == 0 {
            assert_eq!(arg["path"], "", "the whole App folder");
            assert_eq!(arg["recursive"], true, "recursive listing");
        }
        let folder = json!({".tag": "folder", "name": "pages", "path_display": "/pages"});
        let files = self.files.iter().map(|(path, (bytes, rev))| {
            json!({".tag": "file", "path_display": path, "path_lower": path.to_lowercase(),
                "rev": rev, "size": bytes.len(), "content_hash": "unused"})
        });
        let entries: Vec<Value> = if self.files.is_empty() {
            Vec::new()
        } else {
            std::iter::once(folder).chain(files).collect()
        };
        let end = (start + PAGE_SIZE).min(entries.len());
        let page = &entries[start..end];
        reply(
            200,
            &json!({"entries": page, "cursor": end.to_string(), "has_more": end < entries.len()}),
        )
    }

    fn download(&self, arg: &Value) -> HttpResponse {
        let path = arg["path"].as_str().unwrap();
        let Some((bytes, rev)) = self.files.get(path) else {
            return reply(
                409,
                &json!({"error_summary": "path/not_found/..", "error": {".tag": "path"}}),
            );
        };
        let meta = json!({"path_display": path, "rev": rev, "size": bytes.len()}).to_string();
        let headers = BTreeMap::from([("dropbox-api-result".to_owned(), header_json(&meta))]);
        HttpResponse {
            status: 200,
            headers,
            body: bytes.clone(),
        }
    }

    fn upload(&mut self, arg: &Value, body: &[u8]) -> HttpResponse {
        assert_eq!(arg["autorename"], false, "never autorename");
        assert_eq!(arg["mute"], true, "no notifications");
        assert_eq!(arg["strict_conflict"], true, "strict conflicts");
        let path = arg["path"].as_str().unwrap().to_owned();
        let current = self.files.get(&path).map(|(_, rev)| rev.as_str());
        let allowed = match arg["mode"][".tag"].as_str().unwrap() {
            "add" => current.is_none(),
            "update" => current.is_some() && current == arg["mode"]["update"].as_str(),
            other => panic!("unexpected mode {other}"),
        };
        if !allowed {
            return reply(409, &json!({"error_summary": "path/conflict/file/.."}));
        }
        self.writes += 1;
        let rev = format!("{:012x}", 0x5A00 + self.writes);
        self.files
            .insert(path.clone(), (body.to_vec(), rev.clone()));
        reply(
            200,
            &json!({"path_display": path, "rev": rev, "size": body.len()}),
        )
    }

    fn delete(&mut self, arg: &Value) -> HttpResponse {
        let path = arg["path"].as_str().unwrap();
        let current = self.files.get(path).map(|(_, rev)| rev.clone());
        match current {
            None => reply(409, &json!({"error_summary": "path_lookup/not_found/.."})),
            Some(rev) if Some(rev.as_str()) != arg["parent_rev"].as_str() => reply(
                409,
                &json!({"error_summary": "path_write/conflict/file/.."}),
            ),
            Some(_) => {
                self.files.remove(path);
                reply(
                    200,
                    &json!({"metadata": {".tag": "file", "path_display": path}}),
                )
            },
        }
    }

    fn token(&mut self, body: &[u8]) -> HttpResponse {
        let text = std::str::from_utf8(body).unwrap();
        let form: BTreeMap<&str, &str> = text
            .split('&')
            .map(|pair| pair.split_once('=').unwrap())
            .collect();
        assert_eq!(form["client_id"], APP_KEY, "client id");
        let granted = match form["grant_type"] {
            "refresh_token" => form["refresh_token"] == self.refresh,
            "authorization_code" => {
                let challenge = base64url(&Sha256::digest(form["code_verifier"].as_bytes()));
                form["code"] == CODE && challenge == self.challenge
            },
            other => panic!("unexpected grant {other}"),
        };
        if !granted {
            return reply(
                400,
                &json!({"error": "invalid_grant", "error_description": "detail"}),
            );
        }
        self.grants += 1;
        let access = format!("access-{}", self.grants);
        self.access.insert(access.clone());
        let tokens = json!({"access_token": access, "token_type": "bearer",
            "expires_in": 14_400, "refresh_token": self.refresh, "account_id": "dbid:test"});
        reply(200, &tokens)
    }
}

fn reply(status: u16, body: &Value) -> HttpResponse {
    HttpResponse {
        status,
        headers: BTreeMap::new(),
        body: body.to_string().into_bytes(),
    }
}
