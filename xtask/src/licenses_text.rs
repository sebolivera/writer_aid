//! The pure part of `cargo xtask licenses`: standard texts, grouping, the rendered file.

use std::collections::{BTreeMap, BTreeSet};

/// One third-party component and the license texts that come with it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Component {
    /// Name and version, such as `serde 1.0.200`.
    pub label: String,
    /// Its license texts, in file-name order.
    pub texts: Vec<String>,
}

/// License texts shared by several components.
#[derive(Debug, PartialEq, Eq)]
pub(crate) struct Group {
    /// Components using this text, sorted.
    pub used_by: Vec<String>,
    /// The text, as shipped by the first of them.
    pub text: String,
}

const MIT: &str = include_str!("../licenses/MIT.txt");
const BSD_3: &str = include_str!("../licenses/BSD-3-Clause.txt");
const MPL_2: &str = include_str!("../licenses/MPL-2.0.txt");
/// The standard Apache License 2.0 text (also what the Material Symbols icons use).
pub(crate) const APACHE_2: &str = include_str!("../../LICENSE-APACHE");

/// For a choice (`A OR B`), the license whose text is used: the first one found here.
const PREFERENCE: [&str; 4] = ["MIT", "Apache-2.0", "BSD-3-Clause", "MPL-2.0"];

/// The standard text of one license, with `holders` on the copyright line.
fn standard(id: &str, holders: &str) -> Option<String> {
    match id {
        "MIT" => Some(MIT.replace("<holders>", holders)),
        "BSD-3-Clause" => Some(BSD_3.replace("<holders>", holders)),
        "Apache-2.0" => Some(APACHE_2.to_owned()),
        "MPL-2.0" => Some(MPL_2.to_owned()),
        _ => None,
    }
}

/// The license identifiers of an SPDX expression, without operators and exceptions.
fn license_ids(spdx: &str) -> Vec<&str> {
    let mut ids = Vec::new();
    let mut exception = false;
    let tokens = spdx
        .split(|c: char| c.is_whitespace() || c == '(' || c == ')' || c == '/')
        .filter(|token| !token.is_empty());
    for token in tokens {
        match token {
            "OR" | "AND" => {},
            "WITH" => exception = true,
            _ if exception => exception = false,
            id => ids.push(id),
        }
    }
    ids
}

/// Standard texts for a component that ships no license file: every license of an `AND`
/// expression, otherwise the preferred one of the choice.
pub(crate) fn fallback(spdx: &str, holders: &str) -> Result<Vec<String>, String> {
    let ids = license_ids(spdx);
    let chosen: Vec<&str> = if spdx.contains(" AND ") {
        ids
    } else {
        PREFERENCE
            .iter()
            .copied()
            .find(|wanted| ids.contains(wanted))
            .into_iter()
            .collect()
    };
    if chosen.is_empty() {
        return Err(format!("no standard license text for `{spdx}`"));
    }
    chosen
        .into_iter()
        .map(|id| standard(id, holders).ok_or_else(|| format!("no standard text for {id}")))
        .collect()
}

/// Unix line endings, no trailing spaces, no blank lines around the text.
pub(crate) fn tidy(text: &str) -> String {
    let lines: Vec<&str> = text.lines().map(str::trim_end).collect();
    lines.join("\n").trim_matches('\n').to_owned()
}

/// Sorts `@lezer/lr` with `lexical` and `Literata` with `libc`: by lower case, then as is.
fn sort_key(label: &str) -> (String, String) {
    (
        label.trim_start_matches('@').to_lowercase(),
        label.to_owned(),
    )
}

/// One copy of each text, with the components that use it. Texts that differ only in
/// spacing count as the same. Sorted by the first component, so the output is stable.
pub(crate) fn group(components: &[Component]) -> Vec<Group> {
    let mut sorted: Vec<&Component> = components.iter().collect();
    sorted.sort_by_key(|component| sort_key(&component.label));
    let mut by_text: BTreeMap<String, (String, BTreeSet<String>)> = BTreeMap::new();
    for component in sorted {
        for text in &component.texts {
            let text = tidy(text);
            if text.is_empty() {
                continue;
            }
            let key = text.split_whitespace().collect::<Vec<_>>().join(" ");
            by_text
                .entry(key)
                .or_insert_with(|| (text, BTreeSet::new()))
                .1
                .insert(component.label.clone());
        }
    }
    let mut groups: Vec<Group> = by_text
        .into_values()
        .map(|(text, used_by)| {
            let mut used_by: Vec<String> = used_by.into_iter().collect();
            used_by.sort_by_key(|label| sort_key(label));
            Group { used_by, text }
        })
        .collect();
    groups.sort_by_cached_key(|group| {
        group
            .used_by
            .iter()
            .map(|l| sort_key(l))
            .collect::<Vec<_>>()
    });
    groups
}

const RULE: &str = "================================";

/// The whole file: a short introduction, where to get MPL-2.0 sources, then every text.
pub(crate) fn render(components: usize, mpl_sources: &[String], groups: &[Group]) -> String {
    let intro = format!(
        "Writer Aid: open-source licenses\n\n\
         Writer Aid is free software under the MIT or Apache-2.0 license, at your option.\n\
         It is built with {components} open-source components, listed below with the \
         {} license texts they come with.\n",
        groups.len()
    );
    let sources: String = if mpl_sources.is_empty() {
        String::new()
    } else {
        let lines = mpl_sources
            .iter()
            .map(|s| format!("  {s}\n"))
            .collect::<Vec<_>>()
            .concat();
        format!(
            "\nThese components are under the Mozilla Public License 2.0 and used unchanged. \
             Their source code is available at:\n{lines}"
        )
    };
    let texts = groups
        .iter()
        .map(|g| {
            format!(
                "\n{RULE}\nUsed by: {}\n{RULE}\n\n{}\n",
                g.used_by.join(", "),
                g.text
            )
        })
        .collect::<Vec<_>>()
        .concat();
    format!("{intro}{sources}{texts}")
}
