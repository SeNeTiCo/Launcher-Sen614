use crate::{
    error::{LauncherError, Result},
    services::{
        packages::{self, DistroFamily, PackageManager},
        paths, tools,
    },
};
use std::{fs, path::PathBuf};

#[derive(Debug, Clone, Copy)]
pub struct PortDependencies {
    pub packages: &'static [&'static str],
    pub tools: &'static [&'static str],
}

pub trait DependencyProvider {
    fn dependencies(&self) -> PortDependencies;

    /// Optional app-owned extra package groups (`[packages]` TOML) for this
    /// distro family. The shared base catalogs stay in `sen614-core`.
    fn package_extras(&self, family: DistroFamily) -> Option<&'static str> {
        let _ = family;
        None
    }
}

pub fn log_path() -> PathBuf {
    paths::logs_dir().join("install.log")
}

#[derive(Debug)]
pub struct InstallPlan {
    pub supported: bool,
    pub missing_packages: Vec<String>,
    pub missing_tools: Vec<String>,
}

/// Performs a full pre-install scan: distro support, missing packages
/// (including virtual provides) and missing user-space tools.
pub fn plan<P: DependencyProvider + ?Sized>(port: &P) -> Result<InstallPlan> {
    let dependencies = port.dependencies();
    let missing_tools: Vec<String> = dependencies
        .tools
        .iter()
        .filter(|tool| !tools::is_ready(tool))
        .map(|tool| match *tool {
            "radicle" => "Radicle CLI".to_string(),
            "rustup" => "Rustup/Cargo".to_string(),
            other => (*other).to_string(),
        })
        .collect();
    let Some(manager) = PackageManager::detect()? else {
        return Ok(InstallPlan {
            supported: false,
            missing_packages: Vec::new(),
            missing_tools,
        });
    };
    let family = manager.family();
    let catalog = packages::catalog_with_extra(family, port.package_extras(family))?;
    let packages = catalog.expand(dependencies.packages)?;
    let missing_packages = manager.missing(&packages)?;
    Ok(InstallPlan {
        supported: true,
        missing_packages,
        missing_tools,
    })
}

/// Runs the shared dependency pipeline: distro packages (with explicit
/// authorization) followed by user-space tools downloaded with pinned hashes.
pub fn ensure<P: DependencyProvider + ?Sized>(
    port: &P,
    authorized: bool,
    progress: &dyn Fn(&str),
) -> Result<()> {
    let dependencies = port.dependencies();
    let Some(manager) = PackageManager::detect()? else {
        return Err(LauncherError::Validation(
            "Distro não suportada para instalação automática de pacotes. Suportadas: Fedora/Nobara, Debian/Ubuntu/Mint/Pop, Arch/Manjaro/EndeavourOS/CachyOS e openSUSE.".into(),
        ));
    };
    let family = manager.family();
    let catalog = packages::catalog_with_extra(family, port.package_extras(family))?;
    let packages = catalog.expand(dependencies.packages)?;
    let missing = manager.missing(&packages)?;
    if !missing.is_empty() {
        if !authorized {
            return Err(LauncherError::Validation(format!(
                "Pacotes necessários: {}",
                missing.join(", ")
            )));
        }
        let logs = paths::logs_dir();
        fs::create_dir_all(&logs).map_err(|e| LauncherError::io(&logs, e))?;
        progress(&format!(
            "Instalando pacotes do sistema: {}",
            missing.join(", ")
        ));
        manager.install(&missing, true, &catalog.allowlist(), &log_path())?;
        let still_missing = manager.missing(&packages)?;
        if !still_missing.is_empty() {
            return Err(LauncherError::Validation(format!(
                "Ainda faltam pacotes após a instalação: {}",
                still_missing.join(", ")
            )));
        }
    }
    let logs = paths::logs_dir();
    fs::create_dir_all(&logs).map_err(|e| LauncherError::io(&logs, e))?;
    let log = log_path();
    for tool in dependencies.tools {
        match *tool {
            "radicle" => {
                tools::ensure_radicle(progress, &log)?;
            }
            "rustup" => {
                tools::ensure_rustup(progress, &log)?;
            }
            other => {
                return Err(LauncherError::Validation(format!(
                    "Ferramenta desconhecida: {other}"
                )));
            }
        }
    }
    Ok(())
}
