use crate::{
    error::{LauncherError, Result},
    services::processes,
};
use std::process::Command;

/// True when the launcher is running inside its Flatpak sandbox.
pub fn inside_flatpak() -> bool {
    std::env::var_os("FLATPAK_ID").is_some()
}

/// Builds a command that runs on the host, even when the app is sandboxed.
pub fn command(program: impl AsRef<std::ffi::OsStr>) -> Command {
    if inside_flatpak() {
        let mut c = processes::command("/usr/bin/flatpak-spawn");
        c.arg("--host").arg(program);
        c
    } else {
        processes::command(program)
    }
}

/// Like [`command`], but sets environment variables on the host process.
/// Uses `/usr/bin/env` explicitly because `flatpak-spawn` does not forward
/// arbitrary variables set on its own process.
pub fn env_command(program: impl AsRef<std::ffi::OsStr>, envs: &[(&str, String)]) -> Command {
    let mut c = command("/usr/bin/env");
    for (key, value) in envs {
        c.arg(format!("{key}={value}"));
    }
    c.arg(program);
    c
}

/// Like [`env_command`], but changes directory before executing `program`.
/// Implemented with a host shell wrapper so it also works through
/// `flatpak-spawn --host`, which does not inherit the sandbox cwd.
pub fn env_command_in(
    program: impl AsRef<std::ffi::OsStr>,
    envs: &[(&str, String)],
    directory: &std::path::Path,
) -> Command {
    let mut c = env_command("/usr/bin/bash", envs);
    c.args(["-c", "cd -- \"$1\" && shift && exec \"$@\"", "sen614-cwd"]);
    c.arg(directory).arg(program);
    c
}

/// Reads a text file from the host (used for `/etc/os-release`, which inside
/// Flatpak belongs to the runtime rather than the host distribution).
pub fn read_host_text(path: &str) -> Result<String> {
    processes::output(command("/usr/bin/cat").arg(path))
}

/// Checks whether a program exists on the host PATH.
pub fn host_has_program(name: &str) -> bool {
    if name.is_empty() || name.contains('/') || name.chars().any(char::is_whitespace) {
        return false;
    }
    let mut c = command("/usr/bin/sh");
    c.args([
        "-c",
        "command -v -- \"$1\" >/dev/null 2>&1",
        "sen614-check",
        name,
    ]);
    c.status().is_ok_and(|status| status.success())
}

pub fn require_regular_user() -> Result<()> {
    if processes::output(command("/usr/bin/id").arg("-u"))?.trim() == "0" {
        return Err(LauncherError::Validation(
            "Execute o launcher como usuário comum, sem sudo".into(),
        ));
    }
    Ok(())
}
