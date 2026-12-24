use std::path::Path;

use sen614_core::{
    error::{LauncherError, Result},
    services::downloads::Digest,
};

const REQUIRED_FILES: &[&str] = &[
    "target/x86_64-pc-windows-msvc/release/victory.exe",
    "deps/mesa-inst/share/vulkan/icd.d/radeon_icd.x86_64.json",
    "deps/mesa-inst/lib64/libvulkan_radeon.so",
    "deps/dxc/dxcompiler.dll",
    "deps/dxc/dxil.dll",
    "local/prefix/system.reg",
    "local/prefix/drive_c/windows/system32/d3d12.dll",
    "local/prefix/drive_c/windows/system32/d3d12core.dll",
    "local/prefix/drive_c/windows/system32/dxgi.dll",
    "local/prefix/drive_c/windows/system32/d3dcompiler_47.dll",
    "local/prefix/drive_c/windows/system32/amdxc64.dll",
];

const REQUIRED_HASHES: &[(&str, &str)] = &[
    (
        "deps/fsr4/amd_fidelityfx_upscaler_dx12.dll",
        "aad4fccccb29084a655f9a4f9f613bd22c8c03fb4a0f8840148cc6543b4ccace",
    ),
    (
        "deps/fsr4/amd_fidelityfx_framegeneration_dx12.dll",
        "e6843252f58b0341a0d80f6a20bc0d840643ee95bc48c22cac08745344577bb6",
    ),
    (
        "local/prefix/drive_c/windows/system32/amdxcffx64.dll",
        "4e7dc37aebea3a90e3d3cc43e24cb2b54176b2535315f20dbe63b3b7cfc56b1e",
    ),
];

fn require_file(path: &Path) -> Result<()> {
    let metadata = path
        .symlink_metadata()
        .map_err(|error| LauncherError::io(path, error))?;
    if !metadata.is_file() || metadata.len() == 0 {
        return Err(LauncherError::Validation(format!(
            "Componente ausente: {}",
            path.display()
        )));
    }
    Ok(())
}

pub fn validate_windows_version(reg: &str) -> Result<()> {
    let mut in_global = false;
    let mut product = false;
    let mut build = false;
    for line in reg.lines() {
        if line.starts_with('[') {
            in_global = line
                .replace(r"\\", r"\")
                .starts_with(r"[Software\Microsoft\Windows NT\CurrentVersion]");
        }
        if in_global {
            product |= line == "\"ProductName\"=\"Microsoft Windows 11\"";
            if let Some(value) = line
                .strip_prefix("\"CurrentBuildNumber\"=\"")
                .and_then(|value| value.strip_suffix('"'))
            {
                build |= value.parse::<u32>().is_ok_and(|number| number >= 22000);
            }
        }
    }
    if product && build {
        Ok(())
    } else {
        Err(LauncherError::Validation(
            "Prefixo global não confirma Windows 11".into(),
        ))
    }
}

pub fn validate(root: &Path) -> Result<()> {
    for relative in REQUIRED_FILES {
        require_file(&root.join(relative))?;
    }
    for (relative, expected) in REQUIRED_HASHES {
        let path = root.join(relative);
        require_file(&path)?;
        if !Digest::Sha256((*expected).into()).verify(&path)? {
            return Err(LauncherError::Validation(format!(
                "Componente divergente: {relative}"
            )));
        }
    }
    let reg = std::fs::read_to_string(root.join("local/prefix/system.reg"))
        .map_err(|error| LauncherError::io(root.join("local/prefix/system.reg"), error))?;
    validate_windows_version(&reg)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn windows_version_parser_requires_windows_11() {
        let valid = r#"
[Software\Microsoft\Windows NT\CurrentVersion]
"ProductName"="Microsoft Windows 11"
"CurrentBuildNumber"="22631"
"#;
        validate_windows_version(valid).unwrap();
        let old = valid.replace("22631", "19045");
        assert!(validate_windows_version(&old).is_err());
        let product = valid.replace("Windows 11", "Windows 10");
        assert!(validate_windows_version(&product).is_err());
    }

    #[test]
    fn invalid_root_reports_missing_component_before_hashing() {
        let path =
            std::env::temp_dir().join(format!("sen614-xmem-artifacts-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&path);
        std::fs::create_dir_all(&path).unwrap();
        assert!(validate(&path).is_err());
        std::fs::remove_dir_all(&path).unwrap();
    }
}
