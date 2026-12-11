use crate::{
    core::{releases, versions},
    error::{LauncherError, Result},
    models::updates::{hex, require},
    services::{
        dnf,
        downloads::{self, Digest},
        game, processes,
        session::{self, Session},
        signatures::{self, Temporary},
        storage::ConfigStore,
    },
};
use serde::{Deserialize, Serialize};
use std::{
    fs,
    path::{Path, PathBuf},
};

const PILOT: &str = "larpcity-rc4-piloto";
const VERSION: &str = "v1.3.1-linux-rc.4";
const COMMIT: &str = "8e011c6809c5e4c0c1b7277e6011064da3fc4e16";
const ZIP: &str = "larp-v1.3.1-linux-rc.4-linux-FULL.zip";
const URL: &str = "https://github.com/larpcity/larp/releases/download/v1.3.1-linux-rc.4/larp-v1.3.1-linux-rc.4-linux-FULL.zip";
const ZIP_SHA256: &str = "563c92d63fa9481085730c0edcd50ebd93394a82161132ee13f04791655cb1ef";
const EXE_SHA256: &str = "3e8358c7160e8b40ca5086005ff1aa78611019a81aaf75048d2b7f04107fe45f";
const SCRIPT: &str = include_str!("../../config/larpcity-launch.sh");
const EXTRACT: &str = r#"
import pathlib, stat, sys, zipfile

with zipfile.ZipFile(sys.argv[1]) as archive:
    entries = archive.infolist()
    if len(entries) > 4096 or sum(item.file_size for item in entries) > 512 * 1024**2:
        raise ValueError("Arquivo do LarpCity excede os limites de instalação")
    seen = set()
    for item in entries:
        path = pathlib.PurePosixPath(item.filename)
        kind = stat.S_IFMT(item.external_attr >> 16)
        if (not path.parts or path.parts[0] != "Larp" or ".." in path.parts
                or "\\" in item.filename or kind not in (0, stat.S_IFREG, stat.S_IFDIR)
                or path in seen):
            raise ValueError("Entrada inválida no pacote do LarpCity")
        seen.add(path)
    archive.extractall(sys.argv[2])
"#;

fn pilot() -> Option<PathBuf> {
    std::env::current_exe()
        .ok()?
        .ancestors()
        .skip(1)
        .take(4)
        .map(|directory| directory.join(PILOT))
        .find(|directory| {
            directory.join("executar.sh").is_file() && directory.join("Larp/bin/larp.exe").is_file()
        })
}

fn home(root: &Path) -> PathBuf {
    root.join("ports/larpcity")
}

#[derive(Default, Deserialize, Serialize)]
#[serde(default, deny_unknown_fields)]
pub struct Configuration {
    pub directory: Option<PathBuf>,
    pub save_directory: Option<PathBuf>,
}

pub fn configuration(root: &Path) -> Result<Configuration> {
    match signatures::read_text(&home(root).join("config.toml"), 16384) {
        Ok(text) => Ok(toml::from_str(&text)?),
        Err(LauncherError::Io { source, .. }) if source.kind() == std::io::ErrorKind::NotFound => {
            Ok(Configuration::default())
        }
        Err(error) => Err(error),
    }
}

pub fn validate_manual(path: &Path) -> Result<PathBuf> {
    let path = fs::canonicalize(path).map_err(|e| LauncherError::io(path, e))?;
    let package = if path.join("bin/larp.exe").is_file() {
        path
    } else {
        path.join("Larp")
    };
    require(
        package.join("bin/larp.exe").is_file(),
        "Selecione a pasta LarpCity que contém bin/larp.exe",
    )?;
    let header = signatures::read(&package.join("BUILD.txt"), 65536)?;
    require(
        String::from_utf8_lossy(&header)
            .to_lowercase()
            .contains("linux"),
        "Selecione um pacote LarpCity para Linux/Proton",
    )?;
    require(
        package
            .join("bin/fsr/amd_fidelityfx_loader_dx12.dll")
            .is_file(),
        "Selecione a instalação Linux FULL do LarpCity, incluindo bin/fsr",
    )?;
    fs::canonicalize(&package).map_err(|e| LauncherError::io(package, e))
}

