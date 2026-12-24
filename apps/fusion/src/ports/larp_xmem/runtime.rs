use std::{
    fs,
    path::{Path, PathBuf},
};

use sen614_core::{
    error::{LauncherError, Result},
    services::downloads::Digest,
};
use serde::{Deserialize, Serialize};

use super::{
    super::xmem::{contract::BASE_PROTON, graphics as xmem_graphics},
    contract::{BASE_XMEM, prefix_for_proton},
};

const ICD: &str = "share/vulkan/icd.d/radeon_icd.x86_64.json";
const RADV_LIB: &str = "lib64/libvulkan_radeon.so";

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

pub fn compiler(root: &Path) -> Result<PathBuf> {
    let path = root
        .join("versions")
        .join(BASE_XMEM)
        .join("deps/d3dcompiler_47.dll");
    if !path.is_file() {
        return Err(LauncherError::Validation(
            "d3dcompiler_47 do runtime validado indisponível".into(),
        ));
    }
    Ok(path)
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
    let mesa = match &state.current.radv {
        Some(hash) => radv_path(root, hash)?,
        None if state.follow_radv => xmem_follow_mesa(root)?,
        None => {
            validate_mesa(&base_mesa)?;
            base_mesa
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
}
