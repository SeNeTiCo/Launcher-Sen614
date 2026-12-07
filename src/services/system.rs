use crate::error::{LauncherError, Result};
use std::{fs, path::Path};
#[derive(Debug)]
pub struct Compatibility {
    pub fedora_version: String,
    pub ram_mib: u64,
    pub amd_gpu: bool,
    pub warnings: Vec<String>,
}
pub fn inspect() -> Result<Compatibility> {
    if crate::services::processes::output(
        crate::services::processes::command("/usr/bin/id").arg("-u"),
    )?
    .trim()
        == "0"
    {
        return Err(LauncherError::Validation(
            "Execute o launcher como usuário comum, sem sudo".into(),
        ));
    }
    let os = fs::read_to_string("/etc/os-release")
        .map_err(|e| LauncherError::io("/etc/os-release", e))?;
    let value = |key: &str| {
        os.lines()
            .find_map(|l| l.strip_prefix(&format!("{key}=")))
            .map(|x| x.trim_matches('"').to_string())
    };
    if value("ID").as_deref() != Some("fedora") || std::env::consts::ARCH != "x86_64" {
        return Err(LauncherError::Validation(
            "A versão inicial requer Fedora x86-64".into(),
        ));
    }
    let cpu =
        fs::read_to_string("/proc/cpuinfo").map_err(|e| LauncherError::io("/proc/cpuinfo", e))?;
    let flags = cpu
        .lines()
        .find_map(|l| {
            l.strip_prefix("flags")
                .and_then(|l| l.split_once(':').map(|x| x.1))
        })
        .unwrap_or("");
    for f in [
        "avx", "avx2", "bmi1", "bmi2", "f16c", "fma", "movbe", "xsave", "sse4_2", "ssse3",
        "popcnt", "cx16",
    ] {
        if !flags.split_whitespace().any(|x| x == f) {
            return Err(LauncherError::Validation(format!(
                "CPU sem recurso necessário: {f}"
            )));
        }
    }
    let mem =
        fs::read_to_string("/proc/meminfo").map_err(|e| LauncherError::io("/proc/meminfo", e))?;
    let ram = mem
        .lines()
        .find(|x| x.starts_with("MemTotal:"))
        .and_then(|x| x.split_whitespace().nth(1))
        .and_then(|x| x.parse::<u64>().ok())
        .unwrap_or(0)
        / 1024;
    let devices = fs::read_dir("/sys/bus/pci/devices")
        .map_err(|e| LauncherError::io("/sys/bus/pci/devices", e))?;
    let amd = devices.filter_map(|x| x.ok()).any(|x| {
        fs::read_to_string(x.path().join("vendor")).is_ok_and(|v| v.trim() == "0x1002")
            && fs::read_to_string(x.path().join("class")).is_ok_and(|c| c.starts_with("0x03"))
    });
    if !amd {
        return Err(LauncherError::Validation("GPU AMD não encontrada".into()));
    }
    let version = value("VERSION_ID").unwrap_or_default();
    let mut warnings = Vec::new();
    if version != "45" {
        warnings.push("Fedora diferente da versão 45 auditada".into());
    }
    if ram < 24576 {
        warnings.push("Memória abaixo da máquina de referência; requer perfil compatível".into());
    }
    if !Path::new("/usr/bin/pkexec").is_file() {
        warnings.push("Polkit/pkexec não encontrado".into());
    }
    Ok(Compatibility {
        fedora_version: version,
        ram_mib: ram,
        amd_gpu: amd,
        warnings,
    })
}