pub fn select_manual(root: &Path, path: &Path) -> Result<PathBuf> {
    let _lock = versions::lock(root)?;
    let package = validate_manual(path)?;
    let config = ConfigStore::new(root.join("config.toml")).load()?;
    if let Some(game) = config.game_directory {
        let game = fs::canonicalize(&game).map_err(|e| LauncherError::io(&game, e))?;
        require(
            !package.starts_with(&game) && !game.starts_with(&package),
            "A instalação do LarpCity precisa ficar separada dos arquivos do jogo",
        )?;
    }
    let mut selected = configuration(root)?;
    let managed = release_path(root, &state(root)?.current)?.join("Larp");
    selected.directory = if fs::canonicalize(managed).is_ok_and(|path| path == package) {
        None
    } else {
        Some(package.clone())
    };
    ConfigStore::new(home(root).join("config.toml")).write_text(&toml::to_string(&selected)?)?;
    Ok(package)
}

pub fn select_save(root: &Path, path: &Path) -> Result<PathBuf> {
    let _lock = versions::lock(root)?;
    let config = ConfigStore::new(root.join("config.toml")).load()?;
    let directory = config
        .game_directory
        .as_deref()
        .ok_or_else(|| LauncherError::Validation("Selecione primeiro a pasta do jogo".into()))?;
    let game = game::validate(directory)?;
    let save = super::saves::validate(path, game.title_id)?;
    require(
        !save.starts_with(&game.directory) && !game.directory.starts_with(&save),
        "A pasta de save precisa ficar separada dos arquivos do jogo",
    )?;
    let mut selected = configuration(root)?;
    selected.save_directory = Some(save.clone());
    ConfigStore::new(home(root).join("config.toml")).write_text(&toml::to_string(&selected)?)?;
    Ok(save)
}

pub fn selected_directory(root: &Path) -> Result<PathBuf> {
    match configuration(root)?.directory {
        Some(path) => Ok(path),
        None => Ok(release_path(root, &state(root)?.current)?.join("Larp")),
    }
}

pub fn selected_save(root: &Path) -> Result<PathBuf> {
    Ok(configuration(root)?
        .save_directory
        .unwrap_or_else(|| home(root).join("state/data")))
}

#[derive(Clone, Deserialize, Serialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
struct Release {
    tag: String,
    executable_sha256: String,
}

impl Default for Release {
    fn default() -> Self {
        Self {
            tag: VERSION.into(),
            executable_sha256: EXE_SHA256.into(),
        }
    }
}

#[derive(Default, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct State {
    current: Release,
    previous: Option<Release>,
}

fn state(root: &Path) -> Result<State> {
    let file = home(root).join("versions.toml");
    match signatures::read_text(&file, 8192) {
        Ok(text) => Ok(toml::from_str(&text)?),
        Err(LauncherError::Io { source, .. }) if source.kind() == std::io::ErrorKind::NotFound => {
            Ok(State::default())
        }
        Err(error) => Err(error),
    }
}

fn save_state(root: &Path, state: &State) -> Result<()> {
    ConfigStore::new(home(root).join("versions.toml")).write_text(&toml::to_string(state)?)
}

fn release_path(root: &Path, release: &Release) -> Result<PathBuf> {
    require(
        releases::label(&release.tag) && hex(&release.executable_sha256, 64),
        "Registro de versão do LarpCity inválido",
    )?;
    Ok(home(root).join("versions").join(&release.tag))
}

pub fn installed(root: &Path) -> bool {
    if let Ok(Configuration {
        directory: Some(path),
        ..
    }) = configuration(root)
    {
        return path.join("bin/larp.exe").is_file();
    }
    state(root)
        .and_then(|state| release_path(root, &state.current))
        .is_ok_and(|path| path.join("Larp/bin/larp.exe").is_file())
}

pub fn can_play(root: &Path) -> bool {
    installed(root) || pilot().is_some()
}

pub fn log_root(root: &Path) -> Result<PathBuf> {
    if installed(root) {
        return Ok(home(root).join("state"));
    }
    pilot()
        .map(|p| p.join("estado-xmem"))
        .ok_or_else(|| LauncherError::Validation("Instale o LarpCity antes de jogar".into()))
}

