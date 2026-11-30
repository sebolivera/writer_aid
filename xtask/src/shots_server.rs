//! A tiny static file server for the screenshot build.

use std::io::{BufRead as _, BufReader, Write as _};
use std::net::{TcpListener, TcpStream};
use std::path::{Component, Path, PathBuf};

/// Content type for a file name.
pub(crate) fn mime(path: &Path) -> &'static str {
    match path.extension().and_then(|ext| ext.to_str()) {
        Some("html") => "text/html; charset=utf-8",
        Some("js") => "text/javascript; charset=utf-8",
        Some("css") => "text/css; charset=utf-8",
        Some("wasm") => "application/wasm",
        Some("json") => "application/json",
        Some("svg") => "image/svg+xml",
        Some("png") => "image/png",
        Some("woff2") => "font/woff2",
        Some("woff") => "font/woff",
        Some("ttf") => "font/ttf",
        Some("ico") => "image/x-icon",
        Some(_) | None => "application/octet-stream",
    }
}

fn resolve(dist: &Path, target: &str) -> Option<PathBuf> {
    let clean = target.split(['?', '#']).next().unwrap_or_default();
    let relative = Path::new(clean.trim_start_matches('/'));
    if relative
        .components()
        .any(|part| !matches!(part, Component::Normal(_)))
    {
        return None;
    }
    let candidate = dist.join(relative);
    if candidate.is_file() {
        Some(candidate)
    } else {
        Some(dist.join("index.html"))
    }
}

fn respond(mut stream: TcpStream, dist: &Path) -> std::io::Result<()> {
    let mut line = String::new();
    BufReader::new(stream.try_clone()?).read_line(&mut line)?;
    let target = line.split_whitespace().nth(1).unwrap_or("/");
    let Some(path) = resolve(dist, target) else {
        return stream.write_all(
            b"HTTP/1.1 400 Bad Request\r\nContent-Length: 0\r\nConnection: close\r\n\r\n",
        );
    };
    let body = std::fs::read(&path)?;
    let head = format!(
        "HTTP/1.1 200 OK\r\nContent-Type: {}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
        mime(&path),
        body.len()
    );
    stream.write_all(head.as_bytes())?;
    stream.write_all(&body)
}

/// Starts serving `dist` on a free local port in the background; returns the port.
pub(crate) fn serve(dist: PathBuf) -> std::io::Result<u16> {
    let listener = TcpListener::bind("127.0.0.1:0")?;
    let port = listener.local_addr()?.port();
    std::thread::spawn(move || {
        for stream in listener.incoming().flatten() {
            let dist = dist.clone();
            std::thread::spawn(move || respond(stream, &dist));
        }
    });
    Ok(port)
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use super::{mime, resolve};

    #[test]
    fn wasm_mime() {
        assert_eq!(mime(Path::new("a.wasm")), "application/wasm", "wasm");
    }

    #[test]
    fn rejects_traversal() {
        assert_eq!(resolve(Path::new("/d"), "/../etc/passwd"), None, "dotdot");
    }
}
