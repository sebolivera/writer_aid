//! `cargo xtask shots [--only PREFIX]`: headless screenshots of the demo UI (those whose
//! name starts with PREFIX).

use serde::Deserialize;

use crate::editor;
use crate::failure::Failure;
use crate::shots_server::serve;
use crate::util::{cmd, read, root, run as run_cmd, say};

#[derive(Deserialize)]
struct Shot {
    name: String,
    route: String,
    theme: String,
    viewport: String,
}

#[derive(Deserialize)]
struct Shots {
    shot: Vec<Shot>,
}

fn geometry(viewport: &str) -> Result<(&'static str, &'static str), Failure> {
    match viewport {
        "desktop" => Ok(("--window-size=1440,900", "--force-device-scale-factor=1")),
        "phone" => Ok(("--window-size=412,915", "--force-device-scale-factor=2.625")),
        other => Err(Failure::new(
            "shots",
            &format!("unknown viewport `{other}`"),
        )),
    }
}

fn capture(shot: &Shot, port: u16) -> Result<String, Failure> {
    let (size, scale) = geometry(&shot.viewport)?;
    let out = root()
        .join("target/shots")
        .join(format!("{}.png", shot.name));
    let out_arg = format!("--screenshot={}", out.display());
    let url = format!("http://127.0.0.1:{port}{}?theme={}", shot.route, shot.theme);
    let args = [
        "--headless=new",
        "--disable-gpu",
        "--hide-scrollbars",
        size,
        scale,
        "--virtual-time-budget=5000",
        out_arg.as_str(),
        url.as_str(),
    ];
    run_cmd("shots", &mut cmd("google-chrome", &args))?;
    Ok(out.display().to_string())
}

/// Runs the command.
pub(crate) fn run(args: &[String]) -> Result<(), Failure> {
    let only = args
        .iter()
        .position(|arg| arg == "--only")
        .and_then(|at| args.get(at + 1));
    let config: Shots = toml::from_str(&read("shots", "crates/ui/shots.toml")?)
        .map_err(|error| Failure::new("shots", &format!("shots.toml: {error}")))?;
    let selected: Vec<&Shot> = config
        .shot
        .iter()
        .filter(|shot| only.is_none_or(|name| shot.name.starts_with(name.as_str())))
        .collect();
    if selected.is_empty() {
        return Err(Failure::new("shots", "no matching shot"));
    }
    editor::build()?;
    let dist = std::env::var_os("WA_SHOTS_DIST").map_or_else(
        || root().join("target/shots-dist"),
        std::path::PathBuf::from,
    );
    let dist_arg = dist.display().to_string();
    let mut trunk = cmd(
        "trunk",
        &[
            "build",
            "--release",
            "--features",
            "demo",
            "--dist",
            &dist_arg,
        ],
    );
    trunk.current_dir(root().join("crates/ui"));
    run_cmd("shots", &mut trunk)?;
    std::fs::create_dir_all(root().join("target/shots"))
        .map_err(|error| Failure::new("shots", &format!("output dir: {error}")))?;
    let port = serve(dist).map_err(|error| Failure::new("shots", &format!("server: {error}")))?;
    for shot in selected {
        say(&format!("✓ {}", capture(shot, port)?));
    }
    Ok(())
}
