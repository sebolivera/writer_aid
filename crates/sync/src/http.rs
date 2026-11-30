//! A minimal blocking HTTP client, so remotes can be tested against in-process fakes.

use std::collections::BTreeMap;
use std::fmt;
use std::time::Duration;

use crate::error::SyncError;

/// Largest response body read, far above any vault file.
const MAX_BODY: u64 = 256 * 1024 * 1024;

/// A response with any status code.
#[derive(Clone, PartialEq, Eq)]
pub struct HttpResponse {
    /// HTTP status code.
    pub status: u16,
    /// Headers by lowercase name.
    pub headers: BTreeMap<String, String>,
    /// The body.
    pub body: Vec<u8>,
}

impl fmt::Debug for HttpResponse {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("HttpResponse")
            .field("status", &self.status)
            .field("headers", &self.headers.keys().collect::<Vec<_>>())
            .field("body_len", &self.body.len())
            .finish()
    }
}

/// Sends HTTPS POST requests, the only method remotes need.
pub trait Http {
    /// POSTs `body` to `url` with `headers` and returns the response, whatever its status.
    ///
    /// # Errors
    /// `Offline` when the server cannot be reached; `Protocol` for a request that cannot
    /// be sent.
    fn post(
        &mut self,
        url: &str,
        headers: &[(&str, &str)],
        body: &[u8],
    ) -> Result<HttpResponse, SyncError>;
}

/// [`Http`] over `ureq` and rustls: HTTPS only, timeouts, no redirects, no compression.
#[derive(Debug)]
pub struct UreqHttp {
    agent: ureq::Agent,
}

impl UreqHttp {
    /// A client for HTTPS endpoints.
    pub fn new() -> Self {
        Self::with_https_only(true)
    }

    fn with_https_only(https_only: bool) -> Self {
        let config = ureq::Agent::config_builder()
            .https_only(https_only)
            .http_status_as_error(false)
            .accept_encoding("")
            .user_agent("writer-aid")
            .max_redirects(0)
            .timeout_connect(Some(Duration::from_secs(15)))
            .timeout_per_read(Some(Duration::from_secs(30)))
            .timeout_per_write(Some(Duration::from_secs(30)))
            .timeout_global(Some(Duration::from_secs(300)))
            .build();
        Self {
            agent: config.new_agent(),
        }
    }
}

impl Default for UreqHttp {
    fn default() -> Self {
        Self::new()
    }
}

impl Http for UreqHttp {
    fn post(
        &mut self,
        url: &str,
        headers: &[(&str, &str)],
        body: &[u8],
    ) -> Result<HttpResponse, SyncError> {
        let mut request = self.agent.post(url);
        for &(name, value) in headers {
            request = request.header(name, value);
        }
        let mut response = request.send(body).map_err(|err| transport(&err))?;
        let status = response.status().as_u16();
        let reply_headers = response
            .headers()
            .iter()
            .filter_map(|(name, value)| {
                Some((name.as_str().to_owned(), value.to_str().ok()?.to_owned()))
            })
            .collect();
        let reply_body = response
            .body_mut()
            .with_config()
            .limit(MAX_BODY)
            .read_to_vec()
            .map_err(|err| transport(&err))?;
        Ok(HttpResponse {
            status,
            headers: reply_headers,
            body: reply_body,
        })
    }
}

/// Network trouble is `Offline`; anything else is a `Protocol` error.
fn transport(err: &ureq::Error) -> SyncError {
    let unreachable = matches!(
        err,
        ureq::Error::Io(_)
            | ureq::Error::Timeout(_)
            | ureq::Error::HostNotFound
            | ureq::Error::ConnectionFailed
            | ureq::Error::ConnectProxyFailed(_)
            | ureq::Error::Tls(_)
            | ureq::Error::Rustls(_)
    );
    if unreachable {
        SyncError::Offline(err.to_string())
    } else {
        SyncError::Protocol(err.to_string())
    }
}

#[cfg(test)]
mod tests {
    use std::io::{Read as _, Write as _};
    use std::net::TcpListener;
    use std::thread;

    use super::UreqHttp;
    use crate::{Http, SyncError};

    const REPLY: &[u8] = b"HTTP/1.1 409 Conflict\r\nContent-Length: 4\r\nX-Probe: yes\r\n\r\npong";

    #[test]
    fn posts_headers_and_body_and_returns_any_status() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}/probe", listener.local_addr().unwrap());
        let server = thread::spawn(move || {
            let (mut stream, _) = listener.accept().unwrap();
            let mut request = Vec::new();
            let mut chunk = [0_u8; 1024];
            while !request.ends_with(b"ping") {
                let n = stream.read(&mut chunk).unwrap();
                assert!(n > 0, "request ended early");
                request.extend_from_slice(&chunk[..n]);
            }
            stream.write_all(REPLY).unwrap();
            String::from_utf8(request).unwrap().to_ascii_lowercase()
        });
        let mut http = UreqHttp::with_https_only(false);
        let response = http.post(&url, &[("X-Arg", "1")], b"ping").unwrap();
        assert_eq!(response.status, 409, "status passes through");
        assert_eq!(
            response.headers.get("x-probe").map(String::as_str),
            Some("yes"),
            "header"
        );
        assert_eq!(response.body, b"pong", "body read");
        assert!(
            !format!("{response:?}").contains("pong"),
            "debug hides the body"
        );
        let request = server.join().unwrap();
        assert!(request.contains("x-arg: 1"), "custom header sent");
        assert!(
            !request.contains("accept-encoding"),
            "no compressed replies requested"
        );
    }

    #[test]
    fn refuses_plain_http_and_reports_unreachable_servers() {
        let refused = UreqHttp::default().post("http://127.0.0.1:9/x", &[], b"");
        assert!(
            matches!(refused, Err(SyncError::Protocol(_))),
            "plain HTTP refused"
        );
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}/x", listener.local_addr().unwrap());
        drop(listener);
        let unreachable = UreqHttp::with_https_only(false).post(&url, &[], b"");
        assert!(
            matches!(unreachable, Err(SyncError::Offline(_))),
            "closed port is offline"
        );
    }
}
