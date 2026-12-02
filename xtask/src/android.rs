//! `cargo xtask android build|install|run|shot NAME` for debug builds, and `release` and
//! `install-release` for real vaults.

mod release;

use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant, SystemTime};

use crate::failure::Failure;
use crate::util::{capture, cmd, read, root, run as run_cmd, say, write_atomic};

const GATE: &str = "android";
const APK_DIR: &str = "crates/app/gen/android/app/build/outputs/apk";

fn home() -> PathBuf {
    std::env::var_os("HOME").map_or_else(|| PathBuf::from("."), PathBuf::from)
}

/// Applies the Android toolchain environment, leaving values already set alone.
fn with_env(mut command: Command) -> Command {
    let sdk = home().join("Android/Sdk");
    let defaults = [
        ("ANDROID_HOME", sdk.display().to_string()),
        (
            "NDK_HOME",
            sdk.join("ndk/29.0.14206865").display().to_string(),
        ),
        ("JAVA_HOME", "/usr/lib/jvm/temurin-21-jdk".to_owned()),
    ];
    for (key, value) in defaults {
        if std::env::var_os(key).is_none() {
            command.env(key, value);
        }
    }
    command
}

fn sdk_tool(relative: &str, fallback: &str) -> String {
    let home =
        std::env::var_os("ANDROID_HOME").map_or_else(|| home().join("Android/Sdk"), PathBuf::from);
    let path = home.join(relative);
    if path.exists() {
        path.display().to_string()
    } else {
        fallback.to_owned()
    }
}

fn adb(args: &[&str]) -> Command {
    with_env(cmd(&sdk_tool("platform-tools/adb", "adb"), args))
}

/// The most recently built debug APK under `dir`, never a release one (older split or universal builds may sit next to it).
fn find_apk(dir: &Path) -> Option<PathBuf> {
    let mut found: Vec<(SystemTime, PathBuf)> = Vec::new();
    collect_apks(dir, &mut found);
    found
        .into_iter()
        .max_by_key(|(modified, _path)| *modified)
        .map(|(_modified, path)| path)
}

fn collect_apks(dir: &Path, found: &mut Vec<(SystemTime, PathBuf)>) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            collect_apks(&path, found);
        } else if is_debug_apk(&path) {
            let modified = entry
                .metadata()
                .and_then(|meta| meta.modified())
                .unwrap_or(SystemTime::UNIX_EPOCH);
            found.push((modified, path));
        }
    }
}

/// Whether `path` is an APK in Gradle's `debug` output folder.
fn is_debug_apk(path: &Path) -> bool {
    path.extension().is_some_and(|ext| ext == "apk")
        && path.parent().is_some_and(|dir| dir.ends_with("debug"))
}

fn build() -> Result<(), Failure> {
    let args = [
        "tauri", "android", "build", "--apk", "--debug", "--target", "x86_64", "--target",
        "aarch64", "--", "--locked",
    ];
    let mut command = with_env(cmd("cargo", &args));
    command.current_dir(root().join("crates/app"));
    run_cmd(GATE, &mut command)
}

fn install() -> Result<(), Failure> {
    let apk = find_apk(&root().join(APK_DIR))
        .ok_or_else(|| Failure::new(GATE, "no debug APK found; run `cargo xtask android build`"))?;
    let path = apk.display().to_string();
    run_cmd(GATE, &mut adb(&["install", "-r", &path]))
}

fn device_ready() -> bool {
    capture(GATE, &mut adb(&["shell", "getprop", "sys.boot_completed"]))
        .is_ok_and(|out| out.trim() == "1")
}

fn boot_emulator() -> Result<(), Failure> {
    if device_ready() {
        return Ok(());
    }
    say("starting emulator wa_phone");
    let program = sdk_tool("emulator/emulator", "emulator");
    let args = [
        "-avd",
        "wa_phone",
        "-no-window",
        "-no-audio",
        "-memory",
        "3072",
        "-gpu",
        "swiftshader_indirect",
    ];
    with_env(cmd(&program, &args))
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|error| Failure::new(GATE, &format!("cannot start emulator: {error}")))?;
    let start = Instant::now();
    while start.elapsed() < Duration::from_secs(300) {
        if device_ready() {
            return Ok(());
        }
        std::thread::sleep(Duration::from_secs(3));
    }
    Err(Failure::new(GATE, "emulator did not boot within 5 minutes"))
}

fn app_id() -> Result<String, Failure> {
    let text = read(GATE, "crates/app/tauri.conf.json")?;
    let json: serde_json::Value = serde_json::from_str(&text)
        .map_err(|error| Failure::new(GATE, &format!("tauri.conf.json: {error}")))?;
    json.get("identifier")
        .and_then(serde_json::Value::as_str)
        .map(str::to_owned)
        .ok_or_else(|| Failure::new(GATE, "tauri.conf.json has no identifier"))
}

fn run_app() -> Result<(), Failure> {
    boot_emulator()?;
    install()?;
    let id = app_id()?;
    let args = [
        "shell",
        "monkey",
        "-p",
        &id,
        "-c",
        "android.intent.category.LAUNCHER",
        "1",
    ];
    run_cmd(GATE, &mut adb(&args))
}

fn shot(name: &str) -> Result<(), Failure> {
    let mut command = adb(&["exec-out", "screencap", "-p"]);
    let output = command
        .output()
        .map_err(|error| Failure::new(GATE, &format!("adb: {error}")))?;
    if !output.status.success() {
        return Err(Failure::new(
            GATE,
            "adb screencap failed; is a device running?",
        ));
    }
    let dir = root().join("target/shots");
    let target = dir.join(format!("android-{name}.png"));
    std::fs::create_dir_all(&dir)
        .and_then(|()| write_atomic(&target, &output.stdout))
        .map_err(|error| Failure::new(GATE, &format!("saving screenshot: {error}")))?;
    say(&format!("✓ {}", target.display()));
    Ok(())
}

/// Runs the command.
pub(crate) fn run(args: &[String]) -> Result<(), Failure> {
    match args.first().map(String::as_str) {
        Some("build") => build(),
        Some("install") => install(),
        Some("release") => release::release(args.get(1..).unwrap_or_default()),
        Some("install-release") => release::install(),
        Some("run") => run_app(),
        Some("shot") => match args.get(1) {
            Some(name) => shot(name),
            None => Err(Failure::new(GATE, "usage: cargo xtask android shot NAME")),
        },
        Some(_) | None => Err(Failure::new(
            GATE,
            "usage: cargo xtask android build|install|run|shot NAME|release|install-release",
        )),
    }
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use super::is_debug_apk;

    #[test]
    fn install_never_picks_a_release_apk() {
        let debug = "universal/debug/app-universal-debug.apk";
        assert!(is_debug_apk(Path::new(debug)), "debug");
        let release = "universal/release/app-universal-release-unsigned.apk";
        assert!(!is_debug_apk(Path::new(release)), "release");
        assert!(!is_debug_apk(Path::new("universal/debug/out.json")), "json");
    }
}
