//! `cargo xtask android release` and `install-release`: the APK for real vaults.
//!
//! The password is typed into apksigner's own prompt: xtask never sees it, so it reaches no
//! argument, variable, file or log.

use std::fs;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};

use super::{APK_DIR, GATE, adb, sdk_tool, with_env};
use crate::failure::Failure;
use crate::util::{cmd, root, run as run_cmd, say, warn};

const USAGE: &str = "usage: cargo xtask android release --ks PATH [--alias writer-aid]";
const UNSIGNED: &str = "universal/release/app-universal-release-unsigned.apk";
const BUILD_TOOLS: &str = "build-tools/37.0.0";
const BUILD: [&str; 8] = [
    "tauri", "android", "build", "--apk", "--target", "aarch64", "--", "--locked",
];

/// The key to sign with.
#[derive(Debug, PartialEq, Eq)]
struct Key {
    store: String,
    alias: String,
}

fn fail(message: &str) -> Failure {
    Failure::new(GATE, message)
}

/// Reads the arguments; anything else, such as a password option, is refused.
fn parse(args: &[String]) -> Result<Key, Failure> {
    let mut store = None;
    let mut alias = "writer-aid".to_owned();
    let mut rest = args.iter();
    while let Some(flag) = rest.next() {
        let value = rest.next().ok_or_else(|| fail(USAGE))?;
        match flag.as_str() {
            "--ks" => store = Some(value.clone()),
            "--alias" => alias.clone_from(value),
            _ => return Err(fail(USAGE)),
        }
    }
    let store = store.ok_or_else(|| fail(USAGE))?;
    Ok(Key { store, alias })
}

/// The keystore's real path, refused when it, or a link to it, is in `repo`.
fn outside(repo: &Path, store: &Path) -> Result<PathBuf, Failure> {
    let io = |error: std::io::Error| fail(&format!("cannot use the keystore: {error}"));
    let repo = repo.canonicalize().map_err(io)?;
    let real = store.canonicalize().map_err(io)?;
    let folder = match store.parent() {
        Some(parent) if !parent.as_os_str().is_empty() => parent.canonicalize().map_err(io)?,
        Some(_) | None => std::env::current_dir().map_err(io)?,
    };
    if real.starts_with(&repo) || folder.starts_with(&repo) {
        return Err(fail("keep the keystore outside the repository"));
    }
    if !real.is_file() {
        return Err(fail("the keystore is not a file"));
    }
    Ok(real)
}

fn remove(path: &Path) -> Result<(), Failure> {
    match fs::remove_file(path) {
        Err(error) if error.kind() != ErrorKind::NotFound => {
            Err(fail(&format!("cannot remove {}: {error}", path.display())))
        },
        Ok(()) | Err(_) => Ok(()),
    }
}

/// Output that is not verified yet, deleted when dropped: on success, on every failure
/// path and on a panic. A killed build leaves it for the next start to delete.
struct Unverified<'a>([&'a Path; 3]);

impl Drop for Unverified<'_> {
    fn drop(&mut self) {
        for path in self.0 {
            if remove(path).is_err() {
                warn(&format!("cannot remove {}", path.display()));
            }
        }
    }
}

fn tool(name: &str, args: &[&str]) -> Result<(), Failure> {
    let program = sdk_tool(&format!("{BUILD_TOOLS}/{name}"), name);
    run_cmd(GATE, &mut with_env(cmd(&program, args)))
}

/// The one signed APK `release` makes and `install-release` installs.
fn signed_apk() -> PathBuf {
    root().join("target/android/writer-aid.apk")
}

