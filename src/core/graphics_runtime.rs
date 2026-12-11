use crate::{
    core::{releases, versions},
    error::{LauncherError, Result},
    models::updates::{hex, require},
    services::{
        downloads::{self, Digest},
        processes,
        signatures::{self, Temporary},
        storage::ConfigStore,
    },
};
use serde::{Deserialize, Serialize};
use std::{
    fs,
    path::{Path, PathBuf},
};

pub(crate) const BASE_PROTON: &str = "GE-Proton11-16-x86_64";
pub(crate) const BASE_XMEM: &str = "6d35379e9622b490ffcd1ff6b77da212c4554aa5";
const ICD: &str = "share/vulkan/icd.d/radeon_icd.x86_64.json";
const RADV_LIB: &str = "lib64/libvulkan_radeon.so";

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Port {
    Xmem,
    LarpCity,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Operation {
    AdoptRadv,
    RestoreRadv,
    UpdateProton,
    RestoreProton,
    FollowRadv,
    Remember,
    RestoreCombination,
}

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
struct Selection {
    // Xmem can use the Mesa supplied with its active checkout until the user pins a component.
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

#[derive(Default, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct State {
    current: Selection,
    previous_radv: Option<String>,
    previous_proton: Option<String>,
    functional: Option<Selection>,
    follow_radv: bool,
}

fn state_path(root: &Path, port: Port) -> PathBuf {
    root.join("graphics-runtime").join(match port {
        Port::Xmem => "xmem.toml",
        Port::LarpCity => "larpcity.toml",
    })
}

fn load(root: &Path, port: Port) -> Result<State> {
    match signatures::read_text(&state_path(root, port), 16384) {
        Ok(text) => Ok(toml::from_str(&text)?),
        Err(LauncherError::Io { source, .. }) if source.kind() == std::io::ErrorKind::NotFound => {
            Ok(State::default())
        }
        Err(error) => Err(error),
    }
}

fn save(root: &Path, port: Port, state: &State) -> Result<()> {
    ConfigStore::new(state_path(root, port)).write_text(&toml::to_string(state)?)
}

fn bundled(root: &Path) -> Result<PathBuf> {
    let checkout = versions::checkout(root, &versions::load(root)?.current);
    Ok(checkout.join("deps/mesa-inst"))
}

fn validate_proton(path: &Path) -> Result<()> {
    for file in [
        "files/bin/wine",
        "files/bin/wineserver",
        "files/lib/wine/vkd3d-proton/x86_64-windows/d3d12.dll",
        "files/lib/wine/vkd3d-proton/x86_64-windows/d3d12core.dll",
        "files/lib/wine/dxvk/x86_64-windows/dxgi.dll",
    ] {
        require(
            path.join(file).is_file(),
            &format!("Componente do GE-Proton ausente: {file}"),
        )?;
    }
    Ok(())
}

fn proton(root: &Path, name: &str) -> Result<PathBuf> {
    require(
        releases::label(name) && name.starts_with("GE-Proton"),
        "Versão GE-Proton inválida",
    )?;
    let path = root.join("runtimes").join(name);
    validate_proton(&path)?;
    Ok(path)
}

fn radv(root: &Path, port: Port, selection: &Selection, bundled_mesa: &Path) -> Result<PathBuf> {
    let path = match &selection.radv {
        Some(hash) => {
            require(hex(hash, 64), "Identificador RADV inválido")?;
            let path = root.join("graphics-runtime/radv").join(hash);
            require(
                Digest::Sha256(hash.clone()).verify(&path.join(RADV_LIB))?,
                "Biblioteca RADV modificada ou corrompida",
            )?;
            path
        }
        None if port == Port::Xmem => bundled_mesa.into(),
        None => root.join("versions").join(BASE_XMEM).join("deps/mesa-inst"),
    };
    require(
        path.join(ICD).is_file() && path.join(RADV_LIB).is_file(),
        "RADV selecionado indisponível",
    )?;
    Ok(path)
}

fn snapshot(root: &Path, mesa: &Path, log: &Path) -> Result<String> {
    let hash = signatures::sha256(&mesa.join(RADV_LIB))?;
    let parent = root.join("graphics-runtime/radv");
    fs::create_dir_all(&parent).map_err(|e| LauncherError::io(&parent, e))?;
    let target = parent.join(&hash);
    if !target.exists() {
        let tmp = Temporary::new(&parent)?;
        let stage = tmp.0.join("mesa");
        processes::run(
            processes::command("/usr/bin/cp")
                .args(["-a", "--reflink=auto", "--"])
                .arg(mesa)
                .arg(&stage),
            log,
        )?;
        processes::run(
            processes::command("/usr/bin/python3").args(["-I", "-c",
                "import json,sys; from pathlib import Path; p=Path(sys.argv[1]); data=json.loads(p.read_text()); data['ICD']['library_path']=sys.argv[2]; p.write_text(json.dumps(data))"
            ]).arg(stage.join(ICD)).arg(target.join(RADV_LIB)),
            log,
        )?;
        require(
            Digest::Sha256(hash.clone()).verify(&stage.join(RADV_LIB))?,
            "A cópia do RADV diverge da origem",
        )?;
        fs::rename(&stage, &target).map_err(|e| LauncherError::io(&target, e))?;
    }
    Ok(hash)
}

fn probe_radv(mesa: &Path) -> Result<()> {
    let output = processes::output(
        processes::command("/usr/bin/timeout")
            .args(["20", "/usr/bin/vulkaninfo", "--summary"])
            .env("VK_DRIVER_FILES", mesa.join(ICD)),
    )?;
    require(
        output.lines().any(|line| {
            let line = line.trim();
            line.starts_with("driverName") && line.contains("radv")
        }),
        "O Vulkan não detectou um dispositivo RADV com esse driver",
    )
}

fn pin(
    root: &Path,
    port: Port,
    selection: &Selection,
    bundled_mesa: &Path,
    log: &Path,
) -> Result<Selection> {
    let mut pinned = selection.clone();
    if pinned.radv.is_none() {
        pinned.radv = Some(snapshot(
            root,
            &radv(root, port, selection, bundled_mesa)?,
            log,
        )?);
    }
    Ok(pinned)
}

fn adopt(
    root: &Path,
    port: Port,
    state: &mut State,
    xmem_mesa: &Path,
    source: &Path,
    log: &Path,
) -> Result<bool> {
    let current = pin(root, port, &state.current, xmem_mesa, log)?;
    let candidate = snapshot(root, source, log)?;
    if current.radv.as_deref() == Some(&candidate) {
        return Ok(false);
    }
    probe_radv(&root.join("graphics-runtime/radv").join(&candidate))?;
    proton(root, &current.proton)?;
    if state.functional.is_none() {
        state.functional = Some(current.clone());
    }
    state.previous_radv.clone_from(&current.radv);
    state.current.radv = Some(candidate);
    Ok(true)
}

pub(crate) fn run(
    root: &Path,
    port: Port,
    op: Operation,
    confirm: impl FnOnce(&str, &str) -> Result<bool>,
    progress: impl Fn(&str),
) -> Result<String> {
    let _lock = versions::lock(root)?;
    require(
        !super::reference::selected(root),
        "O gerenciamento gráfico requer a instalação gerenciada do Xmem",
    )?;
    if port == Port::LarpCity {
        require(
            super::larpcity::installed(root),
            "Instale o LarpCity antes de configurar o runtime",
        )?;
    }
    let xmem = bundled(root)?;
    let mut state = load(root, port)?;
    let log = root.join("logs/graphics-runtime.log");
    let message = match op {
        Operation::AdoptRadv => {
            let source = if port == Port::Xmem {
                xmem.clone()
            } else {
                radv(root, Port::Xmem, &load(root, Port::Xmem)?.current, &xmem)?
            };
            if !adopt(root, port, &mut state, &xmem, &source, &log)? {
                return Ok("O port já está usando esse RADV".into());
            }
            "RADV selecionado; GE-Proton preservado"
        }
        Operation::RestoreRadv => {
            let previous = match state.previous_radv.clone() {
                Some(previous) => previous,
                None if port == Port::Xmem => {
                    let installed = versions::load(root)?;
                    let previous = installed.previous.ok_or_else(|| {
                        LauncherError::Validation("Nenhum RADV anterior disponível".into())
                    })?;
                    let mesa = versions::checkout(root, &previous).join("deps/mesa-inst");
                    snapshot(root, &mesa, &log)?
                }
                None => {
                    return Err(LauncherError::Validation(
                        "Nenhum RADV anterior disponível".into(),
                    ));
                }
            };
            let current = pin(root, port, &state.current, &xmem, &log)?;
            let next = Selection {
                radv: Some(previous),
                proton: current.proton.clone(),
            };
            probe_radv(&radv(root, port, &next, &xmem)?)?;
            if state.functional.is_none() {
                state.functional = Some(current.clone());
            }
            state.previous_radv.clone_from(&current.radv);
            state.current = next;
            state.follow_radv = false;
            "RADV anterior restaurado; acompanhamento pausado"
        }
        Operation::UpdateProton => {
            progress("Consultando o GE-Proton oficial");
            let Some(asset) = releases::discover(
                root,
                "GloriousEggroll/proton-ge-custom",
                "/latest",
                "-x86_64.tar.gz",
            )?
            else {
                return Ok("Nenhum pacote GE-Proton x86-64 disponível".into());
            };
            let version = asset.name.strip_suffix(".tar.gz").unwrap();
            require(
                version == format!("{}-x86_64", asset.tag)
                    && asset
                        .tag
                        .strip_prefix("GE-Proton11-")
                        .and_then(|m| m.parse::<u32>().ok())
                        .is_some_and(|m| m >= 16),
                "GE-Proton fora da família validada pelo Sen614",
            )?;
            if state.current.proton == version {
                return Ok("GE-Proton já está atualizado para este port".into());
            }
            if !confirm(&state.current.proton, version)? {
                return Ok("Atualização cancelada".into());
            }
            let runtimes = root.join("runtimes");
            let space = rustix::fs::statvfs(&runtimes)
                .map_err(|e| LauncherError::io(&runtimes, e.into()))?;
            require(
                space.f_bavail.saturating_mul(space.f_frsize) >= 3 * 1024 * 1024 * 1024,
                "A atualização do GE-Proton requer pelo menos 3 GiB livres",
            )?;
            let target = runtimes.join(version);
            let archive = root.join("downloads").join(&asset.name);
            downloads::fetch(
                &asset.url,
                &archive,
                &Digest::Sha256(asset.digest.clone()),
                &log,
            )?;
            let marker = target.join(".sen614-archive-sha256");
            if target.exists() {
                require(
                    signatures::read_text(&marker, 128)?.trim() == asset.digest,
                    "O GE-Proton instalado tem uma origem diferente; os arquivos foram preservados",
                )?;
            } else {
                let stage = Temporary::new(&runtimes)?;
                processes::run(
                    processes::command("/usr/bin/python3")
                        .args([
                            "-I",
                            "-c",
                            r#"
import pathlib, sys, tarfile
with tarfile.open(sys.argv[1], "r:gz") as archive:
    entries = archive.getmembers()
    if len(entries) > 40000 or sum(item.size for item in entries) > 4 * 1024**3:
        raise ValueError("Pacote do GE-Proton excede os limites de instalação")
    for item in entries:
        path = pathlib.PurePosixPath(item.name)
        if not path.parts or path.parts[0] != sys.argv[3] or ".." in path.parts:
            raise ValueError("Estrutura inválida no pacote do GE-Proton")
    archive.extractall(sys.argv[2], filter="data")
"#,
                        ])
                        .arg(&archive)
                        .arg(&stage.0)
                        .arg(version),
                    &log,
                )?;
                let unpacked = stage.0.join(version);
                validate_proton(&unpacked)?;
                ConfigStore::new(unpacked.join(".sen614-archive-sha256"))
                    .write_text(&asset.digest)?;
                fs::rename(&unpacked, &target).map_err(|e| LauncherError::io(&target, e))?;
            }
            validate_proton(&target)?;
            if state.functional.is_none() {
                state.functional = Some(pin(root, port, &state.current, &xmem, &log)?);
            }
            state.previous_proton =
                Some(std::mem::replace(&mut state.current.proton, version.into()));
            "GE-Proton selecionado; RADV preservado"
        }
        Operation::RestoreProton => {
            let previous = state.previous_proton.take().ok_or_else(|| {
                LauncherError::Validation("Nenhum GE-Proton anterior disponível".into())
            })?;
            proton(root, &previous)?;
            radv(root, port, &state.current, &xmem)?;
            state.previous_proton = Some(std::mem::replace(&mut state.current.proton, previous));
            "GE-Proton anterior restaurado; RADV preservado"
        }
        Operation::FollowRadv => {
            require(
                port == Port::LarpCity,
                "O acompanhamento do RADV é exclusivo do LarpCity",
            )?;
            state.follow_radv = !state.follow_radv;
            if state.follow_radv {
                "LarpCity acompanhará o RADV do Xmem"
            } else {
                "LarpCity manterá o RADV atual"
            }
        }
        Operation::Remember => {
            state.functional = Some(pin(root, port, &state.current, &xmem, &log)?);
            "Combinação gráfica marcada como funcional"
        }
        Operation::RestoreCombination => {
            let functional = state.functional.clone().ok_or_else(|| {
                LauncherError::Validation("Nenhuma combinação funcional registrada".into())
            })?;
            probe_radv(&radv(root, port, &functional, &xmem)?)?;
            proton(root, &functional.proton)?;
            let current = pin(root, port, &state.current, &xmem, &log)?;
            if current.radv != functional.radv {
                state.previous_radv.clone_from(&current.radv);
            }
            if current.proton != functional.proton {
                state.previous_proton = Some(current.proton);
            }
            state.current = functional;
            state.follow_radv = false;
            "Última combinação gráfica funcional restaurada"
        }
    };
    save(root, port, &state)?;
    Ok(message.into())
}

pub(crate) fn validate_larp_runtime(root: &Path) -> Result<()> {
    let state = load(root, Port::LarpCity)?;
    proton(root, &state.current.proton)?;
    radv(root, Port::LarpCity, &state.current, Path::new(""))?;
    Ok(())
}

pub(crate) fn larp_runtime(
    root: &Path,
    report: impl Fn(&str),
) -> Result<(PathBuf, PathBuf, String)> {
    let mut state = load(root, Port::LarpCity)?;
    let baseline = root.join("versions").join(BASE_XMEM).join("deps/mesa-inst");
    if state.follow_radv {
        let attempt = (|| {
            let xmem = bundled(root)?;
            let source = radv(root, Port::Xmem, &load(root, Port::Xmem)?.current, &xmem)?;
            if adopt(
                root,
                Port::LarpCity,
                &mut state,
                &xmem,
                &source,
                &root.join("logs/graphics-runtime.log"),
            )? {
                save(root, Port::LarpCity, &state)?;
            }
            Ok::<_, LauncherError>(())
        })();
        if let Err(error) = attempt {
            report(&format!("RADV novo recusado; mantendo o anterior: {error}"));
            state = load(root, Port::LarpCity)?;
        }
    }
    let proton_dir = proton(root, &state.current.proton)?;
    let mesa = radv(root, Port::LarpCity, &state.current, &baseline)?;
    let prefix = if state.current.proton == BASE_PROTON {
        "prefix".into()
    } else {
        format!("prefix-{}", state.current.proton)
    };
    Ok((proton_dir, mesa, prefix))
}

pub(crate) fn xmem_command(
    root: &Path,
    checkout: &Path,
    command: &mut std::process::Command,
) -> Result<()> {
    let state = load(root, Port::Xmem)?;
    if state.current.radv.is_some() {
        let mesa = radv(
            root,
            Port::Xmem,
            &state.current,
            &checkout.join("deps/mesa-inst"),
        )?;
        let mut value = std::ffi::OsString::from("VK_DRIVER_FILES=");
        value.push(mesa.join(ICD));
        command.arg(value);
    }
    if state.current.proton != BASE_PROTON {
        let proton = proton(root, &state.current.proton)?;
        let local = checkout.join("local");
        let prefix = local.join(format!("prefix-{}", state.current.proton));
        if !prefix.exists() {
            let stage = Temporary::new(&local)?;
            let copied = stage.0.join("prefix");
            processes::run(
                processes::command("/usr/bin/cp")
                    .args(["-a", "--reflink=auto", "--"])
                    .arg(local.join("prefix"))
                    .arg(&copied),
                &root.join("logs/graphics-runtime.log"),
            )?;
            fs::rename(&copied, &prefix).map_err(|e| LauncherError::io(&prefix, e))?;
        }
        let mut value = std::ffi::OsString::from("WINEPREFIX=");
        value.push(prefix);
        command.arg(value).env("PROTON", proton);
    }
    Ok(())
}

pub(crate) fn follows(root: &Path) -> bool {
    load(root, Port::LarpCity).is_ok_and(|state| state.follow_radv)
}

pub(crate) fn active_proton(root: &Path, port: Port) -> String {
    load(root, port)
        .map(|state| state.current.proton)
        .unwrap_or_else(|_| BASE_PROTON.into())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn runtime_state_is_independent_by_port_and_component() {
        let temp = crate::test_support::temporary();
        let mut larp = State::default();
        larp.current.proton = "GE-Proton11-17-x86_64".into();
        larp.previous_proton = Some(BASE_PROTON.into());
        larp.current.radv = Some("a".repeat(64));
        larp.previous_radv = Some("b".repeat(64));
        larp.follow_radv = true;
        save(&temp.0, Port::LarpCity, &larp).unwrap();
        let xmem = load(&temp.0, Port::Xmem).unwrap();
        assert_eq!(xmem.current, Selection::default());
        assert!(!xmem.follow_radv);
        let restored = load(&temp.0, Port::LarpCity).unwrap();
        assert_eq!(restored.current, larp.current);
        assert_eq!(restored.previous_radv, larp.previous_radv);
        assert_eq!(restored.previous_proton, larp.previous_proton);
    }

    #[test]
    #[ignore = "Requires the installed Fedora GPU runtime and official GitHub releases"]
    fn installed_runtime_smoke() {
        use crate::core::installation::Installer;
        let live = PathBuf::from(std::env::var_os("SEN614_RUNTIME_FIXTURE").expect("fixture root"));
        let temp = crate::test_support::temporary();
        let root = &temp.0;
        Installer::new(root.to_owned())
            .unwrap()
            .claim_root()
            .unwrap();
        for file in ["version-state.toml", "config.toml"] {
            fs::copy(live.join(file), root.join(file)).unwrap();
        }
        for dir in ["runtimes", "logs", "ports/larpcity/versions"] {
            fs::create_dir_all(root.join(dir)).unwrap();
        }
        std::os::unix::fs::symlink(live.join("versions"), root.join("versions")).unwrap();
        std::os::unix::fs::symlink(
            live.join("runtimes").join(BASE_PROTON),
            root.join("runtimes").join(BASE_PROTON),
        )
        .unwrap();
        let release = "v1.3.1-linux-rc.4";
        std::os::unix::fs::symlink(
            live.join("ports/larpcity/versions").join(release),
            root.join("ports/larpcity/versions").join(release),
        )
        .unwrap();

        let confirm = |_: &str, _: &str| Ok(true);
        let report = |message: &str| println!("{message}");
        let invoke = |port, op| run(root, port, op, confirm, report).unwrap();
        for test_channel in [false, true] {
            let result =
                super::super::larpcity::update(root, test_channel, report, |_, _| Ok(false))
                    .unwrap();
            println!("Consulta ao canal Linux: {result}");
            assert_eq!(super::super::larpcity::active_version(root), release);
        }
        invoke(Port::LarpCity, Operation::Remember);
        let baseline = load(root, Port::LarpCity).unwrap().functional.unwrap();

        invoke(Port::Xmem, Operation::RestoreRadv);
        let xmem = load(root, Port::Xmem).unwrap().current;
        assert_ne!(xmem.radv, baseline.radv);
        invoke(Port::LarpCity, Operation::FollowRadv);
        larp_runtime(root, report).unwrap();
        let followed = load(root, Port::LarpCity).unwrap();
        assert_eq!(followed.current.radv, xmem.radv);
        assert_eq!(followed.current.proton, BASE_PROTON);
        invoke(Port::LarpCity, Operation::RestoreRadv);
        let restored = load(root, Port::LarpCity).unwrap();
        assert_eq!(restored.current, baseline);
        assert!(!restored.follow_radv);

        invoke(Port::LarpCity, Operation::UpdateProton);
        let updated = load(root, Port::LarpCity).unwrap();
        assert_ne!(updated.current.proton, BASE_PROTON);
        assert_eq!(updated.current.radv, baseline.radv);
        let path = proton(root, &updated.current.proton).unwrap();
        let wine = processes::output(
            processes::command(path.join("files/bin/wine"))
                .arg("--version")
                .env("LD_LIBRARY_PATH", path.join("files/lib/x86_64-linux-gnu")),
        )
        .unwrap();
        println!(
            "GE-Proton extraído: {} ({})",
            updated.current.proton,
            wine.trim()
        );
        let task = super::super::larpcity::start(root.to_owned());
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(100);
        let mut mounted = false;
        let mut rendered = false;
        while std::time::Instant::now() < deadline {
            match task
                .events
                .recv_timeout(std::time::Duration::from_millis(250))
            {
                Ok(crate::services::session::SessionEvent::Output(line)) => {
                    mounted |= line.contains("Jogo montado somente para leitura: ro");
                    rendered |= line.contains("times between presents");
                    if mounted && rendered {
                        break;
                    }
                }
                Err(std::sync::mpsc::RecvTimeoutError::Disconnected) => break,
                _ => {}
            }
        }
        task.cancel();
        let outcome = task.wait().unwrap();
        println!(
            "LarpCity com o GE-Proton novo: diretório somente leitura={mounted}, quadros={rendered}, log={}",
            outcome.log.display()
        );
        assert!(mounted && rendered);
        assert_eq!(load(root, Port::Xmem).unwrap().current, xmem);
        invoke(Port::LarpCity, Operation::RestoreProton);
        assert_eq!(load(root, Port::LarpCity).unwrap().current, baseline);
        invoke(Port::LarpCity, Operation::RestoreCombination);
        assert_eq!(load(root, Port::LarpCity).unwrap().current, baseline);
        assert_eq!(load(root, Port::Xmem).unwrap().current, xmem);
    }
}
