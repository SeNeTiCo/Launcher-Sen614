use crate::{
    error::{LauncherError, Result},
    services::{host, processes},
};
use serde::Deserialize;
use std::{
    collections::{BTreeMap, BTreeSet},
    path::Path,
    process::Command,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DistroFamily {
    Fedora,
    Debian,
    Arch,
    OpenSuse,
}

#[derive(Debug, Deserialize)]
struct CatalogFile {
    packages: BTreeMap<String, Vec<String>>,
}

#[derive(Debug, Clone)]
pub struct PackageCatalog {
    packages: BTreeMap<String, Vec<String>>,
}

impl PackageCatalog {
    fn embedded(family: DistroFamily) -> Result<Self> {
        let text = match family {
            DistroFamily::Fedora => include_str!("../../../config/packages/fedora.toml"),
            DistroFamily::Debian => include_str!("../../../config/packages/debian.toml"),
            DistroFamily::Arch => include_str!("../../../config/packages/arch.toml"),
            DistroFamily::OpenSuse => include_str!("../../../config/packages/opensuse.toml"),
        };
        let file: CatalogFile = toml::from_str(text)?;
        Ok(Self {
            packages: file.packages,
        })
    }

    /// Expands logical dependency names into distro package names, preserving
    /// order and removing duplicates. Unknown logical names are an error.
    pub fn expand(&self, logical: &[&str]) -> Result<Vec<String>> {
        let mut result = Vec::new();
        let mut seen = BTreeSet::new();
        for key in logical {
            let names = self.packages.get(*key).ok_or_else(|| {
                LauncherError::Validation(format!(
                    "Dependência lógica desconhecida para esta distro: {key}"
                ))
            })?;
            for name in names {
                if seen.insert(name.clone()) {
                    result.push(name.clone());
                }
            }
        }
        Ok(result)
    }

    pub fn allowlist(&self) -> BTreeSet<String> {
        self.packages
            .values()
            .flat_map(|names| names.iter().cloned())
            .collect()
    }
}

pub fn catalog(family: DistroFamily) -> Result<PackageCatalog> {
    PackageCatalog::embedded(family)
}

/// Maps `/etc/os-release` content to a supported package-manager family.
pub fn detect_family(os_release: &str) -> Option<DistroFamily> {
    let mut id = None;
    let mut id_like = Vec::new();
    for line in os_release.lines() {
        let Some((key, value)) = line.split_once('=') else {
            continue;
        };
        let value = value
            .trim()
            .trim_matches('"')
            .trim_matches('\'')
            .to_lowercase();
        match key.trim() {
            "ID" => id = Some(value),
            "ID_LIKE" => id_like = value.split_whitespace().map(str::to_owned).collect(),
            _ => {}
        }
    }
    let matches = |token: &str| {
        matches!(
            token,
            "fedora"
                | "nobara"
                | "rhel"
                | "centos"
                | "rocky"
                | "almalinux"
                | "debian"
                | "ubuntu"
                | "linuxmint"
                | "mint"
                | "pop"
                | "raspbian"
                | "elementary"
                | "zorin"
                | "kali"
                | "arch"
                | "manjaro"
                | "endeavouros"
                | "cachyos"
                | "garuda"
                | "artix"
                | "opensuse"
                | "opensuse-leap"
                | "opensuse-tumbleweed"
                | "suse"
                | "sles"
        )
    };
    let tokens = id
        .iter()
        .chain(id_like.iter())
        .filter(|token| matches(token));
    for token in tokens {
        match token.as_str() {
            "fedora" | "nobara" | "rhel" | "centos" | "rocky" | "almalinux" => {
                return Some(DistroFamily::Fedora);
            }
            "debian" | "ubuntu" | "linuxmint" | "mint" | "pop" | "raspbian" | "elementary"
            | "zorin" | "kali" => return Some(DistroFamily::Debian),
            "arch" | "manjaro" | "endeavouros" | "cachyos" | "garuda" | "artix" => {
                return Some(DistroFamily::Arch);
            }
            "opensuse" | "opensuse-leap" | "opensuse-tumbleweed" | "suse" | "sles" => {
                return Some(DistroFamily::OpenSuse);
            }
            _ => {}
        }
    }
    None
}

pub fn host_family() -> Result<Option<DistroFamily>> {
    let text = host::read_host_text("/etc/os-release")?;
    Ok(detect_family(&text))
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PackageManager {
    Dnf { program: String },
    Apt,
    Pacman,
    Zypper,
}

impl PackageManager {
    pub fn detect() -> Result<Option<Self>> {
        let Some(family) = host_family()? else {
            return Ok(None);
        };
        Ok(Some(match family {
            DistroFamily::Fedora => {
                let program = if host::host_has_program("dnf5") {
                    "dnf5"
                } else {
                    "dnf"
                };
                Self::Dnf {
                    program: program.into(),
                }
            }
            DistroFamily::Debian => Self::Apt,
            DistroFamily::Arch => Self::Pacman,
            DistroFamily::OpenSuse => Self::Zypper,
        }))
    }

    pub fn family(&self) -> DistroFamily {
        match self {
            Self::Dnf { .. } => DistroFamily::Fedora,
            Self::Apt => DistroFamily::Debian,
            Self::Pacman => DistroFamily::Arch,
            Self::Zypper => DistroFamily::OpenSuse,
        }
    }

    pub fn query_installed(&self) -> Result<BTreeSet<String>> {
        let mut command = match self {
            Self::Dnf { .. } | Self::Zypper => {
                let mut c = host::command("/usr/bin/rpm");
                c.args(["-qa", "--qf", "%{NAME}\n"]);
                c
            }
            Self::Apt => {
                let mut c = host::command("/usr/bin/dpkg-query");
                c.args(["-W", "-f=${Package}\n"]);
                c
            }
            Self::Pacman => {
                let mut c = host::command("/usr/bin/pacman");
                c.arg("-Qq");
                c
            }
        };
        let output = processes::output(&mut command)?;
        Ok(output
            .lines()
            .map(str::trim)
            .filter(|line| !line.is_empty())
            .map(str::to_owned)
            .collect())
    }

    pub fn missing(&self, packages: &[String]) -> Result<Vec<String>> {
        let installed = self.query_installed()?;
        let mut missing = Vec::new();
        let mut seen = BTreeSet::new();
        for package in packages {
            if !seen.insert(package.clone()) {
                continue;
            }
            if installed.contains(package) || self.is_provided(package)? {
                continue;
            }
            missing.push(package.clone());
        }
        Ok(missing)
    }

    /// Checks whether an installed package provides the requested capability
    /// (virtual provides, e.g. Fedora's `7zip-standalone` provides `p7zip`).
    fn is_provided(&self, package: &str) -> Result<bool> {
        match self {
            Self::Dnf { .. } | Self::Zypper => {
                let mut command = host::command("/usr/bin/rpm");
                command
                    .args(["-q", "--whatprovides", "--quiet"])
                    .arg(package);
                let status = command
                    .status()
                    .map_err(|e| LauncherError::io("/usr/bin/rpm", e))?;
                Ok(status.success())
            }
            // apt and pacman catalogs use concrete package names; the exact
            // installed-name query above is enough for the current catalogs.
            Self::Apt | Self::Pacman => Ok(false),
        }
    }

    pub fn install(
        &self,
        missing: &[String],
        authorized: bool,
        allowlist: &BTreeSet<String>,
        log: &Path,
    ) -> Result<()> {
        let mut command = install_command(self, missing, authorized, allowlist)?;
        processes::run(&mut command, log)
    }
}

pub fn install_command(
    manager: &PackageManager,
    missing: &[String],
    authorized: bool,
    allowlist: &BTreeSet<String>,
) -> Result<Command> {
    if !authorized {
        return Err(LauncherError::Validation(
            "Instalação de pacotes requer autorização explícita".into(),
        ));
    }
    if missing.is_empty() {
        return Err(LauncherError::Validation(
            "Nenhum pacote para instalar".into(),
        ));
    }
    if missing.iter().any(|package| {
        !allowlist.contains(package)
            || package.is_empty()
            || !package
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || "+._-".contains(c))
    }) {
        return Err(LauncherError::Validation(
            "Lista de pacotes inválida".into(),
        ));
    }
    let mut command = host::command("/usr/bin/pkexec");
    match manager {
        PackageManager::Dnf { program } => {
            command
                .arg(format!("/usr/bin/{program}"))
                .args(["install", "--assumeyes", "--setopt=install_weak_deps=True"])
                .args(missing);
        }
        PackageManager::Apt => {
            command
                .args([
                    "/usr/bin/env",
                    "DEBIAN_FRONTEND=noninteractive",
                    "/usr/bin/apt-get",
                    "install",
                    "-y",
                    "--no-install-recommends",
                ])
                .args(missing);
        }
        PackageManager::Pacman => {
            command
                .args(["/usr/bin/pacman", "-S", "--needed", "--noconfirm"])
                .args(missing);
        }
        PackageManager::Zypper => {
            command
                .args(["/usr/bin/zypper", "--non-interactive", "install"])
                .args(missing);
        }
    }
    Ok(command)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detects_supported_families_from_os_release() {
        assert_eq!(
            detect_family("ID=fedora\nVERSION_ID=45\n"),
            Some(DistroFamily::Fedora)
        );
        assert_eq!(
            detect_family("ID=ubuntu\nID_LIKE=debian\n"),
            Some(DistroFamily::Debian)
        );
        assert_eq!(
            detect_family("ID=manjaro\nID_LIKE=arch\n"),
            Some(DistroFamily::Arch)
        );
        assert_eq!(
            detect_family("ID=\"opensuse-tumbleweed\"\nID_LIKE=\"opensuse suse\"\n"),
            Some(DistroFamily::OpenSuse)
        );
        assert_eq!(detect_family("ID=alpine\n"), None);
    }

    #[test]
    fn every_catalog_covers_the_pengvin_logical_dependencies() {
        for family in [
            DistroFamily::Fedora,
            DistroFamily::Debian,
            DistroFamily::Arch,
            DistroFamily::OpenSuse,
        ] {
            let catalog = catalog(family).unwrap();
            let expanded = catalog
                .expand(crate::core::ports::pengvin::PACKAGE_KEYS)
                .unwrap();
            assert!(!expanded.is_empty());
            assert!(
                expanded
                    .iter()
                    .all(|name| catalog.allowlist().contains(name))
            );
        }
    }

    #[test]
    fn every_catalog_has_the_optional_pengvin_tools() {
        for family in [
            DistroFamily::Fedora,
            DistroFamily::Debian,
            DistroFamily::Arch,
            DistroFamily::OpenSuse,
        ] {
            let catalog = catalog(family).unwrap();
            let packages = catalog.expand(&["pengvin_extras"]).unwrap();
            assert!(
                packages.iter().any(|name| name == "spirv-tools"),
                "{family:?}"
            );
            assert!(
                packages
                    .iter()
                    .any(|name| name == "patch" || name == "base-devel"),
                "{family:?}"
            );
        }
    }

    #[test]
    fn fedora_archive_uses_available_package_names() {
        let catalog = catalog(DistroFamily::Fedora).unwrap();
        let packages = catalog.expand(&["archive"]).unwrap();
        assert!(packages.iter().any(|name| name == "7zip"));
        assert!(!packages.iter().any(|name| name == "p7zip"));
    }

    #[test]
    fn install_requires_authorization_and_allowlist() {
        let manager = PackageManager::Apt;
        let allowlist = BTreeSet::from(["git".to_owned()]);
        assert!(install_command(&manager, &["git".into()], false, &allowlist).is_err());
        assert!(install_command(&manager, &["evil".into()], true, &allowlist).is_err());
        let command = install_command(&manager, &["git".into()], true, &allowlist).unwrap();
        assert_eq!(command.get_program(), "/usr/bin/pkexec");
        assert!(command.get_args().any(|arg| arg == "git"));
    }

    #[test]
    fn package_manager_backends_use_native_programs() {
        let allowlist = BTreeSet::from(["git".to_owned()]);
        for (manager, expected) in [
            (
                PackageManager::Dnf {
                    program: "dnf5".into(),
                },
                "/usr/bin/dnf5",
            ),
            (PackageManager::Pacman, "/usr/bin/pacman"),
            (PackageManager::Zypper, "/usr/bin/zypper"),
        ] {
            let command = install_command(&manager, &["git".into()], true, &allowlist).unwrap();
            let args: Vec<_> = command
                .get_args()
                .map(|arg| arg.to_string_lossy().into_owned())
                .collect();
            assert!(args.iter().any(|arg| arg == expected), "{args:?}");
        }
    }
}