/// Builds for phones, aligns, signs and verifies; only a verified APK gets the final name.
pub(super) fn release(args: &[String]) -> Result<(), Failure> {
    let key = parse(args)?;
    let store = outside(&root(), Path::new(&key.store))?;
    let unsigned = root().join(APK_DIR).join(UNSIGNED);
    let apk = signed_apk();
    let aligned = apk.with_file_name("aligned.apk");
    let unverified = apk.with_file_name("unverified.apk");
    for old in [&unsigned, &apk, &aligned, &unverified] {
        remove(old)?;
    }
    let _cleanup = Unverified([&unsigned, &aligned, &unverified]);
    let mut build = with_env(cmd("cargo", &BUILD));
    run_cmd(GATE, build.current_dir(root().join("crates/app")))?;
    fs::create_dir_all(root().join("target/android"))
        .map_err(|error| fail(&format!("output folder: {error}")))?;
    let text = |path: &Path| path.display().to_string();
    let (from, to, out) = (text(&unsigned), text(&aligned), text(&unverified));
    tool("zipalign", &["-f", "-P", "16", "4", &from, &to])?;
    say("apksigner asks for the keystore password");
    let store = text(&store);
    let mut sign = vec!["sign", "--ks", &store, "--ks-key-alias", &key.alias];
    sign.extend(["--v4-signing-enabled", "false", "--out", &out, &to]);
    tool("apksigner", &sign)?;
    tool("zipalign", &["-c", "-P", "16", "4", &out])?;
    tool("apksigner", &["verify", "--print-certs", &out])?;
    fs::rename(&unverified, &apk).map_err(|error| fail(&format!("saving: {error}")))?;
    say(&format!("✓ {}", apk.display()));
    Ok(())
}

/// Installs exactly the APK [`release`] made, keeping the app's data. It never uninstalls:
/// that would delete the phone's vault.
pub(super) fn install() -> Result<(), Failure> {
    let apk = signed_apk();
    if !apk.is_file() {
        return Err(fail(
            "no signed APK; run `cargo xtask android release --ks PATH`",
        ));
    }
    let path = apk.display().to_string();
    run_cmd(GATE, &mut adb(&["install", "-r", &path]))
}

#[cfg(test)]
mod tests {
    use std::fs;

    use super::{Failure, Key, Unverified, fail, outside, parse};
    use crate::util::root;

    fn args(text: &str) -> Vec<String> {
        text.split(' ').map(str::to_owned).collect()
    }

    #[test]
    fn only_the_keystore_and_alias_are_accepted() {
        let key = parse(&args("--ks /keys/a.jks")).unwrap();
        let expected = Key {
            store: "/keys/a.jks".to_owned(),
            alias: "writer-aid".to_owned(),
        };
        assert_eq!(key, expected, "default alias");
        let named = parse(&args("--alias mine --ks /keys/a.jks")).unwrap();
        assert_eq!(named.alias, "mine", "alias");
        for bad in ["--alias mine", "--ks", "--ks a --ks-pass pass:x"] {
            assert!(parse(&args(bad)).is_err(), "{bad} refused");
        }
    }

    #[test]
    fn a_keystore_in_the_repository_is_refused() {
        let inside = root().join("xtask/Cargo.toml");
        assert!(outside(&root(), &inside).is_err(), "inside");
        let sneaky = root().join("xtask/../xtask/Cargo.toml");
        assert!(outside(&root(), &sneaky).is_err(), "with dots");
        let elsewhere = root().join("xtask/src");
        assert!(outside(&elsewhere, &inside).is_ok(), "outside");
        let missing = root().join("no-such.jks");
        assert!(outside(&elsewhere, &missing).is_err(), "missing");
    }

    #[test]
    fn unverified_output_never_survives_a_failure() {
        let dir = root().join("target/xtask-test-unverified");
        fs::create_dir_all(&dir).unwrap();
        let files = ["unsigned", "aligned", "unverified"].map(|name| dir.join(name));
        for file in &files {
            fs::File::create(file).unwrap();
        }
        let failing = || -> Result<(), Failure> {
            let [unsigned, aligned, unverified] = &files;
            let _cleanup = Unverified([unsigned, aligned, unverified]);
            Err(fail("a tool failed"))
        };
        assert!(failing().is_err(), "the failure is reported");
        let left = files.iter().filter(|file| file.exists()).count();
        fs::remove_dir_all(&dir).unwrap();
        assert_eq!(left, 0, "nothing unverified is left");
    }
}
