use crate::{
    error::{LauncherError, Result},
    services::{
        downloads::{self, Digest},
        host, paths, processes,
    },
};
use serde::Deserialize;
use std::{
    collections::BTreeMap,
    fs,
    os::unix::fs::PermissionsExt,
    path::{Path, PathBuf},
};

#[derive(Debug, Clone, Deserialize)]
pub struct ToolSpec {
    pub version: String,
    pub url: String,
    pub sha256: String,
    pub archive: String,
    pub strip_components: u32,
    pub binaries: Vec<String>,
}

fn specs() -> Result<BTreeMap<String, ToolSpec>> {
    let text = include_str!("../../config/tools.toml");
    Ok(toml::from_str(text)?)
}

pub fn spec(id: &str) -> Result<ToolSpec> {
    specs()?
        .remove(id)
        .ok_or_else(|| LauncherError::Validation(format!("Ferramenta desconhecida: {id}")))
}

pub fn tool_dir(id: &str) -> Result<PathBuf> {
    let spec = spec(id)?;
    Ok(paths::tools_dir().join(id).join(spec.version))
}

fn binary_paths(id: &str) -> Result<(PathBuf, Vec<PathBuf>)> {
    let spec = spec(id)?;
    let dir = tool_dir(id)?;
    let binaries = spec
        .binaries
        .iter()
        .map(|relative| dir.join(relative))
        .collect();
    Ok((dir, binaries))
}

pub fn is_installed(id: &str) -> bool {
    binary_paths(id)
        .map(|(_, binaries)| binaries.iter().all(|path| path.is_file()))
        .unwrap_or(false)
}

/// True when the tool is downloaded and, for rustup, its proxies exist.
pub fn is_ready(id: &str) -> bool {
    if !is_installed(id) {
        return false;
    }
    match id {
        "rustup" => {
            let bin = paths::cargo_home().join("bin");
            bin.join("rustup").is_file() && bin.join("cargo").is_file()
        }
        _ => true,
    }
}

fn validate_installed(id: &str) -> Result<PathBuf> {
    let (dir, binaries) = binary_paths(id)?;
    for path in binaries {
        if !path.is_file() {
            return Err(LauncherError::Validation(format!(
                "Ferramenta {id} incompleta: {}",
                path.display()
            )));
        }
    }
    Ok(dir)
}

fn install_tool(id: &str, progress: &dyn Fn(&str), log: &Path) -> Result<PathBuf> {
    if is_installed(id) {
        return validate_installed(id);
    }
    let spec = spec(id)?;
    let downloads = paths::downloads_dir();
    fs::create_dir_all(&downloads).map_err(|e| LauncherError::io(&downloads, e))?;
    let extension = match spec.archive.as_str() {
        "tar.xz" => "tar.xz",
        "binary" => "bin",
        other => {
            return Err(LauncherError::Validation(format!(
                "Formato de ferramenta não suportado: {other}"
            )));
        }
    };
    let archive = downloads.join(format!("{id}-{}.{extension}", spec.version));
    progress(&format!("Baixando ferramenta: {id} {}", spec.version));
    downloads::fetch(
        &spec.url,
        &archive,
        &Digest::Sha256(spec.sha256.clone()),
        log,
    )?;
    let target = tool_dir(id)?;
    let parent = target.parent().unwrap();
    fs::create_dir_all(parent).map_err(|e| LauncherError::io(parent, e))?;
    if target.exists() {
        // Incomplete or wrong layout: only replace after a fresh extraction.
        fs::remove_dir_all(&target).map_err(|e| LauncherError::io(&target, e))?;
    }
    let staging = parent.join(format!(".staging-{}-{}", std::process::id(), id));
    if staging.exists() {
        fs::remove_dir_all(&staging).map_err(|e| LauncherError::io(&staging, e))?;
    }
    fs::create_dir_all(&staging).map_err(|e| LauncherError::io(&staging, e))?;
    progress(&format!("Extraindo ferramenta: {id} {}", spec.version));
    let result = (|| {
        match spec.archive.as_str() {
            "tar.xz" => {
                let mut command = host::command("/usr/bin/tar");
                command
                    .arg("-xJf")
                    .arg(&archive)
                    .arg("-C")
                    .arg(&staging)
                    .arg(format!("--strip-components={}", spec.strip_components));
                processes::run(&mut command, log)?;
            }
            "binary" => {
                let name = spec.binaries.first().ok_or_else(|| {
                    LauncherError::Validation("Binário da ferramenta ausente".into())
                })?;
                let destination = staging.join(name);
                if let Some(parent) = destination.parent() {
                    fs::create_dir_all(parent).map_err(|e| LauncherError::io(parent, e))?;
                }
                fs::copy(&archive, &destination).map_err(|e| LauncherError::io(&destination, e))?;
                fs::set_permissions(&destination, fs::Permissions::from_mode(0o755))
                    .map_err(|e| LauncherError::io(&destination, e))?;
            }
            _ => unreachable!(),
        }
        for relative in &spec.binaries {
            let path = staging.join(relative);
            if !path.is_file() {
                return Err(LauncherError::Validation(format!(
                    "Ferramenta {id} não contém o binário esperado: {relative}"
                )));
            }
        }
        fs::rename(&staging, &target).map_err(|e| LauncherError::io(&target, e))?;
        Ok::<_, LauncherError>(())
    })();
    if let Err(error) = result {
        let _ = fs::remove_dir_all(&staging);
        return Err(error);
    }
    validate_installed(id)
}

