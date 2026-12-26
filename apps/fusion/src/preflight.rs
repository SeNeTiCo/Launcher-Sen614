use sen614_core::{
    error::{LauncherError, Result},
    services::{
        host,
        packages::{DistroFamily, PackageManager, detect_family},
        paths, processes,
    },
};

use crate::packages;

pub const MIN_FREE_BYTES: u64 = 1024 * 1024 * 1024;
pub const RECOMMENDED_FREE_BYTES: u64 = 4 * 1024 * 1024 * 1024;

pub const REQUIRED_HOST_COMMANDS: &[&str] = &[
    "bash",
    "curl",
    "tar",
    "xz",
    "unzip",
    "git",
    "python3",
    "pkg-config",
    "ninja",
    "make",
    "glslangValidator",
    "clang-cl",
    "lld-link",
    "llvm-lib",
    "x86_64-w64-mingw32-gcc",
    "x86_64-w64-mingw32-g++",
    "x86_64-w64-mingw32-strip",
    "widl",
    "flex",
    "bison",
    "systemctl",
    "systemd-run",
    "systemd-inhibit",
    "unshare",
    "setpriv",
    "bwrap",
    "vulkaninfo",
];

#[derive(Debug, Clone, Copy)]
pub struct PkgRequirement {
    pub package: &'static str,
    pub min_version: Option<&'static str>,
}

pub const PKG_REQUIREMENTS: &[PkgRequirement] = &[
    PkgRequirement {
        package: "libdrm",
        min_version: Some("2.4.133"),
    },
    PkgRequirement {
        package: "libdrm_amdgpu",
        min_version: Some("2.4.133"),
    },
    PkgRequirement {
        package: "xcb",
        min_version: None,
    },
    PkgRequirement {
        package: "xcb-randr",
        min_version: None,
    },
    PkgRequirement {
        package: "x11-xcb",
        min_version: None,
    },
    PkgRequirement {
        package: "xcb-dri3",
        min_version: Some("1.13"),
    },
    PkgRequirement {
        package: "xcb-present",
        min_version: Some("1.13"),
    },
    PkgRequirement {
        package: "xcb-shm",
        min_version: None,
    },
    PkgRequirement {
        package: "xcb-sync",
        min_version: None,
    },
    PkgRequirement {
        package: "xshmfence",
        min_version: Some("1.1"),
    },
    PkgRequirement {
        package: "xcb-xfixes",
        min_version: None,
    },
    PkgRequirement {
        package: "xrandr",
        min_version: Some("1.3"),
    },
    PkgRequirement {
        package: "wayland-client",
        min_version: Some("1.18"),
    },
    PkgRequirement {
        package: "wayland-server",
        min_version: Some("1.18"),
    },
    PkgRequirement {
        package: "wayland-protocols",
        min_version: Some("1.49"),
    },
];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ReportStatus {
    Compatible,
    Missing,
    Unsupported,
}

