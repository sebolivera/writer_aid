//! Counting suppressions in TOML configuration files.

use toml::{Table, Value};

fn parse(text: &str) -> Option<Table> {
    toml::from_str::<Table>(text).ok()
}

fn at<'a>(table: &'a Table, path: &[&str]) -> Option<&'a Value> {
    let (first, rest) = path.split_first()?;
    let mut value = table.get(*first)?;
    for key in rest {
        value = value.as_table()?.get(*key)?;
    }
    Some(value)
}

fn array_len(table: &Table, path: &[&str]) -> usize {
    at(table, path)
        .and_then(Value::as_array)
        .map_or(0, Vec::len)
}

fn is_allow(value: &Value) -> bool {
    value.as_str() == Some("allow")
        || value
            .as_table()
            .and_then(|t| t.get("level"))
            .and_then(Value::as_str)
            == Some("allow")
}

fn allows_in(lints: Option<&Value>) -> usize {
    lints.and_then(Value::as_table).map_or(0, |tools| {
        tools
            .values()
            .filter_map(Value::as_table)
            .flat_map(Table::values)
            .filter(|v| is_allow(v))
            .count()
    })
}

/// Lint entries set to `allow` in a `Cargo.toml`.
pub(crate) fn manifest_allows(text: &str) -> usize {
    let Some(table) = parse(text) else { return 0 };
    allows_in(at(&table, &["workspace", "lints"])).saturating_add(allows_in(table.get("lints")))
}

/// Advisory ignores in `deny.toml`.
pub(crate) fn advisory_ignores(text: &str) -> usize {
    parse(text).map_or(0, |table| array_len(&table, &["advisories", "ignore"]))
}

/// Ban skips (`skip` and `skip-tree`) in `deny.toml`.
pub(crate) fn bans_skips(text: &str) -> usize {
    parse(text).map_or(0, |table| {
        array_len(&table, &["bans", "skip"])
            .saturating_add(array_len(&table, &["bans", "skip-tree"]))
    })
}

/// Entries of a cargo-vet `[exemptions]` or `[trusted]` table.
pub(crate) fn vet_entries(text: &str, section: &str) -> usize {
    let Some(table) = parse(text) else { return 0 };
    match table.get(section) {
        Some(Value::Table(entries)) => entries
            .values()
            .filter_map(Value::as_array)
            .map(Vec::len)
            .sum(),
        Some(Value::Array(entries)) => entries.len(),
        Some(_) | None => 0,
    }
}

fn ignore_entries(value: &Value) -> usize {
    match value {
        Value::Table(table) => table
            .iter()
            .map(|(key, inner)| {
                let own = if key.starts_with("extend-ignore") {
                    entries(inner)
                } else {
                    0
                };
                own.saturating_add(ignore_entries(inner))
            })
            .sum(),
        Value::String(_)
        | Value::Integer(_)
        | Value::Float(_)
        | Value::Boolean(_)
        | Value::Datetime(_)
        | Value::Array(_) => 0,
    }
}

fn entries(value: &Value) -> usize {
    match value {
        Value::Array(items) => items.len(),
        Value::Table(table) => table.len(),
        Value::String(_)
        | Value::Integer(_)
        | Value::Float(_)
        | Value::Boolean(_)
        | Value::Datetime(_) => 1,
    }
}

/// `extend-ignore-*` entries in `typos.toml`.
pub(crate) fn typos_ignores(text: &str) -> usize {
    parse(text).map_or(0, |table| ignore_entries(&Value::Table(table)))
}

/// Entries of the dep-age allowlist.
pub(crate) fn dep_age_allowlist(text: &str) -> usize {
    parse(text).map_or(0, |table| array_len(&table, &["allow"]))
}

#[cfg(test)]
mod tests {
    use super::{advisory_ignores, bans_skips, manifest_allows, typos_ignores, vet_entries};

    #[test]
    fn counts_manifest_allows() {
        let text = "[workspace.lints.clippy]\na = \"allow\"\nb = { level = \"allow\", priority = 1 }\nc = \"deny\"\n[lints]\nworkspace = true\n";
        assert_eq!(manifest_allows(text), 2, "two allows");
    }

    #[test]
    fn counts_deny_and_vet() {
        let deny =
            "[advisories]\nignore = [\"a\", \"b\"]\n[bans]\nskip = [\"x\"]\nskip-tree = [\"y\"]\n";
        assert_eq!(
            (advisory_ignores(deny), bans_skips(deny)),
            (2, 2),
            "deny counts"
        );
        let vet = "[[exemptions.foo]]\nversion = \"1\"\n[[exemptions.bar]]\nversion = \"2\"\n";
        assert_eq!(vet_entries(vet, "exemptions"), 2, "vet exemptions");
    }

    #[test]
    fn counts_typos_ignores_not_words() {
        let text =
            "[default]\nextend-ignore-re = [\"a\", \"b\"]\n[default.extend-words]\nTK = \"TK\"\n";
        assert_eq!(typos_ignores(text), 2, "only ignore keys");
    }
}
