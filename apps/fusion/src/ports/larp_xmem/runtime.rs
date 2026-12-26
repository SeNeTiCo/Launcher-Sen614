use std::{
    fs,
    path::{Path, PathBuf},
};

use sen614_core::{
    error::{LauncherError, Result},
    services::{
        downloads::{self, Digest},
        host, paths, processes, storage,
    },
};
use serde::{Deserialize, Serialize};

use super::{
    super::xmem::{contract::BASE_PROTON, graphics as xmem_graphics, proton as xmem_proton},
    contract::{BASE_XMEM, prefix_for_proton},
};

const ICD: &str = "share/vulkan/icd.d/radeon_icd.x86_64.json";
const RADV_LIB: &str = "lib64/libvulkan_radeon.so";
pub const SYSTEM_VULKAN_SENTINEL: &str = "system-vulkan";
const SYSTEM_VULKAN_MARKER: &str = "graphics-runtime/system-vulkan";
const D3DCOMPILER_PKG_URL: &str = "https://api.nuget.org/v3-flatcontainer/microsoft.windows.sdk.cpp/10.0.22621.755/microsoft.windows.sdk.cpp.10.0.22621.755.nupkg";
const D3DCOMPILER_PKG_SHA256: &str =
    "c3d1ddffcbde4a02eafc21281b95f47fc92940ddda67cbb67e3c7ae18b3136bc";
const D3DCOMPILER_PKG_ENTRY: &str = "c/Redist/D3D/x64/d3dcompiler_47.dll";
const D3DCOMPILER_DLL_SHA256: &str =
    "7353f25dc5cf84d09894e3e0461cef0e56799adbc617fce37620ca67240b547d";

/// Independent Fusion shared runtime root used when Xmem is not installed.
pub fn shared_root() -> PathBuf {
    crate::paths::data_root().join("runtime")
}

/// Default location where PengVIn installs its patched Mesa/RADV build.
pub fn pengvin_mesa_dir() -> PathBuf {
    paths::host_xdg_data_home().join("PengVIn/deps/mesa-inst")
}