fn compiler(root: &Path) -> Result<PathBuf> {
    let path = root
        .join("versions")
        .join(super::graphics_runtime::BASE_XMEM)
        .join("deps/d3dcompiler_47.dll");
    require(
        path.is_file(),
        "d3dcompiler_47 do runtime validado indisponível",
    )?;
    Ok(path)
}

fn validate_runtime(root: &Path) -> Result<()> {
    compiler(root)?;
    super::graphics_runtime::validate_larp_runtime(root)?;
    Ok(())
}

fn validate_package(path: &Path, digest: &str) -> Result<()> {
    let executable = path.join("Larp/bin/larp.exe");
    require(executable.is_file(), "Executável do LarpCity ausente")?;
    require(
        Digest::Sha256(digest.into()).verify(&executable)?,
        "Executável do LarpCity com SHA-256 divergente",
    )?;
    require(
        path.join("Larp/bin/fsr/amd_fidelityfx_loader_dx12.dll")
            .is_file(),
        "Pacote Linux FULL do LarpCity sem o carregador FidelityFX",
    )
}

pub fn install(root: &Path, authorize_packages: bool, progress: impl Fn(&str)) -> Result<String> {
    let _lock = versions::lock(root)?;
    crate::services::system::inspect()?;
    validate_runtime(root)?;
    let release = state(root)?.current;
    let target = release_path(root, &release)?;
    if target.exists() {
        validate_package(&target, &release.executable_sha256)?;
        return Ok("LarpCity já instalado".into());
    }
    require(
        release == Release::default(),
        "A versão ativa está ausente; restaure a anterior",
    )?;

    let port = home(root);
    let versions = port.join("versions");
    let state = port.join("state");
    let logs = state.join("logs");
    for dir in [&logs, &versions] {
        fs::create_dir_all(dir).map_err(|e| LauncherError::io(dir, e))?;
    }
    let log = logs.join("install.log");
    let space =
        rustix::fs::statvfs(&versions).map_err(|e| LauncherError::io(&versions, e.into()))?;
    require(
        space.f_bavail.saturating_mul(space.f_frsize) >= 1024 * 1024 * 1024,
        "A instalação do LarpCity requer pelo menos 1 GiB livre",
    )?;

    let missing = dnf::missing_from(dnf::LARPCITY_PACKAGES)?;
    if !missing.is_empty() {
        let list = missing.join(", ");
        if !authorize_packages {
            return Err(LauncherError::Validation(format!(
                "Pacotes necessários ao LarpCity: {list}. Autorize a instalação de pacotes ausentes."
            )));
        }
        progress(&format!(
            "Instalando pacotes necessários ao LarpCity: {list}"
        ));
        processes::run(&mut dnf::install_command(&missing, true)?, &log)?;
        require(
            dnf::missing_from(dnf::LARPCITY_PACKAGES)?.is_empty(),
            "Ainda existem pacotes ausentes para o LarpCity",
        )?;
    }

    progress("Verificando o pacote Linux FULL oficial do LarpCity");
    let archive = port.join("downloads").join(ZIP);
    downloads::fetch(URL, &archive, &Digest::Sha256(ZIP_SHA256.into()), &log)?;
    let staging = Temporary::new(&versions)?;
    processes::run(
        processes::command("/usr/bin/python3")
            .arg("-I")
            .arg("-c")
            .arg(EXTRACT)
            .arg(&archive)
            .arg(&staging.0),
        &log,
    )?;
    validate_package(&staging.0, EXE_SHA256)?;

    // Keep the pilot and its caches intact. Only import its data into a fresh
    // destination so an interrupted or repeated install cannot replace a save.
    let data = state.join("data");
    if !data.exists()
        && let Some(source) = pilot()
            .map(|p| p.join("estado-xmem/data"))
            .filter(|p| p.is_dir())
    {
        progress("Copiando os saves e ajustes existentes do piloto LarpCity");
        let import = Temporary::new(&state)?;
        let copied = import.0.join("data");
        processes::run(
            processes::command("/usr/bin/cp")
                .args(["-a", "--reflink=auto", "--"])
                .arg(source)
                .arg(&copied),
            &log,
        )?;
        fs::rename(&copied, &data).map_err(|e| LauncherError::io(&data, e))?;
    }

    fs::rename(&staging.0, &target).map_err(|e| LauncherError::io(&target, e))?;
    Ok("LarpCity RC.4 instalado. Use Jogar para iniciar.".into())
}

