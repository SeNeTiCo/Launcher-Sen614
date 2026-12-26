use crate::{
    error::{LauncherError, Result},
    services::{paths, processes},
};
use std::{
    fs,
    path::{Path, PathBuf},
    process::Command,
    sync::atomic::{AtomicU64, Ordering},
    time::{SystemTime, UNIX_EPOCH},
};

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

static TEMP_DIR_COUNTER: AtomicU64 = AtomicU64::new(0);

/// Temporary directory placed under the user's shared `$HOME` cache so both
/// the Flatpak sandbox and host processes spawned via `flatpak-spawn --host`
/// observe the exact same path.
///
/// Always prefer `HostTempDir` over `std::env::temp_dir()` whenever a file
/// created by the launcher will be passed to [`command`] or [`env_command`].
pub struct HostTempDir {
    path: PathBuf,
}

impl HostTempDir {
    pub fn new(prefix: &str) -> Result<Self> {
        let base = paths::home().join(".cache/sen614/host-tmp");
        Self::new_in(&base, prefix)
    }

    fn new_in(base: &Path, prefix: &str) -> Result<Self> {
        let safe_prefix: String = prefix
            .chars()
            .filter(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_'))
            .collect();
        let safe_prefix = if safe_prefix.is_empty() {
            "tmp"
        } else {
            safe_prefix.as_str()
        };
        let seq = TEMP_DIR_COUNTER.fetch_add(1, Ordering::Relaxed);
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0);
        let path = base.join(format!(
            "sen614-{safe_prefix}-{}-{seq}-{nanos}",
            std::process::id()
        ));
        fs::create_dir_all(&path).map_err(|e| LauncherError::io(&path, e))?;
        Ok(Self { path })
    }

    pub fn path(&self) -> &Path {
        &self.path
    }
}

impl Drop for HostTempDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.path);
    }
}

fn find_host_file_command(candidates: &[&str], wrapped: bool) -> Command {
    let mut c = command_with("/usr/bin/sh", wrapped);
    c.args([
        "-c",
        "for p in \"$@\"; do if [ -f \"$p\" ]; then printf '%s\\n' \"$p\"; exit 0; fi; done; exit 1",
        "sen614-find-file",
    ]);
    for candidate in candidates {
        c.arg(candidate);
    }
    c
}

/// Checks whether a file exists on the host filesystem (works both natively
/// and inside Flatpak where `/usr` belongs to the sandbox runtime).
pub fn host_file_exists(path: &Path) -> bool {
    if !inside_flatpak() {
        return path.is_file();
    }
    command("/usr/bin/test")
        .arg("-f")
        .arg(path)
        .status()
        .is_ok_and(|status| status.success())
}

/// Returns the first existing regular file from `candidates` on the host.
pub fn find_host_file(candidates: &[&str]) -> Option<PathBuf> {
    if candidates.is_empty() {
        return None;
    }
    if !inside_flatpak() {
        return candidates
            .iter()
            .map(PathBuf::from)
            .find(|path| path.is_file());
    }
    let mut cmd = find_host_file_command(candidates, true);
    let output = processes::output(&mut cmd).ok()?;
    let found = output.lines().next()?.trim();
    if found.is_empty() {
        None
    } else {
        Some(PathBuf::from(found))
    }
}

fn copy_from_host_command(source: &Path, destination: &Path, wrapped: bool) -> Command {
    let mut c = command_with("/usr/bin/cp", wrapped);
    c.args(["-f", "--"]).arg(source).arg(destination);
    c
}

/// Copies a file from the host filesystem (e.g. `/usr/...`) to `destination`
/// (which should live in a host-visible path such as `$HOME`).
pub fn copy_from_host(source: &Path, destination: &Path) -> Result<()> {
    if !inside_flatpak() {
        fs::copy(source, destination).map_err(|e| LauncherError::io(source, e))?;
        return Ok(());
    }
    let out = copy_from_host_command(source, destination, true)
        .stdin(std::process::Stdio::null())
        .output()
        .map_err(|e| LauncherError::io(source, e))?;
    if !out.status.success() {
        let detail = String::from_utf8_lossy(&out.stderr).trim().to_string();
        return Err(LauncherError::Validation(format!(
            "Falha ao copiar arquivo do host {}: {detail}",
            source.display()
        )));
    }
    Ok(())
}

