//! Window width classes.

/// Material 3 window width classes.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum WindowClass {
    /// Under 600 px: one pane, the navigation bar.
    #[default]
    Compact,
    /// 600 to 1023 px: rail, list and detail.
    Medium,
    /// 1024 px and wider: rail, list, detail and the inspector.
    Expanded,
}
