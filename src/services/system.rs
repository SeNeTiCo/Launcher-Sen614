use crate::{
    error::{LauncherError, Result},
    services::host,
};
use std::fs;

#[derive(Debug)]
pub struct Compatibility {
    pub distro: String,
    pub distro_version: String,
    pub arch: String,
    pub ram_mib: u64,
    pub amd_gpu: bool,
    pub warnings: Vec<String>,
}

fn os_value(text: &str, key: &str) -> Option<String> {
    text.lines().find_map(|line| {
        line.strip_prefix(&format!("{key}="))
            .map(|value| value.trim().trim_matches('"').to_string())
    })
}

pub fn inspect() -> Result<Compatibility> {
    host::require_regular_user()?;
    let os = host::read_host_text("/etc/os-release")?;
    let distro = os_value(&os, "ID").unwrap_or_else(|| "desconhecida".into());
    let distro_version = os_value(&os, "VERSION_ID").unwrap_or_default();
    let arch = std::env::consts::ARCH.to_string();
    let cpu =
        fs::read_to_string("/proc/cpuinfo").map_err(|e| LauncherError::io("/proc/cpuinfo", e))?;
    let flags = cpu
        .lines()
        .find_map(|line| {
            line.strip_prefix("flags")
                .and_then(|rest| rest.split_once(':').map(|(_, value)| value))
        })
        .unwrap_or("");
    let mem =
        fs::read_to_string("/proc/meminfo").map_err(|e| LauncherError::io("/proc/meminfo", e))?;
    let ram_mib = mem
        .lines()
        .find(|line| line.starts_with("MemTotal:"))
        .and_then(|line| line.split_whitespace().nth(1))
        .and_then(|value| value.parse::<u64>().ok())
        .unwrap_or(0)
        / 1024;
    let devices = fs::read_dir("/sys/bus/pci/devices")
        .map_err(|e| LauncherError::io("/sys/bus/pci/devices", e))?;
    let amd_gpu = devices.filter_map(|entry| entry.ok()).any(|entry| {
        fs::read_to_string(entry.path().join("vendor")).is_ok_and(|v| v.trim() == "0x1002")
            && fs::read_to_string(entry.path().join("class")).is_ok_and(|c| c.starts_with("0x03"))
    });
    let mut warnings = Vec::new();
    if arch != "x86_64" {
        warnings.push("Arquitetura diferente de x86-64".into());
    }
    if !flags.split_whitespace().any(|flag| flag == "avx2") {
        warnings.push("CPU sem AVX2 (exigido pelo PengVIn)".into());
    }
    if !amd_gpu {
        warnings.push("GPU AMD não encontrada (PengVIn exige AMD RDNA 2/3/4)".into());
    }
    if ram_mib < 8192 {
        warnings.push("Memória abaixo de 8 GiB".into());
    }
    Ok(Compatibility {
        distro,
        distro_version,
        arch,
        ram_mib,
        amd_gpu,
        warnings,
    })
}
