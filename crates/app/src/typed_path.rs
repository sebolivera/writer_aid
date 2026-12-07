//! Folder paths the writer types: `~` for the home folder, full paths, and whether one
//! folder lies inside another on this system's disks.

use std::path::{Path, PathBuf};

use crate::error::AppError;

/// `path` as an absolute folder: `~` and `~/…` (also `~\…` on Windows) start at `home`;
/// anything else relative is refused. On Windows a full path has a drive (`C:\…`) or is a
/// network path (`\\server\share\…`).
pub(crate) fn absolute(path: &str, home: Option<&Path>) -> Result<PathBuf, AppError> {
    let path = path.trim();
    let folder = match (after_tilde(path, cfg!(windows)), home) {
        (Some(rest), Some(home)) => home.join(rest),
        (Some(_), None) => return Err(AppError::invalid("your home folder is unknown")),
        (None, _) => PathBuf::from(path),
    };
    if !folder.is_absolute() {
        return Err(AppError::invalid(
            "choose a folder by its full path, or one starting with ~/",
        ));
    }
    Ok(folder)
}

/// What follows `~` and a separator in `path`, if it starts there: `/`, and on `windows`
/// also `\`. `~user` forms are not home folders.
fn after_tilde(path: &str, windows: bool) -> Option<&str> {
    match path.strip_prefix('~')? {
        "" => Some(""),
        rest => rest
            .strip_prefix('/')
            .or_else(|| rest.strip_prefix('\\').filter(|_| windows)),
    }
}

/// Whether `path` is `base` or lies inside it. Both should be [`crate::export::resolved`].
/// Windows and macOS disks ignore case by default, so there names are compared that way.
pub(crate) fn is_within(path: &Path, base: &Path) -> bool {
    within(path, base, cfg!(any(windows, target_os = "macos")))
}

/// [`is_within`], ignoring the case of names when `fold` is set.
fn within(path: &Path, base: &Path, fold: bool) -> bool {
    if !fold {
        return path.starts_with(base);
    }
    let mut parts = path.components();
    base.components().all(|wanted| {
        parts.next().is_some_and(|part| {
            let lower = |text: &std::ffi::OsStr| text.to_string_lossy().to_lowercase();
            lower(part.as_os_str()) == lower(wanted.as_os_str())
        })
    })
}

#[cfg(test)]
mod tests {
    use std::path::{Path, PathBuf};

    use super::{absolute, after_tilde, within};

    #[test]
    fn a_tilde_is_followed_by_this_systems_separators() {
        let unix = [("~", Some("")), ("~/a/b", Some("a/b")), ("~\\a", None)];
        let windows = [
            ("~\\a\\b", Some("a\\b")),
            ("~/a", Some("a")),
            ("~", Some("")),
        ];
        for (typed, wanted) in unix {
            assert_eq!(after_tilde(typed, false), wanted, "unix {typed}");
        }
        for (typed, wanted) in windows {
            assert_eq!(after_tilde(typed, true), wanted, "windows {typed}");
        }
        for typed in ["~x", "~writer/x", "x~/", "/~/x"] {
            assert_eq!(after_tilde(typed, true), None, "{typed}");
        }
    }

    #[test]
    fn folders_inside_ignore_case_only_where_disks_do() {
        let base = Path::new("/Users/Writer/Library/App");
        let inside = Path::new("/users/writer/library/app/v2");
        assert!(!within(inside, base, false), "case matters on Linux");
        assert!(within(inside, base, true), "not on Windows or macOS");
        assert!(within(base, base, false), "the folder itself");
        let beside = Path::new("/Users/Writer/Library/Apples");
        assert!(!within(beside, base, true), "whole names only");
        assert!(
            !within(Path::new("/Users"), base, true),
            "a parent is not inside"
        );
    }

    #[cfg(unix)]
    #[test]
    fn a_tilde_starts_at_home() {
        let home = Some(Path::new("/home/writer"));
        let cases = [
            ("~", "/home/writer"),
            ("~/Backups/book", "/home/writer/Backups/book"),
            (" ~/x ", "/home/writer/x"),
            ("/srv/backup", "/srv/backup"),
        ];
        for (typed, wanted) in cases {
            assert_eq!(
                absolute(typed, home).unwrap(),
                PathBuf::from(wanted),
                "{typed}"
            );
        }
        for typed in ["Backups", "./x", "~writer/x", "~x", "", "~\\x"] {
            absolute(typed, home).unwrap_err();
        }
        absolute("~/x", None).unwrap_err();
    }

    #[cfg(windows)]
    #[test]
    fn windows_paths_need_a_drive_or_a_server() {
        let home = Some(Path::new(r"C:\Users\writer"));
        let cases = [
            ("~", r"C:\Users\writer"),
            (r"~\Backups\book", r"C:\Users\writer\Backups\book"),
            ("~/Backups", r"C:\Users\writer\Backups"),
            (r"D:\Backup", r"D:\Backup"),
            ("D:/Backup", r"D:\Backup"),
            (r"\\server\share\book", r"\\server\share\book"),
        ];
        for (typed, wanted) in cases {
            assert_eq!(
                absolute(typed, home).unwrap(),
                PathBuf::from(wanted),
                "{typed}"
            );
        }
        for typed in [r"\Backups", "D:Backups", "Backups", r".\x", "~x", ""] {
            absolute(typed, home).unwrap_err();
        }
    }
}
