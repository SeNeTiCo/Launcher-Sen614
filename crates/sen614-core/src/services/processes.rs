use crate::error::{LauncherError, Result};
use std::{
    ffi::{OsStr, OsString},
    fs::{File, OpenOptions},
    path::Path,
    process::{Command, Stdio},
};

pub fn command(program: impl AsRef<OsStr>) -> Command {
    let mut c = Command::new(program);
    // Do not inherit loader injections or settings from another xmem session.
    for (key, _) in std::env::vars_os() {
        let k = key.to_string_lossy();
        if k.starts_with("VICTORY_")
            || k.starts_with("WINE")
            || k.starts_with("PROTON")
            || k.starts_with("CARGO_TARGET_")
            || k.starts_with("CARGO_BUILD_")
            || k.starts_with("GIT_")
            || k.starts_with("RADV_")
            || k.starts_with("VKD3D_")
            || k.starts_with("DXVK_")
            || [
                "LD_PRELOAD",
                "LD_LIBRARY_PATH",
                "BASH_ENV",
                "ENV",
                "RUSTFLAGS",
                "RUSTUP_TOOLCHAIN",
                "VK_DRIVER_FILES",
                "VK_ICD_FILENAMES",
                "VK_INSTANCE_LAYERS",
                "VK_LAYER_PATH",
                "EXE",
                "USE_SYSTEM_WINE",
                "PATCHED_WINESERVER",
                "UM_LAUNCHER_PID",
                "LSFGVK_PROFILE",
                "LSFG_PROCESS",
                "SSH_ASKPASS",
                "SSH_ASKPASS_REQUIRE",
            ]
            .contains(&k.as_ref())
        {
            c.env_remove(key);
        }
    }
    c
}
pub fn open_rotating_log(log: &Path) -> Result<File> {
    let mut file =
        crate::services::logs::open(log, false).map_err(|e| LauncherError::io(log, e))?;
    if file
        .metadata()
        .map_err(|e| LauncherError::io(log, e))?
        .len()
        > 8 * 1024 * 1024
    {
        drop(file);
        std::fs::rename(log, log.with_extension("previous.log"))
            .map_err(|e| LauncherError::io(log, e))?;
        file = crate::services::logs::open(log, false).map_err(|e| LauncherError::io(log, e))?;
    }
    Ok(file)
}

pub fn run(c: &mut Command, log: &Path) -> Result<()> {
    let file = open_rotating_log(log)?;
    let stderr = file.try_clone().map_err(|e| LauncherError::io(log, e))?;
    let program = c.get_program().to_string_lossy().into_owned();
    let status = c
        .stdin(Stdio::null())
        .stdout(Stdio::from(file))
        .stderr(Stdio::from(stderr))
        .status()
        .map_err(|e| LauncherError::io(log, e))?;
    if !status.success() {
        return Err(LauncherError::External {
            program,
            code: status.code(),
            log: log.into(),
        });
    }
    Ok(())
}

pub fn run_capture(c: &mut Command, log: &Path) -> Result<String> {
    use std::io::Write;
    let mut file = open_rotating_log(log)?;
    let program = c.get_program().to_string_lossy().into_owned();
    let out = c
        .stdin(Stdio::null())
        .output()
        .map_err(|e| LauncherError::io(&program, e))?;
    if !out.stdout.is_empty() {
        let _ = file.write_all(&out.stdout);
    }
    if !out.stderr.is_empty() {
        let _ = file.write_all(&out.stderr);
    }
    let _ = writeln!(file, "[{program}] código {:?}", out.status.code());
    if !out.status.success() {
        let detail = String::from_utf8_lossy(&out.stderr).trim().to_string();
        if detail.is_empty() {
            return Err(LauncherError::External {
                program,
                code: out.status.code(),
                log: log.into(),
            });
        }
        return Err(LauncherError::Validation(format!(
            "{program} falhou ({:?}): {}",
            out.status.code(),
            detail.lines().last().unwrap_or(&detail)
        )));
    }
    Ok(String::from_utf8_lossy(&out.stdout).into_owned())
}
pub fn output(c: &mut Command) -> Result<String> {
    let program = c.get_program().to_string_lossy().into_owned();
    let o = c
        .stdin(Stdio::null())
        .output()
        .map_err(|e| LauncherError::io(&program, e))?;
    if !o.status.success() {
        return Err(LauncherError::Validation(format!(
            "{program}: saída {:?}",
            o.status.code()
        )));
    }
    String::from_utf8(o.stdout)
        .map_err(|_| LauncherError::Validation(format!("{program}: saída não UTF-8")))
}
pub fn arguments(items: &[&str]) -> Vec<OsString> {
    items.iter().map(OsString::from).collect()
}
pub fn exclusive_lock(path: &Path) -> Result<File> {
    let f = OpenOptions::new()
        .create(true)
        .truncate(false)
        .read(true)
        .write(true)
        .open(path)
        .map_err(|e| LauncherError::io(path, e))?;
    f.try_lock()
        .map_err(|_| LauncherError::Validation("Outra instalação está em andamento".into()))?;
    Ok(f)
}

pub fn require_regular_user() -> Result<()> {
    if output(command("/usr/bin/id").arg("-u"))?.trim() == "0" {
        return Err(LauncherError::Validation(
            "Execute o launcher como usuário comum, sem sudo".into(),
        ));
    }
    Ok(())
}
