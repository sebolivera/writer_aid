//! The manifest at the root of a backup export, and what an export covers.

use serde::{Deserialize, Serialize};

use crate::ids::PageId;
use crate::page::Extra;

/// Version of the export layout this app writes and the newest it reads (ADR 0015).
pub const EXPORT_FORMAT: u32 = 1;

/// File name of the manifest, at the root of the export folder.
pub const MANIFEST_FILE: &str = "writer-aid-export.json";
/// The manifest key holding the format number.
pub(crate) const FORMAT_KEY: &str = "writer-aid-export";

/// What an export covers.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum ExportScope {
    /// Every live page.
    #[default]
    Vault,
    /// A page and every live page under it, of any kind.
    Subtree {
        /// The top page.
        root: PageId,
    },
    /// Only these pages.
    Pages {
        /// The pages.
        ids: Vec<PageId>,
    },
}

/// The manifest: format marker, who wrote the export, when, and what it covers.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ExportManifest {
    /// The export format, [`EXPORT_FORMAT`] when written by this app.
    #[serde(rename = "writer-aid-export")]
    pub format: u32,
    /// Version of the app that wrote it.
    #[serde(default)]
    pub app_version: String,
    /// When it was written, as ISO 8601 UTC text.
    #[serde(default)]
    pub exported: String,
    /// What it covers.
    #[serde(default)]
    pub scope: ExportScope,
    /// How many page files it holds.
    #[serde(default)]
    pub pages: u32,
    /// How many snapshot files it holds.
    #[serde(default)]
    pub snapshots: u32,
    /// How many reading marks its marks file holds; left out when none (added in 0.5).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub marks: Option<u32>,
    /// A line for whoever opens the folder.
    #[serde(default)]
    pub note: String,
    /// Keys this version does not know.
    #[serde(flatten)]
    pub extra: Extra,
}

/// The warning written into every manifest.
pub(super) const NOTE: &str = "Plain-text backup written by Writer Aid. These files are NOT \
    encrypted: anyone who can open this folder can read them. Import it back from the app.";

#[cfg(test)]
mod tests {
    use super::{ExportManifest, ExportScope};

    #[test]
    fn scopes_are_tagged_and_unknown_keys_kept() {
        let text = r#"{"writer-aid-export":1,"scope":{"type":"subtree",
            "root":"00000000000000000000000001"},"later":true}"#;
        let manifest: ExportManifest = serde_json::from_str(text).unwrap();
        let root = crate::ids::PageId::parse("00000000000000000000000001").unwrap();
        assert_eq!(
            manifest.scope,
            ExportScope::Subtree { root },
            "tag picks the scope"
        );
        assert_eq!(manifest.extra.len(), 1, "unknown key kept");
        let bare: ExportManifest = serde_json::from_str(r#"{"writer-aid-export":1}"#).unwrap();
        assert_eq!(bare.scope, ExportScope::Vault, "defaults to the vault");
    }
}
