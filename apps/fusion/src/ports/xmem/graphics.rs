use std::{
    fs,
    path::{Path, PathBuf},
};

use sen614_core::{
    error::{LauncherError, Result},
    services::{downloads::Digest, host, processes, storage},
};
use serde::{Deserialize, Serialize};

use super::contract::{BASE_PROTON, BASE_XMEM, LaunchSpec, RunMode};

const ICD: &str = "share/vulkan/icd.d/radeon_icd.x86_64.json";
const RADV_LIB: &str = "lib64/libvulkan_radeon.so";

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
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
#[serde(deny_unknown_fields)]
struct State {
    current: Selection,
    previous_radv: Option<String>,
    previous_proton: Option<String>,
    functional: Option<Selection>,
    #[serde(default)]
    follow_radv: bool,
}

fn state_path(root: &Path) -> PathBuf {
    root.join("graphics-runtime/xmem.toml")
}

fn load(root: &Path) -> Result<State> {
    let path = state_path(root);
    match fs::read_to_string(&path) {
        Ok(text) => {
            if text.len() > 16384 {
                return Err(LauncherError::Validation(
                    "Estado gráfico do Xmem excede o limite".into(),
                ));
            }
            let state: State = toml::from_str(&text)?;
            Ok(state)
        }
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(State::default()),
        Err(error) => Err(LauncherError::io(path, error)),
    }
}

fn save(root: &Path, state: &State) -> Result<()> {
    storage::write_text(&state_path(root), &toml::to_string_pretty(state)?)
}