impl ReportStatus {
    pub fn label(self) -> &'static str {
        match self {
            Self::Compatible => "COMPATÍVEL",
            Self::Missing => "FALTAM ITENS",
            Self::Unsupported => "NÃO SUPORTADO",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Check {
    pub label: String,
    pub ok: bool,
    pub detail: String,
}

#[derive(Debug, Clone)]
pub struct Report {
    pub status: ReportStatus,
    pub distro: String,
    pub family: Option<DistroFamily>,
    pub arch: String,
    pub checks: Vec<Check>,
    pub unsupported: Vec<String>,
    pub missing_packages: Vec<String>,
    pub missing_commands: Vec<String>,
    pub missing_pkg_config: Vec<String>,
    pub warnings: Vec<String>,
}

pub trait Probe {
    fn os_release(&self) -> Result<String>;
    fn arch(&self) -> String;
    fn is_regular_user(&self) -> Result<bool>;
    fn home_writable(&self) -> Result<bool>;
    fn has_command(&self, command: &str) -> Result<bool>;
    fn pkg_config_version(&self, package: &str) -> Result<Option<String>>;
    fn amd_gpu(&self) -> Result<bool>;
    fn nvidia_gpu(&self) -> Result<bool> {
        Ok(false)
    }
    fn render_device(&self) -> Result<bool>;
    fn vulkan_radv_ok(&self) -> Result<bool>;
    fn vulkan_nvidia_ok(&self) -> Result<bool> {
        Ok(false)
    }
    fn systemd_user_ok(&self) -> Result<bool>;
    fn free_bytes(&self) -> Result<u64>;
    fn missing_packages(&self, family: DistroFamily, packages: &[String]) -> Result<Vec<String>>;
}

fn os_release_field(text: &str, key: &str) -> Option<String> {
    text.lines().find_map(|line| {
        line.strip_prefix(&format!("{key}=")).map(|value| {
            value
                .trim()
                .trim_matches('"')
                .trim_matches('\'')
                .to_string()
        })
    })
}

fn family_label(family: DistroFamily) -> &'static str {
    match family {
        DistroFamily::Fedora => "Fedora/Nobara",
        DistroFamily::Debian => "Debian/Ubuntu",
        DistroFamily::Arch => "Arch/Manjaro",
        DistroFamily::OpenSuse => "openSUSE",
    }
}

fn parse_version(value: &str) -> Option<Vec<u64>> {
    let mut parts = Vec::new();
    for piece in value.trim().split('.') {
        if piece.is_empty() || !piece.bytes().all(|b| b.is_ascii_digit()) {
            return None;
        }
        parts.push(piece.parse::<u64>().ok()?);
    }
    if parts.is_empty() {
        return None;
    }
    Some(parts)
}

fn version_at_least(actual: &str, required: &str) -> bool {
    let (Some(actual), Some(required)) = (parse_version(actual), parse_version(required)) else {
        return false;
    };
    let length = actual.len().max(required.len());
    for index in 0..length {
        let a = actual.get(index).copied().unwrap_or(0);
        let r = required.get(index).copied().unwrap_or(0);
        if a != r {
            return a > r;
        }
    }
    true
}

pub fn analyze(probe: &dyn Probe) -> Result<Report> {
    let os_release = probe.os_release()?;
    let arch = probe.arch();
    let family = detect_family(&os_release);
    let distro_id = os_release_field(&os_release, "ID").unwrap_or_else(|| "desconhecida".into());
    let distro_version = os_release_field(&os_release, "VERSION_ID").unwrap_or_default();
    let distro = format!(
        "{distro_id} {distro_version} ({arch})",
        distro_version = distro_version.trim()
    )
    .trim()
    .to_string();

    let mut checks = Vec::new();
    let mut unsupported = Vec::new();
    let mut missing_packages = Vec::new();
    let mut missing_commands = Vec::new();
    let mut missing_pkg_config = Vec::new();
    let mut warnings = Vec::new();

    let distro_ok = family.is_some() && arch == "x86_64";
    let distro_detail = if let Some(family) = family {
        format!("{} {} ({})", family_label(family), distro_version, arch)
    } else {
        format!("Distro não suportada: {distro}")
    };
    checks.push(Check {
        label: "Distro".into(),
        ok: distro_ok,
        detail: distro_detail,
    });
    if family.is_none() {
        unsupported.push(format!(
            "Distro não suportada para catálogos do Fusion: {distro_id} {distro_version}"
        ));
    }
    if arch != "x86_64" {
        unsupported.push(format!(
            "Arquitetura {arch} não suportada; o Fusion exige x86_64"
        ));
    }

    let regular_user = probe.is_regular_user()?;
    checks.push(Check {
        label: "Usuário".into(),
        ok: regular_user,
        detail: if regular_user {
            "Executando como usuário comum".into()
        } else {
            "Execute o Fusion como usuário comum, sem sudo/root".into()
        },
    });

    let home_writable = probe.home_writable()?;
    checks.push(Check {
        label: "Pasta inicial".into(),
        ok: home_writable,
        detail: if home_writable {
            "Pasta inicial gravável".into()
        } else {
            "A pasta inicial não permite escrita para o Fusion".into()
        },
    });

    let amd_gpu = probe.amd_gpu()?;
    let nvidia_gpu = !amd_gpu && probe.nvidia_gpu()?;
    checks.push(Check {
        label: if nvidia_gpu {
            "GPU NVIDIA (experimental)".into()
        } else {
            "GPU AMD".into()
        },
        ok: amd_gpu || nvidia_gpu,
        detail: if amd_gpu {
            "GPU AMD detectada".into()
        } else if nvidia_gpu {
            "GPU NVIDIA detectada — modo experimental (não testado; usa driver NVIDIA proprietário ou NVK do sistema)"
                .into()
        } else {
            "GPU AMD não encontrada; suporte principal é AMD/RADV (NVIDIA experimental)".into()
        },
    });
    if nvidia_gpu {
        warnings.push(
            "GPU NVIDIA em modo experimental (não testado). Recomenda-se driver proprietário NVIDIA ou NVK atualizado."
                .into(),
        );
    } else if !amd_gpu {
        unsupported
            .push("GPU AMD não encontrada; suporte principal é AMD/RADV (NVIDIA experimental)".into());
    }

    let render_device = probe.render_device()?;
    checks.push(Check {
        label: "Dispositivo de renderização".into(),
        ok: render_device,
        detail: if render_device {
            "/dev/dri/renderD* disponível".into()
        } else {
            "Nenhum /dev/dri/renderD* disponível no host".into()
        },
    });

    let vulkan_ok = if nvidia_gpu {
        probe.vulkan_nvidia_ok()?
    } else {
        probe.vulkan_radv_ok()?
    };
    checks.push(Check {
        label: if nvidia_gpu {
            "Vulkan (NVIDIA / NVK)".into()
        } else {
            "Vulkan/RADV".into()
        },
        ok: vulkan_ok,
        detail: if vulkan_ok && nvidia_gpu {
            "Driver Vulkan NVIDIA ou NVK detectado no sistema".into()
        } else if vulkan_ok {
            "vulkaninfo detectou RADV".into()
        } else if nvidia_gpu {
            "Nenhum driver Vulkan NVIDIA/NVK detectado (instale o driver proprietário NVIDIA ou Mesa NVK)"
                .into()
        } else {
            "Vulkan RADV não detectado (vulkaninfo --summary)".into()
        },
    });

    let polkit_ok = probe.has_command("pkexec")?;
    checks.push(Check {
        label: "Polkit".into(),
        ok: polkit_ok,
        detail: if polkit_ok {
            "pkexec disponível no host".into()
        } else {
            "Polkit/pkexec não encontrado no host".into()
        },
    });

    let systemd_user_ok = probe.systemd_user_ok()?;
    checks.push(Check {
        label: "systemd de usuário".into(),
        ok: systemd_user_ok,
        detail: if systemd_user_ok {
            "Sessão systemd de usuário disponível".into()
        } else {
            "Sessão systemd de usuário indisponível".into()
        },
    });

    let free_bytes = probe.free_bytes()?;
    let free_ok = free_bytes >= MIN_FREE_BYTES;
    checks.push(Check {
        label: "Espaço em disco".into(),
        ok: free_ok,
        detail: if free_ok {
            format!(
                "{:.1} GiB livres na pasta inicial",
                free_bytes as f64 / 1024.0 / 1024.0 / 1024.0
            )
        } else {
            format!(
                "Menos de 1 GiB livre na pasta inicial ({:.1} GiB)",
                free_bytes as f64 / 1024.0 / 1024.0 / 1024.0
            )
        },
    });
    if free_ok && free_bytes < RECOMMENDED_FREE_BYTES {
        warnings.push(format!(
            "Menos de 4 GiB livres ({:.1} GiB); a instalação dos ports pode ficar sem espaço",
            free_bytes as f64 / 1024.0 / 1024.0 / 1024.0
        ));
    }

    for command in REQUIRED_HOST_COMMANDS {
        if !probe.has_command(command)? {
            missing_commands.push((*command).to_string());
        }
    }
    checks.push(Check {
        label: "Comandos do host".into(),
        ok: missing_commands.is_empty(),
        detail: if missing_commands.is_empty() {
            "Ferramentas obrigatórias do host presentes".into()
        } else {
            format!("{} comando(s) ausente(s) no host", missing_commands.len())
        },
    });

    for requirement in PKG_REQUIREMENTS {
        let version = probe.pkg_config_version(requirement.package)?;
        match (version, requirement.min_version) {
            (None, _) => missing_pkg_config.push(format!("{} (ausente)", requirement.package)),
            (Some(actual), Some(min)) if !version_at_least(&actual, min) => {
                missing_pkg_config.push(format!(
                    "{} (instalado {actual}, requerido >= {min})",
                    requirement.package
                ));
            }
            (Some(_), _) => {}
        }
    }
    checks.push(Check {
        label: "Bibliotecas (pkg-config)".into(),
        ok: missing_pkg_config.is_empty(),
        detail: if missing_pkg_config.is_empty() {
            "Todas as bibliotecas mínimas encontradas".into()
        } else {
            format!(
                "{} biblioteca(s)/versão(ões) ausente(s)",
                missing_pkg_config.len()
            )
        },
    });

    if let Some(family) = family {
        let required = packages::required_packages(family)?;
        missing_packages = probe.missing_packages(family, &required)?;
        checks.push(Check {
            label: "Pacotes da distro".into(),
            ok: missing_packages.is_empty(),
            detail: if missing_packages.is_empty() {
                "Todos os grupos lógicos do Fusion estão instalados".into()
            } else {
                format!(
                    "{} pacote(s) ausente(s) no catálogo do Fusion",
                    missing_packages.len()
                )
            },
        });
    }

    let has_missing = checks.iter().any(|check| !check.ok)
        || !missing_packages.is_empty()
        || !missing_commands.is_empty()
        || !missing_pkg_config.is_empty();
    let status = if !unsupported.is_empty() {
        ReportStatus::Unsupported
    } else if has_missing {
        ReportStatus::Missing
    } else {
        ReportStatus::Compatible
    };

    Ok(Report {
        status,
        distro,
        family,
        arch,
        checks,
        unsupported,
        missing_packages,
        missing_commands,
        missing_pkg_config,
        warnings,
    })
}

pub fn check_system() -> Result<Report> {
    analyze(&SystemProbe)
}

pub fn format_report(report: &Report) -> String {
    let mut lines = vec![
        format!("Status: {}", report.status.label()),
        format!("Sistema: {}", report.distro),
    ];
    for check in &report.checks {
        lines.push(format!(
            "[{}] {}: {}",
            if check.ok { "OK" } else { "!" },
            check.label,
            check.detail
        ));
    }
    if !report.unsupported.is_empty() {
        lines.push("Não suportado:".into());
        lines.extend(report.unsupported.iter().map(|item| format!("- {item}")));
    }
    if !report.missing_packages.is_empty() {
        lines.push(format!(
            "Pacotes ausentes ({}): {}",
            report.missing_packages.len(),
            report.missing_packages.join(", ")
        ));
    }
    if !report.missing_commands.is_empty() {
        lines.push(format!(
            "Comandos ausentes: {}",
            report.missing_commands.join(", ")
        ));
    }
    if !report.missing_pkg_config.is_empty() {
        lines.push("Bibliotecas ausentes:".into());
        lines.extend(
            report
                .missing_pkg_config
                .iter()
                .map(|item| format!("- {item}")),
        );
    }
    for warning in &report.warnings {
        lines.push(format!("Aviso: {warning}"));
    }
    lines.join("\n")
}

struct SystemProbe;

impl Probe for SystemProbe {
    fn os_release(&self) -> Result<String> {
        host::read_host_text("/etc/os-release")
    }