/// Checks whether a PCI display controller (`class` starting with `0x03`) with
/// the given hex vendor ID (e.g. `"0x1002"` for AMD, `"0x10de"` for NVIDIA) is
/// present on the host, falling back to a host shell probe inside Flatpak if
/// `/sys/bus/pci/devices` is unavailable or empty in the sandbox.
pub fn has_pci_gpu_vendor(vendor_hex: &str) -> bool {
    if !vendor_hex.starts_with("0x")
        || vendor_hex.len() < 3
        || !vendor_hex[2..].bytes().all(|b| b.is_ascii_hexdigit())
    {
        return false;
    }
    if let Ok(entries) = fs::read_dir("/sys/bus/pci/devices") {
        let mut saw_any = false;
        for entry in entries.flatten() {
            saw_any = true;
            let dir = entry.path();
            let Ok(vendor) = fs::read_to_string(dir.join("vendor")) else {
                continue;
            };
            if !vendor.trim().eq_ignore_ascii_case(vendor_hex) {
                continue;
            }
            let Ok(class) = fs::read_to_string(dir.join("class")) else {
                continue;
            };
            if class.trim().starts_with("0x03") {
                return true;
            }
        }
        if saw_any {
            return false;
        }
    }
    if !inside_flatpak() {
        return false;
    }
    let needle = vendor_hex.to_ascii_lowercase();
    let mut cmd = command("/usr/bin/sh");
    cmd.args([
        "-c",
        "for d in /sys/bus/pci/devices/*; do \
            [ -r \"$d/vendor\" ] && [ -r \"$d/class\" ] || continue; \
            v=$(tr '[:upper:]' '[:lower:]' < \"$d/vendor\" 2>/dev/null); \
            c=$(cat \"$d/class\" 2>/dev/null); \
            case \"$c\" in 0x03*) [ \"$v\" = \"$1\" ] && exit 0 ;; esac; \
         done; exit 1",
        "sen614-pci-gpu",
        &needle,
    ]);
    cmd.status().is_ok_and(|status| status.success())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn args(command: &Command) -> Vec<String> {
        command
            .get_args()
            .map(|arg| arg.to_string_lossy().into_owned())
            .collect()
    }

    #[test]
    fn host_temp_dir_lives_outside_tmp_and_cleans_up_on_drop() {
        let dir_path;
        {
            let tmp = HostTempDir::new("verify-test").unwrap();
            dir_path = tmp.path().to_path_buf();
            assert!(dir_path.is_dir());
            assert!(dir_path.starts_with(paths::home().join(".cache/sen614/host-tmp")));
            assert!(!dir_path.starts_with("/tmp"));
            fs::write(dir_path.join("probe.txt"), "ok").unwrap();
        }
        assert!(!dir_path.exists());
    }

    #[test]
    fn find_and_copy_host_file_commands_wrap_with_flatpak_spawn() {
        let find_cmd = find_host_file_command(&["/usr/lib64/a.so", "/usr/lib/a.so"], true);
        assert_eq!(find_cmd.get_program(), "/usr/bin/flatpak-spawn");
        let find_args = args(&find_cmd);
        assert_eq!(find_args[0], "--host");
        assert_eq!(find_args[1], "/usr/bin/sh");
        assert!(find_args.contains(&"/usr/lib64/a.so".to_string()));
        assert!(find_args.contains(&"/usr/lib/a.so".to_string()));

        let cp_cmd = copy_from_host_command(
            Path::new("/usr/lib64/libvulkan_radeon.so"),
            Path::new("/home/user/dest.so"),
            true,
        );
        assert_eq!(cp_cmd.get_program(), "/usr/bin/flatpak-spawn");
        assert_eq!(
            args(&cp_cmd),
            [
                "--host",
                "/usr/bin/cp",
                "-f",
                "--",
                "/usr/lib64/libvulkan_radeon.so",
                "/home/user/dest.so"
            ]
        );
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