fn valid_label(name: &str) -> bool {
    !name.is_empty()
        && name.len() <= 128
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

fn proton(root: &Path, name: &str) -> Result<PathBuf> {
    if !valid_label(name) || !name.starts_with("GE-Proton") {
        return Err(LauncherError::Validation(
            "Versão GE-Proton inválida".into(),
        ));
    }
    let path = root.join("runtimes").join(name);
    validate_proton(&path)?;
    Ok(path)
}

fn radv(root: &Path, selection: &Selection, bundled_mesa: &Path) -> Result<PathBuf> {
    let path = match &selection.radv {
        Some(hash) => {
            if hash.len() != 64 || !hash.bytes().all(|byte| byte.is_ascii_hexdigit()) {
                return Err(LauncherError::Validation(
                    "Identificador RADV inválido".into(),
                ));
            }
            let path = root.join("graphics-runtime/radv").join(hash);
            if !Digest::Sha256(hash.clone()).verify(&path.join(RADV_LIB))? {
                return Err(LauncherError::Validation(
                    "Biblioteca RADV modificada ou corrompida".into(),
                ));
            }
            path
        }
        None => bundled_mesa.to_path_buf(),
    };
    if !path.join(ICD).is_file() || !path.join(RADV_LIB).is_file() {
        return Err(LauncherError::Validation(
            "RADV selecionado indisponível".into(),
        ));
    }
    Ok(path)
}

fn copy_prefix(source: &Path, target: &Path, log: &Path) -> Result<()> {
    if target.exists() {
        return Ok(());
    }
    let Some(local) = target.parent() else {
        return Err(LauncherError::Validation("Prefixo do Xmem inválido".into()));
    };
    let stage = local.join(format!(".prefix-stage-{}", std::process::id()));
    if stage.exists() {
        fs::remove_dir_all(&stage).map_err(|error| LauncherError::io(&stage, error))?;
    }
    let copied = stage.join("prefix");
    let result = (|| {
        processes::run(
            host::command("/usr/bin/cp")
                .args(["-a", "--reflink=auto", "--"])
                .arg(source)
                .arg(&copied),
            log,
        )?;
        fs::rename(&copied, target).map_err(|error| LauncherError::io(target, error))
    })();
    let _ = fs::remove_dir_all(&stage);
    result
}

/// Applies the selected Proton/RADV state to the base launch spec, preserving
/// the exact v1 argument/environment contract.
pub fn apply_xmem_command(
    root: &Path,
    checkout: &Path,
    spec: &mut LaunchSpec,
    _mode: RunMode,
    log: &Path,
) -> Result<()> {
    let state = load(root)?;
    if state.current.radv.is_some() {
        let mesa = radv(root, &state.current, &checkout.join("deps/mesa-inst"))?;
        let mut argument = std::ffi::OsString::from("VK_DRIVER_FILES=");
        argument.push(mesa.join(ICD));
        spec.arg(argument);
    }
    if state.current.proton != BASE_PROTON {
        let proton_dir = proton(root, &state.current.proton)?;
        let local = checkout.join("local");
        let prefix = local.join(format!("prefix-{}", state.current.proton));
        if !prefix.exists() {
            copy_prefix(&local.join("prefix"), &prefix, log)?;
        }
        let mut argument = std::ffi::OsString::from("WINEPREFIX=");
        argument.push(&prefix);
        spec.arg(argument);
        spec.set_env("PROTON", proton_dir.into_os_string());
    }
    Ok(())
}

pub fn remember_combination(root: &Path) -> Result<()> {
    let mut state = load(root)?;
    let _ = BASE_XMEM;
    state.functional = Some(state.current.clone());
    save(root, &state)
}

pub fn selected_radv(root: &Path) -> Result<Option<String>> {
    Ok(load(root)?.current.radv)
}

#[cfg(test)]
mod tests {
    use super::super::contract::{Game, XmemConfig, build_base_spec_with};
    use super::*;

    fn temporary(name: &str) -> PathBuf {
        let path = std::env::temp_dir().join(format!(
            "sen614-xmem-graphics-{}-{name}",
            std::process::id()
        ));
        let _ = fs::remove_dir_all(&path);
        fs::create_dir_all(&path).unwrap();
        path
    }

    #[test]
    fn default_state_does_not_change_base_launch_spec() {
        let root = temporary("default");
        let checkout = root.join("versions/abc");
        let game = Game {
            directory: "/tmp/game".into(),
            title_id: 1,
        };
        let mut spec = build_base_spec_with(
            &root,
            &checkout,
            &game,
            &XmemConfig::default(),
            RunMode::Play,
            1,
            false,
        )
        .unwrap();
        let before = spec.clone();
        let log = root.join("graphics.log");
        apply_xmem_command(&root, &checkout, &mut spec, RunMode::Play, &log).unwrap();
        assert_eq!(spec, before);
        fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn saved_radv_state_adds_verified_driver_argument() {
        let root = temporary("radv");
        let checkout = root.join("versions/abc");
        fs::create_dir_all(&checkout).unwrap();
        let staging = root.join("graphics-runtime/radv-staging");
        fs::create_dir_all(root.join("graphics-runtime/radv")).unwrap();
        fs::create_dir_all(staging.join("share/vulkan/icd.d")).unwrap();
        fs::create_dir_all(staging.join("lib64")).unwrap();
        fs::write(staging.join(ICD), "{}").unwrap();
        fs::write(staging.join(RADV_LIB), b"radv").unwrap();
        let hash =
            processes::output(host::command("/usr/bin/sha256sum").arg(staging.join(RADV_LIB)))
                .unwrap()
                .split_whitespace()
                .next()
                .unwrap()
                .to_string();
        let mesa = root.join("graphics-runtime/radv").join(&hash);
        fs::rename(&staging, &mesa).unwrap();
        let mut state = State::default();
        state.current.radv = Some(hash);
        save(&root, &state).unwrap();

        let game = Game {
            directory: "/tmp/game".into(),
            title_id: 1,
        };
        let mut spec = build_base_spec_with(
            &root,
            &checkout,
            &game,
            &XmemConfig::default(),
            RunMode::Play,
            1,
            false,
        )
        .unwrap();
        apply_xmem_command(
            &root,
            &checkout,
            &mut spec,
            RunMode::Play,
            &root.join("log"),
        )
        .unwrap();
        let args: Vec<_> = spec
            .args
            .iter()
            .map(|arg| arg.to_string_lossy().into_owned())
            .collect();
        assert!(
            args.iter()
                .any(|arg| arg.starts_with("VK_DRIVER_FILES=") && arg.ends_with(ICD))
        );
        fs::remove_dir_all(&root).unwrap();
    }
}