fn release_order(tag: &str) -> Option<(u32, u32, u32, u32)> {
    let tag = tag.strip_prefix('v')?;
    let (number, candidate) = tag.split_once('-').unwrap_or((tag, ""));
    let mut parts = number.split('.');
    let version = (
        parts.next()?.parse().ok()?,
        parts.next()?.parse().ok()?,
        parts.next()?.parse().ok()?,
        if candidate.is_empty() {
            u32::MAX
        } else {
            candidate.strip_prefix("linux-rc.")?.parse().ok()?
        },
    );
    parts.next().is_none().then_some(version)
}

pub fn update(
    root: &Path,
    test_channel: bool,
    progress: impl Fn(&str),
    confirm: impl FnOnce(&str, &str) -> Result<bool>,
) -> Result<String> {
    let _lock = versions::lock(root)?;
    require(
        configuration(root)?.directory.is_none(),
        "A instalação manual do LarpCity é atualizada na pasta escolhida; use uma instalação gerenciada para atualizar pelo Sen614",
    )?;

    let state = state(root)?;
    validate_package(
        &release_path(root, &state.current)?,
        &state.current.executable_sha256,
    )?;
    validate_runtime(root)?;
    progress("Consultando releases Linux do LarpCity");
    let route = if test_channel {
        "?per_page=30"
    } else {
        "/latest"
    };
    let Some(asset) = releases::discover(root, "larpcity/larp", route, "-linux-FULL.zip")? else {
        return Ok("Nenhum pacote Linux FULL no canal selecionado".into());
    };
    if state.current.tag == asset.tag {
        return Ok("O LarpCity já está na versão mais recente do canal".into());
    }
    require(
        asset.tag.starts_with("v1.3.") && asset.name.starts_with(&format!("larp-{}-", asset.tag)),
        "A versão do LarpCity está fora da família de runtime validada",
    )?;
    let candidate_order = release_order(&asset.tag).ok_or_else(|| {
        LauncherError::Validation(
            "A versão Linux oferecida tem um identificador desconhecido".into(),
        )
    })?;
    if release_order(&state.current.tag).is_some_and(|current| candidate_order <= current) {
        return Ok("O canal selecionado não oferece uma versão Linux mais nova".into());
    }
    if !confirm(&state.current.tag, &asset.tag)? {
        return Ok("Atualização cancelada".into());
    }

    let port = home(root);
    let versions = port.join("versions");
    let space =
        rustix::fs::statvfs(&versions).map_err(|e| LauncherError::io(&versions, e.into()))?;
    require(
        space.f_bavail.saturating_mul(space.f_frsize) >= 1024 * 1024 * 1024,
        "A atualização do LarpCity requer pelo menos 1 GiB livre",
    )?;

    let target = versions.join(&asset.tag);
    let log = port.join("state/logs/update.log");
    let archive = port.join("downloads").join(&asset.name);
    downloads::fetch(&asset.url, &archive, &Digest::Sha256(asset.digest), &log)?;
    let staging = Temporary::new(&versions)?;
    processes::run(
        processes::command("/usr/bin/python3")
            .args(["-I", "-c", EXTRACT])
            .arg(&archive)
            .arg(&staging.0),
        &log,
    )?;
    let digest = signatures::sha256(&staging.0.join("Larp/bin/larp.exe"))?;
    validate_package(&staging.0, &digest)?;
    if target.exists() {
        validate_package(&target, &digest)?;
    } else {
        fs::rename(&staging.0, &target).map_err(|e| LauncherError::io(&target, e))?;
    }
    let next = Release {
        tag: asset.tag,
        executable_sha256: digest,
    };
    // Carry a recovery copy of the previous saves without replacing live data.
    let data = selected_save(root)?;
    if data.is_dir() {
        let backups = port.join("save-backups");
        fs::create_dir_all(&backups).map_err(|e| LauncherError::io(&backups, e))?;
        let backup = backups.join(format!("{}-before-{}", state.current.tag, next.tag));
        if !backup.exists() {
            let staged = Temporary::new(&backups)?;
            let copy = staged.0.join("data");
            processes::run(
                processes::command("/usr/bin/cp")
                    .args(["-a", "--reflink=auto", "--"])
                    .arg(&data)
                    .arg(&copy),
                &log,
            )?;
            fs::rename(&copy, &backup).map_err(|e| LauncherError::io(&backup, e))?;
        }
    }
    activate(root, state, next)?;
    Ok("LarpCity atualizado; versão anterior preservada".into())
}

