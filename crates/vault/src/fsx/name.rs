//! Whether one file or folder name stays where it is put on this system.

/// Device names Windows opens instead of a file, whatever the extension.
const DEVICES: [&str; 6] = ["CON", "PRN", "AUX", "NUL", "CONIN$", "CONOUT$"];
/// Characters Windows refuses in a name, or reads as a stream (`:`).
const WINDOWS_FORBIDDEN: [char; 7] = ['<', '>', ':', '"', '|', '?', '*'];

/// Whether `name` is one plain name: not empty, `.` or `..`, and without `\` or NUL.
///
/// On Windows also without `:` (a hidden stream, or a drive), characters it refuses,
/// controls, a trailing dot or space (which it drops), or a device name such as `CON`
/// or `com1.md`. Join only plain names to a folder and the path cannot leave it.
pub fn plain_name(name: &str) -> bool {
    plain_name_on(name, cfg!(windows))
}

/// [`plain_name`] by the rules of Windows when `windows` is set.
pub(super) fn plain_name_on(name: &str, windows: bool) -> bool {
    let plain = !name.is_empty() && name != "." && name != ".." && !name.contains(['\\', '\0']);
    plain && (!windows || windows_safe(name))
}

/// The extra rules of Windows names.
fn windows_safe(name: &str) -> bool {
    let odd = |ch: char| ch.is_control() || WINDOWS_FORBIDDEN.contains(&ch);
    let stem = name.split('.').next().unwrap_or(name).trim_end_matches(' ');
    !name.contains(odd) && !name.ends_with(['.', ' ']) && !is_device(stem)
}

/// Whether `stem`, the name before its first dot, names a Windows device.
fn is_device(stem: &str) -> bool {
    let upper = stem.to_uppercase();
    let numbered = |prefix: &str| {
        upper.strip_prefix(prefix).is_some_and(|number| {
            let mut chars = number.chars();
            matches!(
                (chars.next(), chars.next()),
                (Some('0'..='9' | '¹' | '²' | '³'), None)
            )
        })
    };
    DEVICES.contains(&upper.as_str()) || numbered("COM") || numbered("LPT")
}
