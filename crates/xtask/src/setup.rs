use crate::common::{Result, bash_program, require_program, root, run_program};
use std::env;

pub fn setup_current_platform() -> Result<()> {
    match env::consts::OS {
        "linux" => setup_linux(),
        "macos" => setup_macos(),
        "windows" => setup_windows(),
        os => Err(format!("unsupported platform for native shell setup: {os}").into()),
    }
}

pub fn setup_macos() -> Result<()> {
    run_unix_setup(
        "setup-macos",
        "scripts/download-macos-shell-deps.sh",
        &["bash", "curl"],
    )
}

pub fn setup_linux() -> Result<()> {
    run_unix_setup(
        "setup-linux",
        "scripts/download-linux-shell-deps.sh",
        &["bash", "curl", "tar"],
    )
}

pub fn setup_windows() -> Result<()> {
    run_program(
        bash_program(),
        &[root().join("scripts/download-windows-shell-deps.sh")],
    )
}

fn run_unix_setup(command: &str, script: &str, required_tools: &[&str]) -> Result<()> {
    for tool in required_tools {
        require_program(
            tool,
            &format!("install {tool}, then rerun: cargo xtask {command}"),
        )?;
    }
    run_program(bash_program(), &[root().join(script)])
}