    fn arch(&self) -> String {
        std::env::consts::ARCH.to_string()
    }

    fn is_regular_user(&self) -> Result<bool> {
        Ok(processes::output(host::command("/usr/bin/id").arg("-u"))?.trim() != "0")
    }

    fn home_writable(&self) -> Result<bool> {
        let home = paths::home();
        Ok(rustix::fs::access(&home, rustix::fs::Access::WRITE_OK).is_ok())
    }

    fn has_command(&self, command: &str) -> Result<bool> {
        Ok(host::host_has_program(command))
    }

    fn pkg_config_version(&self, package: &str) -> Result<Option<String>> {
        let mut command = host::command("/usr/bin/pkg-config");
        command.args(["--modversion", package]);
        match processes::output(&mut command) {
            Ok(output) => {
                let version = output.trim();
                Ok((!version.is_empty()).then(|| version.to_string()))
            }
            Err(_) => Ok(None),
        }
    }

    fn amd_gpu(&self) -> Result<bool> {
        let script = r#"
            for d in /sys/bus/pci/devices/*; do
                [ -r "$d/vendor" ] || continue
                [ "$(cat "$d/vendor")" = "0x1002" ] || continue
                case "$(cat "$d/class" 2>/dev/null)" in
                    0x03*) exit 0 ;;
                esac
            done
            exit 1
        "#;
        let mut command = host::command("/usr/bin/sh");
        command.args(["-c", script]);
        let status = command.status().map_err(|error| {
            LauncherError::Validation(format!("Falha ao consultar GPU AMD: {error}"))
        })?;
        Ok(status.success())
    }

    fn nvidia_gpu(&self) -> Result<bool> {
        let script = r#"
            for d in /sys/bus/pci/devices/*; do
                [ -r "$d/vendor" ] || continue
                [ "$(cat "$d/vendor")" = "0x10de" ] || continue
                case "$(cat "$d/class" 2>/dev/null)" in
                    0x03*) exit 0 ;;
                esac
            done
            exit 1
        "#;
        let mut command = host::command("/usr/bin/sh");
        command.args(["-c", script]);
        let status = command.status().map_err(|error| {
            LauncherError::Validation(format!("Falha ao consultar GPU NVIDIA: {error}"))
        })?;
        Ok(status.success())
    }

    fn render_device(&self) -> Result<bool> {
        let mut command = host::command("/usr/bin/sh");
        command.args([
            "-c",
            "for d in /dev/dri/renderD*; do [ -c \"$d\" ] && exit 0; done; exit 1",
        ]);
        let status = command.status().map_err(|error| {
            LauncherError::Validation(format!("Falha ao consultar /dev/dri: {error}"))
        })?;
        Ok(status.success())
    }

    fn vulkan_nvidia_ok(&self) -> Result<bool> {
        let mut command = host::command("/usr/bin/sh");
        command.args([
            "-c",
            "[ -f /usr/share/vulkan/icd.d/nvidia_icd.json ] || [ -f /usr/share/vulkan/icd.d/nouveau_icd.x86_64.json ] || [ -f /etc/vulkan/icd.d/nvidia_icd.json ]",
        ]);
        let status = command.status().map_err(|error| {
            LauncherError::Validation(format!("Falha ao consultar ICD Vulkan NVIDIA/NVK: {error}"))
        })?;
        Ok(status.success())
    }

    fn vulkan_radv_ok(&self) -> Result<bool> {
        let mut command = host::command("/usr/bin/timeout");
        command.args(["20", "/usr/bin/vulkaninfo", "--summary"]);
        match processes::output(&mut command) {
            Ok(output) => Ok(output.lines().any(|line| {
                let line = line.trim();
                line.starts_with("driverName") && line.contains("radv")
            })),
            Err(_) => Ok(false),
        }
    }

    fn systemd_user_ok(&self) -> Result<bool> {
        let mut command = host::command("/usr/bin/systemctl");
        command.args(["--user", "show-environment"]);
        Ok(processes::output(&mut command).is_ok())
    }

    fn free_bytes(&self) -> Result<u64> {
        let home = paths::home();
        let stat = rustix::fs::statvfs(&home).map_err(|error| {
            LauncherError::Validation(format!("Falha ao consultar espaço livre: {error}"))
        })?;
        Ok((stat.f_bavail as u64).saturating_mul(stat.f_frsize as u64))
    }

    fn missing_packages(&self, _family: DistroFamily, packages: &[String]) -> Result<Vec<String>> {
        let Some(manager) = PackageManager::detect()? else {
            return Ok(packages.to_vec());
        };
        manager.missing(packages)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::{BTreeMap, BTreeSet};

    struct MockProbe {
        os_release: String,
        arch: String,
        regular_user: bool,
        home_writable: bool,
        commands: BTreeSet<String>,
        pkg_versions: BTreeMap<String, String>,
        amd_gpu: bool,
        render_device: bool,
        vulkan_ok: bool,
        systemd_user_ok: bool,
        free_bytes: u64,
        missing_packages: Vec<String>,
    }

    impl MockProbe {
        fn compatible() -> Self {
            let mut commands: BTreeSet<String> = REQUIRED_HOST_COMMANDS
                .iter()
                .map(|value| (*value).to_string())
                .collect();
            commands.insert("pkexec".into());
            let pkg_versions = PKG_REQUIREMENTS
                .iter()
                .map(|requirement| {
                    (
                        requirement.package.to_string(),
                        requirement.min_version.unwrap_or("1.0").to_string(),
                    )
                })
                .collect();
            Self {
                os_release: "ID=fedora\nVERSION_ID=45\n".into(),
                arch: "x86_64".into(),
                regular_user: true,
                home_writable: true,
                commands,
                pkg_versions,
                amd_gpu: true,
                render_device: true,
                vulkan_ok: true,
                systemd_user_ok: true,
                free_bytes: 8 * 1024 * 1024 * 1024,
                missing_packages: Vec::new(),
            }
        }
    }

    impl Probe for MockProbe {
        fn os_release(&self) -> Result<String> {
            Ok(self.os_release.clone())
        }
        fn arch(&self) -> String {
            self.arch.clone()
        }
        fn is_regular_user(&self) -> Result<bool> {
            Ok(self.regular_user)
        }
        fn home_writable(&self) -> Result<bool> {
            Ok(self.home_writable)
        }
        fn has_command(&self, command: &str) -> Result<bool> {
            Ok(self.commands.contains(command))
        }
        fn pkg_config_version(&self, package: &str) -> Result<Option<String>> {
            Ok(self.pkg_versions.get(package).cloned())
        }
        fn amd_gpu(&self) -> Result<bool> {
            Ok(self.amd_gpu)
        }
        fn render_device(&self) -> Result<bool> {
            Ok(self.render_device)
        }
        fn vulkan_radv_ok(&self) -> Result<bool> {
            Ok(self.vulkan_ok)
        }
        fn systemd_user_ok(&self) -> Result<bool> {
            Ok(self.systemd_user_ok)
        }
        fn free_bytes(&self) -> Result<u64> {
            Ok(self.free_bytes)
        }
        fn missing_packages(
            &self,
            _family: DistroFamily,
            _packages: &[String],
        ) -> Result<Vec<String>> {
            Ok(self.missing_packages.clone())
        }
    }

    #[test]
    fn compatible_system_passes_all_checks() {
        let report = analyze(&MockProbe::compatible()).unwrap();
        assert_eq!(report.status, ReportStatus::Compatible);
        assert!(report.unsupported.is_empty());
        assert!(report.missing_packages.is_empty());
        assert!(report.missing_commands.is_empty());
        assert!(report.missing_pkg_config.is_empty());
        assert!(report.warnings.is_empty());
        assert!(report.checks.iter().all(|check| check.ok));
    }

    #[test]
    fn missing_items_and_old_libraries_are_reported() {
        let mut probe = MockProbe::compatible();
        probe.commands.remove("bwrap");
        probe.commands.remove("pkexec");
        probe.systemd_user_ok = false;
        probe.missing_packages = vec!["bubblewrap".into(), "systemd".into()];
        probe.pkg_versions.insert("libdrm".into(), "2.4.120".into());
        probe.pkg_versions.remove("wayland-protocols");
        probe.free_bytes = 512 * 1024 * 1024;
        let report = analyze(&probe).unwrap();
        assert_eq!(report.status, ReportStatus::Missing);
        assert_eq!(report.missing_commands, ["bwrap"]);
        assert_eq!(
            report.missing_packages,
            ["bubblewrap".to_string(), "systemd".to_string()]
        );
        assert!(
            report
                .missing_pkg_config
                .iter()
                .any(|item| item.contains("libdrm") && item.contains("2.4.133"))
        );
        assert!(
            report
                .missing_pkg_config
                .iter()
                .any(|item| item.contains("wayland-protocols"))
        );
        assert!(
            report
                .checks
                .iter()
                .any(|check| check.label == "Polkit" && !check.ok)
        );
        assert!(
            report
                .checks
                .iter()
                .any(|check| check.label == "systemd de usuário" && !check.ok)
        );
        assert!(
            report
                .checks
                .iter()
                .any(|check| check.label == "Espaço em disco" && !check.ok)
        );
    }

    #[test]
    fn unsupported_distro_or_gpu_is_blocked_with_reason() {
        let mut probe = MockProbe::compatible();
        probe.os_release = "ID=alpine\n".into();
        let report = analyze(&probe).unwrap();
        assert_eq!(report.status, ReportStatus::Unsupported);
        assert!(
            report
                .unsupported
                .iter()
                .any(|item| item.contains("Distro não suportada"))
        );

        let mut probe = MockProbe::compatible();
        probe.amd_gpu = false;
        let report = analyze(&probe).unwrap();
        assert_eq!(report.status, ReportStatus::Unsupported);
        assert!(
            report
                .unsupported
                .iter()
                .any(|item| item.contains("GPU AMD"))
        );
    }

    #[test]
    fn supported_distro_families_pass_preflight_catalog_checks() {
        for (os_release, expected) in [
            ("ID=fedora\nVERSION_ID=45\n", DistroFamily::Fedora),
            (
                "ID=ubuntu\nID_LIKE=debian\nVERSION_ID=24.04\n",
                DistroFamily::Debian,
            ),
            ("ID=cachyos\nID_LIKE=arch\n", DistroFamily::Arch),
            (
                "ID=\"opensuse-tumbleweed\"\nID_LIKE=\"opensuse suse\"\n",
                DistroFamily::OpenSuse,
            ),
        ] {
            let mut probe = MockProbe::compatible();
            probe.os_release = os_release.into();
            let report = analyze(&probe).unwrap();
            assert_eq!(report.status, ReportStatus::Compatible, "{os_release}");
            assert_eq!(report.family, Some(expected));
            assert!(
                report
                    .checks
                    .iter()
                    .any(|check| check.label == "Distro" && check.ok)
            );
        }
    }

    #[test]
    fn version_comparison_handles_numeric_order_and_suffixes() {
        assert!(version_at_least("2.4.134", "2.4.133"));
        assert!(!version_at_least("2.4.120", "2.4.133"));
        assert!(version_at_least("1.50", "1.49"));
        assert!(version_at_least("1.3.0", "1.3"));
        assert!(!version_at_least("1.2.99", "1.3"));
        assert!(!version_at_least("not-a-version", "1.0"));
    }

    #[test]
    fn low_disk_space_warns_but_does_not_block_above_minimum() {
        let mut probe = MockProbe::compatible();
        probe.free_bytes = 2 * 1024 * 1024 * 1024;
        let report = analyze(&probe).unwrap();
        assert_eq!(report.status, ReportStatus::Compatible);
        assert!(
            report
                .warnings
                .iter()
                .any(|item| item.contains("Menos de 4 GiB"))
        );
    }
}
