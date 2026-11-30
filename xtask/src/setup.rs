//! `cargo xtask setup`: git hooks and tool versions from `quality/tools.toml`.

use serde::Deserialize;

use crate::failure::Failure;
use crate::util::{cmd, read, run as run_cmd, say};

#[derive(Deserialize)]
struct Tool {
    name: String,
    version: String,
    check: Vec<String>,
}

#[derive(Deserialize)]
struct Tools {
    tool: Vec<Tool>,
}

fn installed(tool: &Tool) -> bool {
    let Some((program, args)) = tool.check.split_first() else {
        return false;
    };
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    cmd(program, &args)
        .output()
        .is_ok_and(|out| String::from_utf8_lossy(&out.stdout).contains(&tool.version))
}

/// Runs the command.
pub(crate) fn run(_args: &[String]) -> Result<(), Failure> {
    run_cmd(
        "setup",
        &mut cmd("git", &["config", "core.hooksPath", ".githooks"]),
    )?;
    say("✓ git hooks path set to .githooks");
    let tools: Tools = toml::from_str(&read("setup", "quality/tools.toml")?)
        .map_err(|error| Failure::new("setup", &format!("tools.toml: {error}")))?;
    let mut missing = 0_usize;
    for tool in &tools.tool {
        if installed(tool) {
            say(&format!("✓ {} {}", tool.name, tool.version));
        } else {
            missing = missing.saturating_add(1);
            say(&format!(
                "✗ {} {} missing or different:",
                tool.name, tool.version
            ));
            say(&format!(
                "    cargo install --locked --version {} {}",
                tool.version, tool.name
            ));
        }
    }
    say(&format!("{missing} tool(s) need installing"));
    Ok(())
}