fn has_pci_gpu_vendor(vendor_hex: &str) -> bool {
    let Ok(entries) = fs::read_dir("/sys/bus/pci/devices") else {
        return false;
    };
    for entry in entries.flatten() {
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
    false
}

pub fn has_amd_gpu() -> bool {
    has_pci_gpu_vendor("0x1002")
}

pub fn has_nvidia_gpu() -> bool {
    has_pci_gpu_vendor("0x10de")
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
struct Selection {
    radv: Option<String>,
    proton: String,
}

impl Default for Selection {
    fn default() -> Self {
        Self {
            radv: None,
            proton: BASE_PROTON.into(),
        }
    }
}

#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
struct State {
    current: Selection,
    previous_radv: Option<String>,
    previous_proton: Option<String>,
    functional: Option<Selection>,
    follow_radv: bool,
}

fn state_path(root: &Path) -> PathBuf {
    root.join("graphics-runtime/larpcity.toml")
}

fn load_state(root: &Path) -> Result<State> {
    let path = state_path(root);
    match fs::read_to_string(&path) {
        Ok(text) => {
            if text.len() > 16384 {
                return Err(LauncherError::Validation(
                    "Estado gráfico do larp-xmem excede o limite".into(),
                ));
            }
            Ok(toml::from_str(&text)?)
        }
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(State::default()),
        Err(error) => Err(LauncherError::io(path, error)),
    }
}

fn valid_proton_name(name: &str) -> bool {
    !name.is_empty()
        && name.len() <= 128
        && name.starts_with("GE-Proton")
        && name
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-'))
}

fn validate_proton(path: &Path) -> Result<()> {
    for file in [
        "files/bin/wine",
        "files/bin/wineserver",
        "files/lib/wine/vkd3d-proton/x86_64-windows/d3d12.dll",
        "files/lib/wine/vkd3d-proton/x86_64-windows/d3d12core.dll",
        "files/lib/wine/dxvk/x86_64-windows/dxgi.dll",
    ] {
        if !path.join(file).is_file() {
            return Err(LauncherError::Validation(format!(
                "Componente do GE-Proton ausente: {file}"
            )));
        }
    }
    Ok(())
}

fn validate_mesa(path: &Path) -> Result<()> {
    if !path.join(ICD).is_file() || !path.join(RADV_LIB).is_file() {
        return Err(LauncherError::Validation(
            "Mesa/RADV selecionado indisponível".into(),
        ));
    }
    Ok(())
}

fn radv_path(root: &Path, hash: &str) -> Result<PathBuf> {
    if hash.len() != 64 || !hash.bytes().all(|byte| byte.is_ascii_hexdigit()) {
        return Err(LauncherError::Validation(
            "Identificador RADV inválido".into(),
        ));
    }
    let path = root.join("graphics-runtime/radv").join(hash);
    validate_mesa(&path)?;
    if !Digest::Sha256(hash.to_string()).verify(&path.join(RADV_LIB))? {
        return Err(LauncherError::Validation(
            "Biblioteca RADV modificada ou corrompida".into(),
        ));
    }
    Ok(path)
}

fn xmem_follow_mesa(root: &Path) -> Result<PathBuf> {
    if let Some(hash) = xmem_graphics::selected_radv(root)? {
        return radv_path(root, &hash);
    }
    let xmem_state = super::super::xmem::contract::load_version_state(root)?;
    let mesa = root
        .join("versions")
        .join(&xmem_state.current.commit)
        .join("deps/mesa-inst");
    validate_mesa(&mesa)?;
    Ok(mesa)
}

fn save_state(root: &Path, state: &State) -> Result<()> {
    storage::write_text(&state_path(root), &toml::to_string_pretty(state)?)
}

fn sha256_file(path: &Path) -> Result<String> {
    let output = processes::output(host::command("/usr/bin/sha256sum").arg("--").arg(path))?;
    let digest = output
        .split_whitespace()
        .next()
        .unwrap_or_default()
        .to_ascii_lowercase();
    if digest.len() == 64 && digest.bytes().all(|b| b.is_ascii_hexdigit()) {
        Ok(digest)
    } else {
        Err(LauncherError::Validation(
            "Não foi possível calcular o SHA-256 do driver RADV".into(),
        ))
    }
}

/// Copies a validated Mesa/RADV directory (for example from PengVIn) into an
/// isolated SHA-256 snapshot under `root/graphics-runtime/radv/<sha256>`.
pub fn snapshot_radv(root: &Path, source_mesa: &Path) -> Result<String> {
    validate_mesa(source_mesa)?;
    let hash = sha256_file(&source_mesa.join(RADV_LIB))?;
    let target = root.join("graphics-runtime/radv").join(&hash);
    if target.is_dir() && validate_mesa(&target).is_ok() {
        if Digest::Sha256(hash.clone()).verify(&target.join(RADV_LIB))? {
            return Ok(hash);
        }
        fs::remove_dir_all(&target).map_err(|error| LauncherError::io(&target, error))?;
    }
    let parent = root.join("graphics-runtime/radv");
    fs::create_dir_all(&parent).map_err(|error| LauncherError::io(&parent, error))?;
    let staging = parent.join(format!(".staging-radv-{}", std::process::id()));
    let _ = fs::remove_dir_all(&staging);
    fs::create_dir_all(staging.join("share/vulkan/icd.d"))
        .map_err(|error| LauncherError::io(&staging, error))?;
    fs::create_dir_all(staging.join("lib64"))
        .map_err(|error| LauncherError::io(&staging, error))?;
    let outcome: Result<()> = (|| {
        fs::copy(source_mesa.join(ICD), staging.join(ICD))
            .map_err(|error| LauncherError::io(source_mesa.join(ICD), error))?;
        fs::copy(source_mesa.join(RADV_LIB), staging.join(RADV_LIB))
            .map_err(|error| LauncherError::io(source_mesa.join(RADV_LIB), error))?;
        let amdgpu_ids = source_mesa.join("share/libdrm/amdgpu.ids");
        if amdgpu_ids.is_file() {
            let dest_dir = staging.join("share/libdrm");
            fs::create_dir_all(&dest_dir).map_err(|error| LauncherError::io(&dest_dir, error))?;
            let _ = fs::copy(&amdgpu_ids, dest_dir.join("amdgpu.ids"));
        }
        validate_mesa(&staging)?;
        fs::rename(&staging, &target).map_err(|error| LauncherError::io(&target, error))?;
        Ok(())
    })();
    if outcome.is_err() {
        let _ = fs::remove_dir_all(&staging);
    }
    outcome?;
    Ok(hash)
}

fn find_system_radv() -> Option<(PathBuf, PathBuf)> {
    let icd = [
        "/usr/share/vulkan/icd.d/radeon_icd.x86_64.json",
        "/usr/share/vulkan/icd.d/radeon_icd.json",
    ]
    .into_iter()
    .map(PathBuf::from)
    .find(|p| p.is_file())?;
    let lib = [
        "/usr/lib64/libvulkan_radeon.so",
        "/usr/lib/x86_64-linux-gnu/libvulkan_radeon.so",
        "/usr/lib/libvulkan_radeon.so",
    ]
    .into_iter()
    .map(PathBuf::from)
    .find(|p| p.is_file())?;
    Some((icd, lib))
}

fn ensure_system_radv(root: &Path) -> Result<PathBuf> {
    let target = root.join("graphics-runtime/system-radv");
    if validate_mesa(&target).is_ok() {
        return Ok(target);
    }
    let (icd, lib) = find_system_radv().ok_or_else(|| {
        LauncherError::Validation(
            "Driver Vulkan RADV não encontrado no sistema (instale mesa-vulkan-drivers)".into(),
        )
    })?;
    let staging = root.join(format!(
        "graphics-runtime/.staging-sys-radv-{}",
        std::process::id()
    ));
    let _ = fs::remove_dir_all(&staging);
    fs::create_dir_all(staging.join("share/vulkan/icd.d"))
        .map_err(|error| LauncherError::io(&staging, error))?;
    fs::create_dir_all(staging.join("lib64"))
        .map_err(|error| LauncherError::io(&staging, error))?;
    let outcome: Result<()> = (|| {
        fs::copy(&icd, staging.join(ICD)).map_err(|error| LauncherError::io(&icd, error))?;
        fs::copy(&lib, staging.join(RADV_LIB)).map_err(|error| LauncherError::io(&lib, error))?;
        validate_mesa(&staging)?;
        if target.exists() {
            fs::remove_dir_all(&target).map_err(|error| LauncherError::io(&target, error))?;
        }
        fs::rename(&staging, &target).map_err(|error| LauncherError::io(&target, error))?;
        Ok(())
    })();
    if outcome.is_err() {
        let _ = fs::remove_dir_all(&staging);
    }
    outcome?;
    Ok(target)
}

/// Ensures native x64 Microsoft Windows 11 SDK `d3dcompiler_47.dll` (SM 5.1)
/// is present under `root/dlls/d3dcompiler_47.dll`.
pub fn ensure_d3dcompiler(root: &Path, progress: &dyn Fn(&str), log: &Path) -> Result<PathBuf> {
    let xmem_path = root
        .join("versions")
        .join(BASE_XMEM)
        .join("deps/d3dcompiler_47.dll");
    if xmem_path.is_file() {
        return Ok(xmem_path);
    }
    let dll_dir = root.join("dlls");
    let target = dll_dir.join("d3dcompiler_47.dll");
    if target.is_file()
        && Digest::Sha256(D3DCOMPILER_DLL_SHA256.into())
            .verify(&target)
            .unwrap_or(false)
    {
        return Ok(target);
    }
    progress("Baixando d3dcompiler_47.dll (Windows 11 SDK oficial da Microsoft)");
    let downloads_dir = root.join("downloads");
    fs::create_dir_all(&downloads_dir).map_err(|error| LauncherError::io(&downloads_dir, error))?;
    let pkg = downloads_dir.join("microsoft-windows-sdk-cpp-10.0.22621.755.nupkg");
    downloads::fetch(
        D3DCOMPILER_PKG_URL,
        &pkg,
        &Digest::Sha256(D3DCOMPILER_PKG_SHA256.into()),
        log,
    )?;
    let staging = dll_dir.join(format!(".staging-d3dc-{}", std::process::id()));
    let _ = fs::remove_dir_all(&staging);
    fs::create_dir_all(&staging).map_err(|error| LauncherError::io(&staging, error))?;
    let outcome: Result<()> = (|| {
        processes::run(
            host::command("/usr/bin/unzip")
                .args(["-j", "-o"])
                .arg(&pkg)
                .arg(D3DCOMPILER_PKG_ENTRY)
                .arg("-d")
                .arg(&staging),
            log,
        )?;
        let extracted = staging.join("d3dcompiler_47.dll");
        if !extracted.is_file() {
            return Err(LauncherError::Validation(
                "d3dcompiler_47.dll não encontrada após extração".into(),
            ));
        }
        if !Digest::Sha256(D3DCOMPILER_DLL_SHA256.into()).verify(&extracted)? {
            return Err(LauncherError::Validation(
                "d3dcompiler_47.dll extraída com SHA-256 divergente".into(),
            ));
        }
        fs::create_dir_all(&dll_dir).map_err(|error| LauncherError::io(&dll_dir, error))?;
        fs::rename(&extracted, &target).map_err(|error| LauncherError::io(&target, error))?;
        Ok(())
    })();
    let _ = fs::remove_dir_all(&staging);
    let _ = fs::remove_file(&pkg);
    outcome?;
    Ok(target)
}

/// Ensures the shared Fusion runtime (GE-Proton, PengVIn RADV snapshot or
/// system RADV fallback, and native Microsoft `d3dcompiler_47.dll`) is
/// provisioned without requiring Xmem.
pub fn ensure_runtime(root: &Path, progress: &dyn Fn(&str), log: &Path) -> Result<()> {
    fs::create_dir_all(root).map_err(|error| LauncherError::io(root, error))?;
    xmem_proton::ensure(root, progress, log)?;
    ensure_d3dcompiler(root, progress, log)?;
    let state = load_state(root)?;
    let pengvin_mesa = pengvin_mesa_dir();
    if !has_amd_gpu() && has_nvidia_gpu() {
        progress(
            "GPU NVIDIA detectada (modo experimental): usando driver Vulkan do sistema (NVIDIA proprietário ou NVK)",
        );
        let marker = root.join(SYSTEM_VULKAN_MARKER);
        if let Some(parent) = marker.parent() {
            fs::create_dir_all(parent).map_err(|error| LauncherError::io(parent, error))?;
        }
        fs::write(&marker, "nvidia-system-vulkan\n")
            .map_err(|error| LauncherError::io(&marker, error))?;
    } else if state.current.radv.is_none() && validate_mesa(&pengvin_mesa).is_ok() {
        progress("Importando snapshot do RADV modificado do PengVIn");
        let hash = snapshot_radv(root, &pengvin_mesa)?;
        let mut updated = state;
        updated.current.radv = Some(hash);
        save_state(root, &updated)?;
    } else if larp_runtime(root).is_err() {
        progress("Preparando driver Vulkan RADV do sistema");
        ensure_system_radv(root)?;
    }
    validate_runtime(root)
}

pub fn compiler(root: &Path) -> Result<PathBuf> {
    let xmem_path = root
        .join("versions")
        .join(BASE_XMEM)
        .join("deps/d3dcompiler_47.dll");
    if xmem_path.is_file() {
        return Ok(xmem_path);
    }
    let shared_dll = root.join("dlls/d3dcompiler_47.dll");
    if shared_dll.is_file() {
        return Ok(shared_dll);
    }
    let proton_dll = root
        .join("runtimes")
        .join(BASE_PROTON)
        .join("files/lib/wine/x86_64-windows/d3dcompiler_47.dll");
    if proton_dll.is_file() {
        return Ok(proton_dll);
    }
    Err(LauncherError::Validation(
        "d3dcompiler_47 do runtime validado indisponível".into(),
    ))
}

pub fn larp_runtime(root: &Path) -> Result<(PathBuf, PathBuf, String)> {
    let state = load_state(root)?;
    if !valid_proton_name(&state.current.proton) {
        return Err(LauncherError::Validation(
            "Versão GE-Proton inválida".into(),
        ));
    }
    let proton_dir = root.join("runtimes").join(&state.current.proton);
    validate_proton(&proton_dir)?;
    let base_mesa = root.join("versions").join(BASE_XMEM).join("deps/mesa-inst");
    let system_mesa = root.join("graphics-runtime/system-radv");
    let system_vulkan_marker = root.join(SYSTEM_VULKAN_MARKER);
    let mesa = match &state.current.radv {
        Some(hash) => radv_path(root, hash)?,
        None if state.follow_radv => xmem_follow_mesa(root)?,
        None if validate_mesa(&base_mesa).is_ok() => base_mesa,
        None if validate_mesa(&system_mesa).is_ok() => system_mesa,
        None if system_vulkan_marker.is_file() => PathBuf::from(SYSTEM_VULKAN_SENTINEL),
        None => {
            return Err(LauncherError::Validation(
                "Mesa/RADV selecionado indisponível".into(),
            ));
        }
    };
    let prefix = prefix_for_proton(&state.current.proton);
    Ok((proton_dir, mesa, prefix))
}

pub fn validate_runtime(root: &Path) -> Result<()> {
    compiler(root)?;
    larp_runtime(root)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    fn temporary(name: &str) -> PathBuf {
        let path =
            std::env::temp_dir().join(format!("sen614-larp-runtime-{}-{name}", std::process::id()));
        let _ = fs::remove_dir_all(&path);
        fs::create_dir_all(&path).unwrap();
        path
    }

    fn fixture_mesa(path: &Path) {
        fs::create_dir_all(path.join("share/vulkan/icd.d")).unwrap();
        fs::create_dir_all(path.join("lib64")).unwrap();
        fs::write(path.join(ICD), "{}").unwrap();
        fs::write(path.join(RADV_LIB), b"radv").unwrap();
    }

    fn fixture_proton(root: &Path, name: &str) {
        let path = root.join("runtimes").join(name);
        for file in [
            "files/bin/wine",
            "files/bin/wineserver",
            "files/lib/wine/vkd3d-proton/x86_64-windows/d3d12.dll",
            "files/lib/wine/vkd3d-proton/x86_64-windows/d3d12core.dll",
            "files/lib/wine/dxvk/x86_64-windows/dxgi.dll",
        ] {
            let target = path.join(file);
            fs::create_dir_all(target.parent().unwrap()).unwrap();
            fs::write(target, b"x").unwrap();
        }
    }

    fn fixture_base(root: &Path) {
        let compiler = root
            .join("versions")
            .join(BASE_XMEM)
            .join("deps/d3dcompiler_47.dll");
        fs::create_dir_all(compiler.parent().unwrap()).unwrap();
        fs::write(&compiler, b"compiler").unwrap();
        fixture_mesa(&root.join("versions").join(BASE_XMEM).join("deps/mesa-inst"));
        fixture_proton(root, BASE_PROTON);
    }

    #[test]
    fn default_state_uses_base_xmem_mesa_and_proton() {
        let root = temporary("default");
        fixture_base(&root);
        let (proton, mesa, prefix) = larp_runtime(&root).unwrap();
        assert_eq!(proton, root.join("runtimes").join(BASE_PROTON));
        assert_eq!(
            mesa,
            root.join("versions").join(BASE_XMEM).join("deps/mesa-inst")
        );
        assert_eq!(prefix, "prefix");
        validate_runtime(&root).unwrap();
        fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn custom_proton_changes_prefix_and_missing_runtime_fails() {
        let root = temporary("custom");
        fixture_base(&root);
        fixture_proton(&root, "GE-Proton11-17-x86_64");
        let state = State {
            current: Selection {
                radv: None,
                proton: "GE-Proton11-17-x86_64".into(),
            },
            ..State::default()
        };
        let path = state_path(&root);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(&path, toml::to_string_pretty(&state).unwrap()).unwrap();
        let (proton, _, prefix) = larp_runtime(&root).unwrap();
        assert_eq!(proton, root.join("runtimes/GE-Proton11-17-x86_64"));
        assert_eq!(prefix, "prefix-GE-Proton11-17-x86_64");
        fs::remove_file(
            root.join("versions")
                .join(BASE_XMEM)
                .join("deps/d3dcompiler_47.dll"),
        )
        .unwrap();
        assert!(validate_runtime(&root).is_err());
        fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn snapshot_radv_isolates_driver_from_external_source() {
        let root = temporary("snapshot");
        let external = temporary("pengvin-mesa");
        fixture_mesa(&external);
        fixture_proton(&root, BASE_PROTON);
        fs::create_dir_all(root.join("dlls")).unwrap();
        fs::write(root.join("dlls/d3dcompiler_47.dll"), b"dll").unwrap();

        let hash = snapshot_radv(&root, &external).unwrap();
        let mut state = State::default();
        state.current.radv = Some(hash.clone());
        save_state(&root, &state).unwrap();

        // Removing the external source must not break the isolated snapshot.
        fs::remove_dir_all(&external).unwrap();
        let (_, mesa, _) = larp_runtime(&root).unwrap();
        assert_eq!(mesa, root.join("graphics-runtime/radv").join(hash));
        validate_runtime(&root).unwrap();

        fs::remove_dir_all(&root).unwrap();
    }
}
