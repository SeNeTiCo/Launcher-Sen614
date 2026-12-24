use crate::{
    error::{LauncherError, Result},
    services::processes,
};
use std::process::Command;

/// True when the launcher is running inside its Flatpak sandbox.
pub fn inside_flatpak() -> bool {
    std::env::var_os("FLATPAK_ID").is_some()
}

fn command_with(program: impl AsRef<std::ffi::OsStr>, wrapped: bool) -> Command {
    if wrapped {
        let mut c = processes::command("/usr/bin/flatpak-spawn");
        c.arg("--host").arg(program);
        c
    } else {
        processes::command(program)
    }
}

/// Builds a command that runs on the host, even when the app is sandboxed.
pub fn command(program: impl AsRef<std::ffi::OsStr>) -> Command {
    command_with(program, inside_flatpak())
}

fn env_command_with(
    program: impl AsRef<std::ffi::OsStr>,
    envs: &[(&str, String)],
    wrapped: bool,
) -> Command {
    let mut c = command_with("/usr/bin/env", wrapped);
    for (key, value) in envs {
        c.arg(format!("{key}={value}"));
    }
    c.arg(program);
    c
}

/// Like [`command`], but sets environment variables on the host process.
/// Uses `/usr/bin/env` explicitly because `flatpak-spawn` does not forward
/// arbitrary variables set on its own process.
pub fn env_command(program: impl AsRef<std::ffi::OsStr>, envs: &[(&str, String)]) -> Command {
    env_command_with(program, envs, inside_flatpak())
}

fn env_command_in_with(
    program: impl AsRef<std::ffi::OsStr>,
    envs: &[(&str, String)],
    directory: &std::path::Path,
    wrapped: bool,
) -> Command {
    let mut c = env_command_with("/usr/bin/bash", envs, wrapped);
    c.args(["-c", "cd -- \"$1\" && shift && exec \"$@\"", "sen614-cwd"]);
    c.arg(directory).arg(program);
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
    env_command_in_with(program, envs, directory, inside_flatpak())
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

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::Path;

    fn args(command: &Command) -> Vec<String> {
        command
            .get_args()
            .map(|arg| arg.to_string_lossy().into_owned())
            .collect()
    }

    #[test]
    fn direct_and_wrapped_commands_keep_program_environment_and_cwd() {
        let direct = command_with("/usr/bin/true", false);
        assert_eq!(direct.get_program(), "/usr/bin/true");

        let wrapped = command_with("/usr/bin/true", true);
        assert_eq!(wrapped.get_program(), "/usr/bin/flatpak-spawn");
        assert_eq!(args(&wrapped), ["--host", "/usr/bin/true"]);

        let envs = [("PROTON", "/tmp/Ge Proton".to_string())];
        let direct_env = env_command_with("/usr/bin/bash", &envs, false);
        assert_eq!(direct_env.get_program(), "/usr/bin/env");
        assert_eq!(
            args(&direct_env),
            ["PROTON=/tmp/Ge Proton", "/usr/bin/bash"]
        );
        let wrapped_env = env_command_with("/usr/bin/bash", &envs, true);
        assert_eq!(wrapped_env.get_program(), "/usr/bin/flatpak-spawn");
        assert_eq!(
            args(&wrapped_env),
            [
                "--host",
                "/usr/bin/env",
                "PROTON=/tmp/Ge Proton",
                "/usr/bin/bash"
            ]
        );

        let wrapped_cwd =
            env_command_in_with("/usr/bin/bash", &envs, Path::new("/tmp/port dir"), true);
        assert_eq!(wrapped_cwd.get_program(), "/usr/bin/flatpak-spawn");
        assert_eq!(
            args(&wrapped_cwd),
            [
                "--host",
                "/usr/bin/env",
                "PROTON=/tmp/Ge Proton",
                "/usr/bin/bash",
                "-c",
                "cd -- \"$1\" && shift && exec \"$@\"",
                "sen614-cwd",
                "/tmp/port dir",
                "/usr/bin/bash"
            ]
        );
    }
}
