//! The words added to the spelling dictionary. They are kept encrypted in the vault, on a
//! hidden page of kind `dictionary`, so every device shares them (ADR 0022).

use serde::{Deserialize, Serialize};

use crate::Call;

/// Asks for the added words, sorted.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct GetDictionary;

impl Call for GetDictionary {
    const NAME: &'static str = "dictionary.get";
    type Reply = Vec<String>;
}

/// Adds one word; answers every added word, sorted.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct AddWord {
    /// The word as written; at most 64 characters, no line break.
    pub word: String,
}

impl Call for AddWord {
    const NAME: &'static str = "dictionary.add";
    type Reply = Vec<String>;
}

/// Removes every added word, on every copy of the dictionary page.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ClearDictionary;

impl Call for ClearDictionary {
    const NAME: &'static str = "dictionary.clear";
    type Reply = Vec<String>;
}