pub fn radicle_bin_dir() -> Result<PathBuf> {
    Ok(tool_dir("radicle")?.join("bin"))
}

/// Downloads Radicle CLI if missing and returns its `bin` directory.
pub fn ensure_radicle(progress: &dyn Fn(&str), log: &Path) -> Result<PathBuf> {
    install_tool("radicle", progress, log)?;
    radicle_bin_dir()
}

/// Downloads the pinned `rustup-init` binary if missing and returns its path.
pub fn ensure_rustup_init(progress: &dyn Fn(&str), log: &Path) -> Result<PathBuf> {
    let dir = install_tool("rustup", progress, log)?;
    let rustup_init = dir.join("rustup-init");
    if !rustup_init.is_file() {
        return Err(LauncherError::Validation(
            "Ferramenta rustup não contém rustup-init".into(),
        ));
    }
    Ok(rustup_init)
}

/// Downloads `rustup-init` if missing and initializes the managed Cargo/Rustup
/// homes. Returns the managed `cargo/bin` directory.
pub fn ensure_rustup(progress: &dyn Fn(&str), log: &Path) -> Result<PathBuf> {
    let rustup_init = ensure_rustup_init(progress, log)?;
    let cargo_home = paths::cargo_home();
    let rustup_home = paths::rustup_home();
    let cargo_bin = cargo_home.join("bin");
    if !cargo_bin.join("rustup").is_file() || !cargo_bin.join("cargo").is_file() {
        fs::create_dir_all(&cargo_home).map_err(|e| LauncherError::io(&cargo_home, e))?;
        fs::create_dir_all(&rustup_home).map_err(|e| LauncherError::io(&rustup_home, e))?;
        progress("Preparando Rustup/Cargo");
        let mut command = host::env_command(
            &rustup_init,
            &[
                ("CARGO_HOME", cargo_home.display().to_string()),
                ("RUSTUP_HOME", rustup_home.display().to_string()),
                ("HOME", paths::home().display().to_string()),
            ],
        );
        command.args([
            "-y",
            "--no-modify-path",
            "--profile",
            "minimal",
            "--default-toolchain",
            "none",
        ]);
        processes::run(&mut command, log)?;
    }
    if !cargo_bin.join("rustup").is_file() || !cargo_bin.join("cargo").is_file() {
        return Err(LauncherError::Validation(
            "Rustup não criou os proxies de Cargo/Rust".into(),
        ));
    }
    Ok(cargo_bin)
}

/// PATH used when invoking host-side tools and the PengVIn installer.
pub fn tool_path_env() -> Result<String> {
    let radicle = radicle_bin_dir()?;
    let cargo = paths::cargo_home().join("bin");
    let mut parts = vec![
        radicle.display().to_string(),
        cargo.display().to_string(),
        paths::home().join(".local/bin").display().to_string(),
        "/usr/local/bin".into(),
        "/usr/bin".into(),
        "/bin".into(),
    ];
    parts.dedup();
    Ok(parts.join(":"))
}

/// Environment variables shared by PengVIn installation and launch.
pub fn tool_env() -> Result<Vec<(&'static str, String)>> {
    Ok(vec![
        ("HOME", paths::home().display().to_string()),
        ("PATH", tool_path_env()?),
        ("RAD_HOME", paths::radicle_home().display().to_string()),
        ("CARGO_HOME", paths::cargo_home().display().to_string()),
        ("RUSTUP_HOME", paths::rustup_home().display().to_string()),
        (
            "XDG_DATA_HOME",
            paths::host_xdg_data_home().display().to_string(),
        ),
    ])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn embedded_tool_specs_have_valid_hashes_and_urls() {
        for id in ["radicle", "rustup"] {
            let spec = spec(id).unwrap();
            assert!(spec.url.starts_with("https://"));
            assert_eq!(spec.sha256.len(), 64);
            assert!(spec.sha256.bytes().all(|b| b.is_ascii_hexdigit()));
            assert!(!spec.binaries.is_empty());
        }
    }
}