fn activate(root: &Path, mut state: State, candidate: Release) -> Result<()> {
    validate_package(
        &release_path(root, &candidate)?,
        &candidate.executable_sha256,
    )?;
    state.previous = Some(std::mem::replace(&mut state.current, candidate));
    save_state(root, &state)
}

pub fn rollback(root: &Path) -> Result<String> {
    let _lock = versions::lock(root)?;
    require(
        configuration(root)?.directory.is_none(),
        "A restauração de versões do Sen614 está disponível na instalação gerenciada do LarpCity",
    )?;

    let mut state = state(root)?;
    let previous = state.previous.take().ok_or_else(|| {
        LauncherError::Validation("Nenhuma versão anterior do LarpCity disponível".into())
    })?;
    validate_runtime(root)?;
    activate(root, state, previous)?;
    Ok("Versão anterior do LarpCity restaurada".into())
}

pub fn active_version(root: &Path) -> String {
    if configuration(root).is_ok_and(|config| config.directory.is_some()) {
        return "manual".into();
    }
    state(root)
        .map(|state| state.current.tag)
        .unwrap_or_else(|_| VERSION.into())
}

pub fn start(root: PathBuf) -> Session {
    Session::spawn(move |cancel, tx| {
        let _lock = versions::lock(&root)?;
        let config = ConfigStore::new(root.join("config.toml")).load()?;
        let directory = config
            .game_directory
            .as_deref()
            .ok_or_else(|| LauncherError::Validation("Selecione a pasta do jogo".into()))?;
        let game = game::validate(directory)?;
        let logs = log_root(&root)?.join("logs");
        fs::create_dir_all(&logs).map_err(|e| LauncherError::io(&logs, e))?;
        let mut command = processes::command("/usr/bin/systemd-inhibit");
        command.args([
            "--what=sleep:idle",
            "--mode=block",
            "--who=LarpCity RC.4",
            "--why=Jogo em execução",
            "/usr/bin/bash",
        ]);
        let mut identity = COMMIT.to_owned();
        if installed(&root) {
            let package = if let Some(path) = configuration(&root)?.directory {
                identity = format!("manual-{}", signatures::sha256(&path.join("bin/larp.exe"))?);
                validate_manual(&path)?
            } else {
                let release = state(&root)?.current;
                let version = release_path(&root, &release)?;
                if release.tag != VERSION {
                    identity.clone_from(&release.tag);
                }
                validate_package(&version, &release.executable_sha256)?;
                version.join("Larp")
            };
            require(
                !package.starts_with(&game.directory) && !game.directory.starts_with(&package),
                "A instalação do LarpCity precisa ficar separada dos arquivos do jogo",
            )?;
            let mut save = selected_save(&root)?;
            if configuration(&root)?.save_directory.is_some() {
                save = super::saves::validate(&save, game.title_id)?;
                require(
                    !save.starts_with(&game.directory) && !game.directory.starts_with(&save),
                    "A pasta de save precisa ficar separada dos arquivos do jogo",
                )?;
            }
            command
                .arg("-c")
                .arg(SCRIPT)
                .arg("sen614-larpcity")
                .arg(package)
                .arg(home(&root).join("state"))
                .arg(&game.directory)
                .arg(compiler(&root)?);
            let (proton, mesa, prefix) = super::graphics_runtime::larp_runtime(&root, |message| {
                let _ = tx.try_send(session::SessionEvent::Output(message.into()));
            })?;
            command.arg(proton).arg(mesa).arg(prefix).arg(save);
        } else if let Some(pilot) = pilot() {
            command
                .arg(pilot.join("executar.sh"))
                .arg("xmem")
                .arg(&root);
        } else {
            return Err(LauncherError::Validation(
                "Instale o LarpCity antes de jogar".into(),
            ));
        }
        session::supervise_version(
            command,
            "play",
            &logs.join("play.log"),
            &cancel,
            &tx,
            &identity,
        )
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn larp_configuration_uses_its_own_installation_and_save_paths() {
        let temp = crate::test_support::temporary();
        let root = &temp.0;
        let package = root.join("external/Larp");
        fs::create_dir_all(package.join("bin/fsr")).unwrap();
        fs::write(package.join("BUILD.txt"), "LarpCity Linux/Proton").unwrap();
        fs::write(package.join("bin/larp.exe"), "fixture").unwrap();
        fs::write(
            package.join("bin/fsr/amd_fidelityfx_loader_dx12.dll"),
            "fixture",
        )
        .unwrap();
        let save = root.join("external-data");
        let selected = Configuration {
            directory: Some(package.clone()),
            save_directory: Some(save.clone()),
        };
        let xmem_config = "Xmem configuration";
        fs::write(root.join("config.toml"), xmem_config).unwrap();
        ConfigStore::new(home(root).join("config.toml"))
            .write_text(&toml::to_string(&selected).unwrap())
            .unwrap();
        assert_eq!(validate_manual(&root.join("external")).unwrap(), package);
        assert_eq!(selected_directory(root).unwrap(), package);
        assert_eq!(selected_save(root).unwrap(), save);
        assert_eq!(
            fs::read_to_string(root.join("config.toml")).unwrap(),
            xmem_config
        );
        assert!(!SCRIPT.contains("Z:\\state\\data"));
        assert!(SCRIPT.contains("--bind \"$saves\" /saves"));
        assert!(SCRIPT.contains("Z:\\saves"));
    }

    #[test]
    fn manual_package_resolves_nested_symbolic_links_before_validation() {
        let temp = crate::test_support::temporary();
        let package = temp.0.join("real/Larp");
        fs::create_dir_all(package.join("bin/fsr")).unwrap();
        fs::write(package.join("BUILD.txt"), "Linux/Proton").unwrap();
        fs::write(package.join("bin/larp.exe"), "fixture").unwrap();
        fs::write(package.join("bin/fsr/amd_fidelityfx_loader_dx12.dll"), "fixture").unwrap();
        let selected = temp.0.join("selected");
        fs::create_dir(&selected).unwrap();
        std::os::unix::fs::symlink(&package, selected.join("Larp")).unwrap();
        assert_eq!(validate_manual(&selected).unwrap(), package);
    }

    #[test]
    fn invalid_release_preserves_pointer_and_roll_back_reuses_files() {
        let temp = crate::test_support::temporary();
        for tag in ["v1.3.1-linux-rc.4", "v1.3.1-linux-rc.5"] {
            let bin = home(&temp.0).join("versions").join(tag).join("Larp/bin");
            fs::create_dir_all(bin.join("fsr")).unwrap();
            fs::write(bin.join("larp.exe"), b"fixture").unwrap();
            fs::write(bin.join("fsr/amd_fidelityfx_loader_dx12.dll"), b"fixture").unwrap();
        }
        let mut first = Release::default();
        first.executable_sha256 = signatures::sha256(
            &release_path(&temp.0, &first)
                .unwrap()
                .join("Larp/bin/larp.exe"),
        )
        .unwrap();
        let mut second = first.clone();
        second.tag = "v1.3.1-linux-rc.5".into();
        save_state(
            &temp.0,
            &State {
                current: first.clone(),
                previous: None,
            },
        )
        .unwrap();
        let mut corrupt = second.clone();
        corrupt.executable_sha256 = "a".repeat(64);
        assert!(activate(&temp.0, state(&temp.0).unwrap(), corrupt).is_err());
        assert!(state(&temp.0).unwrap().current == first);
        activate(&temp.0, state(&temp.0).unwrap(), second.clone()).unwrap();
        let active = state(&temp.0).unwrap();
        assert!(active.current == second);
        let previous = active.previous.clone().unwrap();
        activate(&temp.0, active, previous).unwrap();
        assert!(state(&temp.0).unwrap().current == first);
    }

    #[test]
    fn channels_never_downgrade_the_active_linux_release() {
        assert!(release_order("v1.3.0") < release_order(VERSION));
        assert!(release_order(VERSION) < release_order("v1.3.1"));
        assert!(release_order(VERSION) < release_order("v1.3.1-linux-rc.5"));
        assert_eq!(release_order("v1.3.1-amd-rc.5"), None);
    }
}
