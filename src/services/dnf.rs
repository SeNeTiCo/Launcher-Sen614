use crate::{
    error::{LauncherError, Result},
    services::processes,
};
use std::{collections::BTreeSet, process::Command};

pub(crate) const LARPCITY_PACKAGES: &[&str] = &[
    "bash",
    "bubblewrap",
    "coreutils",
    "curl",
    "python3",
    "systemd",
    "util-linux-core",
    "vulkan-loader",
];

pub fn approved_packages() -> Vec<&'static str> {
    let mut packages: Vec<_> = include_str!("../../config/fedora-packages.txt")
        .lines()
        .filter(|s| !s.is_empty())
        .collect();
    packages.extend([
        "curl",
        "unzip",
        "tar",
        "xz",
        "python3",
        "pkgconf-pkg-config",
        "systemd",
        "util-linux-core",
        "vulkan-loader",
        "openssl",
        "kdialog",
        "xdg-utils",
    ]);
    packages
}
pub fn missing_packages() -> Result<Vec<String>> {
    missing_from(&approved_packages())
}

pub(crate) fn missing_from(packages: &[&str]) -> Result<Vec<String>> {
    let installed = processes::output(processes::command("/usr/bin/rpm").args([
        "-qa",
        "--qf",
        "%{NAME}.%{ARCH}\\n",
    ]))?;
    let set: BTreeSet<&str> = installed.lines().collect();
    Ok(packages
        .iter()
        .filter(|p| {
            if p.ends_with(".i686") {
                !set.contains(**p)
            } else {
                !set.contains(format!("{p}.x86_64").as_str())
                    && !set.contains(format!("{p}.noarch").as_str())
            }
        })
        .map(|p| p.to_string())
        .collect())
}
/// Only allow locally compiled package names, never commands from remote data.
pub fn install_command(missing: &[String], authorized: bool) -> Result<Command> {
    if !authorized {
        return Err(LauncherError::Validation(
            "Instalação de pacotes requer autorização explícita".into(),
        ));
    }
    if missing.is_empty()
        || missing.iter().any(|p| {
            !approved_packages().contains(&p.as_str()) && !LARPCITY_PACKAGES.contains(&p.as_str())
        })
    {
        return Err(LauncherError::Validation(
            "Lista de pacotes inválida".into(),
        ));
    }
    let mut c = processes::command("/usr/bin/pkexec");
    c.args([
        "/usr/bin/dnf5",
        "install",
        "--assumeyes",
        "--setopt=install_weak_deps=True",
    ])
    .args(missing);
    Ok(c)
}

pub fn validate_build_requirements(log: &std::path::Path) -> Result<()> {
    for tool in [
        "git",
        "curl",
        "unzip",
        "tar",
        "xz",
        "python3",
        "pkg-config",
        "ninja",
        "glslangValidator",
        "clang-cl",
        "lld-link",
        "llvm-lib",
        "x86_64-w64-mingw32-gcc",
        "x86_64-w64-mingw32-g++",
        "x86_64-w64-mingw32-strip",
        "widl",
        "make",
        "flex",
        "bison",
        "systemd-run",
        "unshare",
    ] {
        if !std::path::Path::new("/usr/bin").join(tool).is_file() {
            return Err(LauncherError::Validation(format!(
                "Ferramenta ausente: {tool}"
            )));
        }
    }
    for requirement in [
        "libdrm >= 2.4.133",
        "libdrm_amdgpu >= 2.4.133",
        "xcb",
        "xcb-randr",
        "x11-xcb",
        "xcb-dri3 >= 1.13",
        "xcb-present >= 1.13",
        "xcb-shm",
        "xcb-sync",
        "xshmfence >= 1.1",
        "xcb-xfixes",
        "xrandr >= 1.3",
        "wayland-client >= 1.18",
        "wayland-server >= 1.18",
        "wayland-protocols >= 1.49",
    ] {
        processes::run(
            processes::command("/usr/bin/pkg-config").args(["--exists", requirement]),
            log,
        )?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn package_installation_is_allowlisted_and_requires_authorization() {
        assert!(install_command(&["git".into()], false).is_err());
        assert!(install_command(&["--allowerasing".into()], true).is_err());
        let c = install_command(&["git".into()], true).unwrap();
        assert_eq!(c.get_program(), "/usr/bin/pkexec");
        assert!(c.get_args().any(|x| x == "--setopt=install_weak_deps=True"));
        assert!(!approved_packages().contains(&"chatgpt"));
        let profile: Vec<_> = include_str!("../../config/fedora-packages.txt")
            .lines()
            .collect();
        assert_eq!(profile.len(), 214);
        assert_eq!(
            profile
                .iter()
                .collect::<std::collections::BTreeSet<_>>()
                .len(),
            214
        );
        assert!(profile.iter().all(|p| {
            !p.starts_with('-')
                && p.chars()
                    .all(|c| c.is_ascii_alphanumeric() || "+._-".contains(c))
        }));
    }
}
