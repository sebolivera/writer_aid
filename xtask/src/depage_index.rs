//! Reading the crates.io sparse index, with a per-day cache.

use std::path::Path;
use std::time::Duration;

use serde_json::Value;

use crate::dates::parse_timestamp;
use crate::util::write_atomic;

const USER_AGENT: &str = "writer-aid-xtask/0.1 (dependency age gate)";

/// A configured HTTP agent for the index.
pub(crate) fn agent() -> ureq::Agent {
    ureq::Agent::config_builder()
        .user_agent(USER_AGENT)
        .timeout_global(Some(Duration::from_secs(30)))
        .build()
        .into()
}

/// Sparse-index path of a crate name.
pub(crate) fn index_path(name: &str) -> String {
    let lower = name.to_lowercase();
    let take = |skip: usize| lower.chars().skip(skip).take(2).collect::<String>();
    match lower.chars().count() {
        1 => format!("1/{lower}"),
        2 => format!("2/{lower}"),
        3 => format!("3/{}/{lower}", lower.chars().take(1).collect::<String>()),
        _ => format!("{}/{}/{lower}", take(0), take(2)),
    }
}

/// The index body for a crate, from the cache directory or the network.
pub(crate) fn fetch(agent: &ureq::Agent, cache: &Path, name: &str) -> Result<String, String> {
    let file = cache.join(name.to_lowercase());
    if let Ok(body) = std::fs::read_to_string(&file) {
        return Ok(body);
    }
    let url = format!("https://index.crates.io/{}", index_path(name));
    let response = agent
        .get(&url)
        .call()
        .map_err(|error| format!("{name}: {error}"))?;
    let body = response
        .into_body()
        .read_to_string()
        .map_err(|error| format!("{name}: {error}"))?;
    if write_atomic(&file, body.as_bytes()).is_err() {
        return Ok(body);
    }
    Ok(body)
}

/// Publication time (epoch seconds) of `version`, when the index records one.
pub(crate) fn pubtime(body: &str, version: &str) -> Option<i64> {
    let entry = body
        .lines()
        .filter_map(|line| serde_json::from_str::<Value>(line).ok())
        .find(|entry| entry.get("vers").and_then(Value::as_str) == Some(version))?;
    entry
        .get("pubtime")
        .and_then(Value::as_str)
        .and_then(parse_timestamp)
}

#[cfg(test)]
mod tests {
    use super::{index_path, pubtime};

    #[test]
    fn index_paths() {
        assert_eq!(index_path("a"), "1/a", "one");
        assert_eq!(index_path("ab"), "2/ab", "two");
        assert_eq!(index_path("abc"), "3/a/abc", "three");
        assert_eq!(index_path("Serde"), "se/rd/serde", "long");
    }

    #[test]
    fn reads_pubtime() {
        let body =
            "{\"vers\":\"1.0.0\",\"pubtime\":\"1970-01-02T00:00:00Z\"}\n{\"vers\":\"1.0.1\"}\n";
        assert_eq!(pubtime(body, "1.0.0"), Some(86_400), "found");
        assert_eq!(pubtime(body, "1.0.1"), None, "no pubtime");
    }
}
