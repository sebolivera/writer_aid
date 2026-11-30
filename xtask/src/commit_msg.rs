//! `cargo xtask commit-msg <file>`: Conventional Commits check.

use crate::failure::Failure;
use crate::util::read;

const TYPES: [&str; 11] = [
    "feat", "fix", "docs", "refactor", "test", "chore", "build", "ci", "perf", "style", "revert",
];

/// Validates one header line; returns the problem, if any.
pub(crate) fn validate(header: &str) -> Option<String> {
    if header.starts_with("Merge ") || header.starts_with("fixup! ") {
        return None;
    }
    let Some((prefix, subject)) = header.split_once(": ") else {
        return Some("expected `type(scope)!: subject`".to_owned());
    };
    let prefix = prefix.strip_suffix('!').unwrap_or(prefix);
    let (kind, scope) = match prefix.split_once('(') {
        Some((kind, rest)) => match rest.strip_suffix(')') {
            Some(scope) => (kind, Some(scope)),
            None => return Some("unclosed scope parenthesis".to_owned()),
        },
        None => (prefix, None),
    };
    if !TYPES.contains(&kind) {
        return Some(format!(
            "unknown type `{kind}`; use one of {}",
            TYPES.join(" ")
        ));
    }
    if scope.is_some_and(|s| s.is_empty() || s.contains(char::is_whitespace)) {
        return Some("scope must be non-empty and contain no spaces".to_owned());
    }
    if subject.trim().is_empty() {
        return Some("empty subject".to_owned());
    }
    if subject.chars().count() > 72 {
        return Some("subject longer than 72 characters".to_owned());
    }
    subject
        .ends_with('.')
        .then(|| "subject must not end with a period".to_owned())
}

/// Runs the command.
pub(crate) fn run(args: &[String]) -> Result<(), Failure> {
    let Some(file) = args.first() else {
        return Err(Failure::new(
            "commit-msg",
            "usage: cargo xtask commit-msg <file>",
        ));
    };
    let text = std::fs::read_to_string(file)
        .or_else(|_| read("commit-msg", file))
        .map_err(|_unreadable| Failure::new("commit-msg", &format!("cannot read {file}")))?;
    let header = text
        .lines()
        .find(|line| !line.starts_with('#') && !line.trim().is_empty());
    match header.and_then(validate) {
        Some(problem) => Err(Failure::new("commit-msg", &problem)),
        None if header.is_none() => Err(Failure::new("commit-msg", "empty commit message")),
        None => Ok(()),
    }
}

#[cfg(test)]
mod tests {
    use super::validate;

    #[test]
    fn accepts_good_headers() {
        assert_eq!(
            validate("feat(vault)!: add keyslots"),
            None,
            "scoped breaking"
        );
        assert_eq!(validate("fix: typo"), None, "plain");
    }

    #[test]
    fn rejects_bad_headers() {
        assert!(validate("added stuff").is_some(), "no type");
        assert!(validate("wip: x").is_some(), "unknown type");
        assert!(validate("fix: done.").is_some(), "period");
        assert!(
            validate(&format!("fix: {}", "a".repeat(73))).is_some(),
            "too long"
        );
    }
}
