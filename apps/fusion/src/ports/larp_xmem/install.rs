use std::{
    fs::{self, OpenOptions},
    io::Write,
    os::unix::fs::{OpenOptionsExt, PermissionsExt},
    path::{Path, PathBuf},
    process::Stdio,
    time::{SystemTime, UNIX_EPOCH},
};

use sen614_core::{
    dependencies::{self, DependencyProvider, InstallPlan, PortDependencies},
    error::{LauncherError, Result},
    services::{
        downloads::{self, Digest},
        host,
        packages::DistroFamily,
        paths, processes,
    },
};

use super::{
    super::xmem::{
        self,
        contract::{Game, LaunchSpec},
        install::LaunchOutcome,
        saves,
    },
    contract::{
        self, Configuration, EXE_SHA256, LaunchParams, State, ZIP_NAME, ZIP_SHA256, ZIP_URL,
        build_launch_spec,
    },
    runtime,
};

pub(crate) const EXTRACT: &str = r#"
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

pub const LARP_PACKAGE_KEYS: &[&str] = &[
    "base",
    "curl",
    "archive",
    "python",
    "vulkan",
    "radv_driver",
    "larpcity_runtime",
];

pub struct LarpDependencies;

impl DependencyProvider for LarpDependencies {
    fn dependencies(&self) -> PortDependencies {
        PortDependencies {
            packages: LARP_PACKAGE_KEYS,
            tools: &[],
        }
    }

    fn package_extras(&self, family: DistroFamily) -> Option<&'static str> {
        Some(crate::packages::extra_catalog(family))
    }
}

pub fn dependency_plan() -> Result<InstallPlan> {
    dependencies::plan(&LarpDependencies)
}

pub fn ensure_dependencies(authorized: bool, progress: &dyn Fn(&str)) -> Result<()> {
    dependencies::ensure(&LarpDependencies, authorized, progress)
}

#[derive(Debug, Clone)]
pub struct StatusInfo {
    pub xmem_root: Option<PathBuf>,
    pub larp_home: Option<PathBuf>,
    pub installed: bool,
    pub manual: bool,
    pub active_version: Option<String>,
    pub previous_version: Option<String>,
    pub package: Option<PathBuf>,
    pub source: Option<xmem::Source>,
}

impl StatusInfo {
    pub fn xmem_available(&self) -> bool {
        self.xmem_root.is_some()
    }
}

pub(crate) fn xmem_context() -> Result<Option<(PathBuf, xmem::Source)>> {
    let status = xmem::status()?;
    if let Some((root, source)) = status.root.zip(status.source) {
        return Ok(Some((root, source)));
    }
    Ok(Some((runtime::shared_root(), xmem::Source::Fusion)))
}

pub fn status() -> Result<StatusInfo> {
    let Some((xmem_root, source)) = xmem_context()? else {
        return Ok(StatusInfo {
            xmem_root: None,
            larp_home: None,
            installed: false,
            manual: false,
            active_version: None,
            previous_version: None,
            package: None,
            source: None,
        });
    };
    let larp_home = contract::home(&xmem_root);
    let config = contract::load_configuration(&xmem_root)?;
    if let Some(directory) = &config.directory
        && let Ok(package) = validate_manual(directory)
    {
        return Ok(StatusInfo {
            xmem_root: Some(xmem_root),
            larp_home: Some(larp_home),
            installed: true,
            manual: true,
            active_version: Some("manual".into()),
            previous_version: None,
            package: Some(package),
            source: Some(source),
        });
    }
    let state = contract::load_state(&xmem_root)?;
    let version_dir = contract::release_path(&xmem_root, &state.current)?;
    if validate_package(&version_dir, &state.current.executable_sha256).is_ok() {
        return Ok(StatusInfo {
            xmem_root: Some(xmem_root),
            larp_home: Some(larp_home),
            installed: true,
            manual: false,
            active_version: Some(state.current.tag.clone()),
            previous_version: state.previous.as_ref().map(|release| release.tag.clone()),
            package: Some(version_dir.join("Larp")),
            source: Some(source),
        });
    }
    Ok(StatusInfo {
        xmem_root: Some(xmem_root),
        larp_home: Some(larp_home),
        installed: false,
        manual: false,
        active_version: None,
        previous_version: state.previous.map(|release| release.tag),
        package: None,
        source: Some(source),
    })
}

pub(crate) fn validate_package(version_dir: &Path, digest: &str) -> Result<()> {
    let executable = version_dir.join("Larp/bin/larp.exe");
    if !executable.is_file() {
        return Err(LauncherError::Validation(
            "Executável do LarpCity ausente".into(),
        ));
    }
    if !Digest::Sha256(digest.to_string()).verify(&executable)? {
        return Err(LauncherError::Validation(
            "Executável do LarpCity com SHA-256 divergente".into(),
        ));
    }
    if !version_dir
        .join("Larp/bin/fsr/amd_fidelityfx_loader_dx12.dll")
        .is_file()
    {
        return Err(LauncherError::Validation(
            "Pacote Linux FULL do LarpCity sem o carregador FidelityFX".into(),
        ));
    }
    Ok(())
}

pub fn validate_manual(path: &Path) -> Result<PathBuf> {
    if path.as_os_str().is_empty() || path.to_str().is_none_or(|text| text.trim().is_empty()) {
        return Err(LauncherError::Validation(
            "Informe a pasta que contém o bin/larp.exe".into(),
        ));
    }
    let path = fs::canonicalize(path).map_err(|error| LauncherError::io(path, error))?;
    let package = if path.join("bin/larp.exe").is_file() {
        path
    } else {
        path.join("Larp")
    };
    if !package.join("bin/larp.exe").is_file() {
        return Err(LauncherError::Validation(
            "Selecione a pasta LarpCity que contém bin/larp.exe".into(),
        ));
    }
    let header_path = package.join("BUILD.txt");
    let header =
        fs::read_to_string(&header_path).map_err(|error| LauncherError::io(&header_path, error))?;
    if !header.to_lowercase().contains("linux") {
        return Err(LauncherError::Validation(
            "Selecione um pacote LarpCity para Linux/Proton".into(),
        ));
    }
    if !package
        .join("bin/fsr/amd_fidelityfx_loader_dx12.dll")
        .is_file()
    {
        return Err(LauncherError::Validation(
            "Selecione a instalação Linux FULL do LarpCity, incluindo bin/fsr".into(),
        ));
    }
    fs::canonicalize(&package).map_err(|error| LauncherError::io(package, error))
}

fn active_scopes() -> Result<String> {
    processes::output(host::command("/usr/bin/systemctl").args([
        "--user",
        "list-units",
        "--state=active",
        "--no-legend",
        "um-*.scope",
    ]))
}

pub(crate) fn require_idle() -> Result<()> {
    host::require_regular_user()?;
    if !active_scopes()?.trim().is_empty() {
        return Err(LauncherError::Validation(
            "Uma sessão xmem está ativa; encerre-a antes de continuar".into(),
        ));
    }
    Ok(())
}

fn pilot() -> Option<PathBuf> {
    std::env::current_exe()
        .ok()?
        .ancestors()
        .skip(1)
        .take(4)
        .map(|directory| directory.join("larpcity-rc4-piloto"))
        .find(|directory| {
            directory.join("executar.sh").is_file() && directory.join("Larp/bin/larp.exe").is_file()
        })
}

pub(crate) fn temporary_name(prefix: &str) -> String {
    format!(
        "{prefix}-{}-{}",
        std::process::id(),
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_nanos()
    )
}

pub(crate) fn extract_package(archive: &Path, staging: &Path, log: &Path) -> Result<()> {
    processes::run(
        host::command("/usr/bin/python3")
            .args(["-I", "-c", EXTRACT])
            .arg(archive)
            .arg(staging),
        log,
    )
}

pub(crate) fn sha256_file(path: &Path) -> Result<String> {
    let output = processes::output(host::command("/usr/bin/sha256sum").arg("--").arg(path))?;
    let digest = output
        .split_whitespace()
        .next()
        .unwrap_or_default()
        .to_string();
    if contract::valid_sha256(&digest) {
        Ok(digest)
    } else {
        Err(LauncherError::Validation(
            "Não foi possível calcular o SHA-256 do executável do larp-xmem".into(),
        ))
    }
}

fn log_dir(xmem_root: &Path) -> Result<PathBuf> {
    let directory = paths::data_root().join("logs/larp_xmem");
    fs::create_dir_all(&directory).map_err(|error| LauncherError::io(&directory, error))?;
    fs::set_permissions(&directory, fs::Permissions::from_mode(0o700))
        .map_err(|error| LauncherError::io(&directory, error))?;
    let _ = xmem_root;
    Ok(directory)
}

fn open_log(path: &Path) -> Result<fs::File> {
    let parent = path
        .parent()
        .ok_or_else(|| LauncherError::Validation("Caminho de log inválido".into()))?;
    fs::create_dir_all(parent).map_err(|error| LauncherError::io(parent, error))?;
    fs::set_permissions(parent, fs::Permissions::from_mode(0o700))
        .map_err(|error| LauncherError::io(parent, error))?;
    OpenOptions::new()
        .create(true)
        .append(true)
        .mode(0o600)
        .open(path)
        .map_err(|error| LauncherError::io(path, error))
}

pub fn install(authorized: bool, progress: &dyn Fn(&str)) -> Result<String> {
    let Some((xmem_root, source)) = xmem_context()? else {
        return Err(LauncherError::Validation(
            "Runtime do Fusion indisponível".into(),
        ));
    };
    let state = contract::load_state(&xmem_root)?;
    let target = contract::release_path(&xmem_root, &state.current)?;
    if target.exists() && runtime::validate_runtime(&xmem_root).is_ok() {
        validate_package(&target, &state.current.executable_sha256)?;
        return Ok(match source {
            xmem::Source::LegacyV1 => {
                "larp-xmem v1 existente detectado e adotado no lugar; nenhum arquivo da instalação v1 foi movido.".into()
            }
            xmem::Source::Fusion => "larp-xmem já está instalado no Fusion.".into(),
        });
    }
    if contract::load_configuration(&xmem_root)?
        .directory
        .is_some()
        && runtime::validate_runtime(&xmem_root).is_ok()
    {
        return Ok("larp-xmem manual já configurado.".into());
    }
    require_idle()?;
    ensure_dependencies(authorized, progress)?;
    fs::create_dir_all(&xmem_root).map_err(|error| LauncherError::io(&xmem_root, error))?;
    let _lock = processes::exclusive_lock(&xmem_root.join("install.lock"))?;
    let port = contract::home(&xmem_root);
    let versions = port.join("versions");
    let state_dir = port.join("state");
    let logs = state_dir.join("logs");
    for directory in [&logs, &versions] {
        fs::create_dir_all(directory).map_err(|error| LauncherError::io(directory, error))?;
    }
    let log = logs.join("install.log");
    let free = rustix::fs::statvfs(&versions).map_err(|error| {
        LauncherError::Validation(format!("Falha ao consultar espaço: {error}"))
    })?;
    if (free.f_bavail as u64).saturating_mul(free.f_frsize as u64) < 1024 * 1024 * 1024 {
        return Err(LauncherError::Validation(
            "A instalação do larp-xmem requer pelo menos 1 GiB livre".into(),
        ));
    }
    runtime::ensure_runtime(&xmem_root, progress, &log)?;
    progress("Verificando o pacote Linux FULL oficial do larp-xmem");
    let archive = port.join("downloads").join(ZIP_NAME);
    downloads::fetch(ZIP_URL, &archive, &Digest::Sha256(ZIP_SHA256.into()), &log)?;
    let staging = versions.join(temporary_name(".staging"));
    if staging.exists() {
        fs::remove_dir_all(&staging).map_err(|error| LauncherError::io(&staging, error))?;
    }
    fs::create_dir_all(&staging).map_err(|error| LauncherError::io(&staging, error))?;
    let result: Result<()> = (|| {
        extract_package(&archive, &staging, &log)?;
        validate_package(&staging, EXE_SHA256)?;
        let data = state_dir.join("data");
        if !data.exists()
            && let Some(pilot) = pilot()
        {
            let source = pilot.join("estado-xmem/data");
            if source.is_dir() {
                progress("Copiando os saves e ajustes existentes do piloto larp-xmem");
                let staged_data = staging.join("pilot-data");
                processes::run(
                    host::command("/usr/bin/cp")
                        .args(["-a", "--reflink=auto", "--"])
                        .arg(&source)
                        .arg(&staged_data),
                    &log,
                )?;
                fs::create_dir_all(&state_dir)
                    .map_err(|error| LauncherError::io(&state_dir, error))?;
                fs::rename(&staged_data, &data).map_err(|error| LauncherError::io(&data, error))?;
            }
        }
        if target.exists() {
            validate_package(&target, EXE_SHA256)?;
        } else {
            fs::rename(&staging, &target).map_err(|error| LauncherError::io(&target, error))?;
        }
        Ok(())
    })();
    if result.is_err() {
        let _ = fs::remove_dir_all(&staging);
    }
    result?;
    state_initialize_if_missing(&xmem_root, &state)?;
    progress("larp-xmem instalado e validado");
    Ok("larp-xmem RC.4 instalado. Use Jogar para iniciar.".into())
}

fn state_initialize_if_missing(xmem_root: &Path, state: &State) -> Result<()> {
    if !contract::state_path(xmem_root).exists() {
        contract::save_state(xmem_root, state)?;
    }
    Ok(())
}

fn canonical_or_raw(path: &Path) -> PathBuf {
    fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf())
}

fn check_separate(package: &Path, game: &Path) -> Result<()> {
    let package = canonical_or_raw(package);
    let game = canonical_or_raw(game);
    if package.starts_with(&game) || game.starts_with(&package) {
        return Err(LauncherError::Validation(
            "A instalação do larp-xmem precisa ficar separada dos arquivos do jogo".into(),
        ));
    }
    Ok(())
}

fn check_save_separate(save: &Path, game: &Path) -> Result<()> {
    let save = canonical_or_raw(save);
    let game = canonical_or_raw(game);
    if game.starts_with(&save) {
        return Err(LauncherError::Validation(
            "A pasta de saves não pode ser a pasta raiz do jogo nem conter os arquivos do jogo"
                .into(),
        ));
    }
    Ok(())
}

pub fn select_manual(path: &Path) -> Result<PathBuf> {
    let Some((xmem_root, _)) = xmem_context()? else {
        return Err(LauncherError::Validation(
            "Instale ou adote o Xmem antes de configurar o larp-xmem".into(),
        ));
    };
    require_idle()?;
    let _lock = processes::exclusive_lock(&xmem_root.join("install.lock"))?;
    let package = validate_manual(path)?;
    if let Some(game) = crate::settings::game_directory()?
        && game.exists()
    {
        check_separate(&package, &game)?;
    }
    let mut config = contract::load_configuration(&xmem_root)?;
    let managed = contract::package_path(&xmem_root, &contract::load_state(&xmem_root)?.current)?;
    config.directory = if canonical_or_raw(&managed) == package {
        None
    } else {
        Some(package.clone())
    };
    contract::save_configuration(&xmem_root, &config)?;
    Ok(package)
}

pub fn select_save(path: &Path) -> Result<PathBuf> {
    if path.as_os_str().is_empty() || path.to_str().is_none_or(|text| text.trim().is_empty()) {
        return Err(LauncherError::Validation(
            "Informe uma pasta de saves válida.".into(),
        ));
    }
    let Some((xmem_root, _)) = xmem_context()? else {
        return Err(LauncherError::Validation(
            "Instale ou adote o Xmem antes de configurar o larp-xmem".into(),
        ));
    };
    require_idle()?;
    let _lock = processes::exclusive_lock(&xmem_root.join("install.lock"))?;
    let game_dir = crate::settings::game_directory()?.ok_or_else(|| {
        LauncherError::Validation("Configure a pasta do jogo em Configurações primeiro.".into())
    })?;
    let game = crate::ports::xmem::game::validate(&game_dir)?;
    let save = saves::validate(path, game.title_id)?;
    check_save_separate(&save, &game.directory)?;
    let mut config = contract::load_configuration(&xmem_root)?;
    config.save_directory = Some(save.clone());
    contract::save_configuration(&xmem_root, &config)?;
    Ok(save)
}

pub fn clear_save() -> Result<Configuration> {
    let Some((xmem_root, _)) = xmem_context()? else {
        return Err(LauncherError::Validation(
            "Instale ou adote o Xmem antes de configurar o larp-xmem".into(),
        ));
    };
    let mut config = contract::load_configuration(&xmem_root)?;
    config.save_directory = None;
    contract::save_configuration(&xmem_root, &config)?;
    Ok(config)
}

pub fn set_console(profile: crate::ports::ConsoleProfile) -> Result<Configuration> {
    let Some((xmem_root, _)) = xmem_context()? else {
        return Err(LauncherError::Validation(
            "Instale ou adote o Xmem antes de configurar o larp-xmem".into(),
        ));
    };
    let mut config = contract::load_configuration(&xmem_root)?;
    config.console = profile;
    contract::save_configuration(&xmem_root, &config)?;
    Ok(config)
}

fn installed_package(xmem_root: &Path) -> Result<(PathBuf, String)> {
    let config = contract::load_configuration(xmem_root)?;
    if let Some(directory) = config.directory {
        let package = validate_manual(&directory)?;
        return Ok((package, "manual".into()));
    }
    let state = contract::load_state(xmem_root)?;
    let version_dir = contract::release_path(xmem_root, &state.current)?;
    validate_package(&version_dir, &state.current.executable_sha256)?;
    Ok((version_dir.join("Larp"), state.current.tag))
}

pub fn launch(progress: &dyn Fn(&str)) -> Result<LaunchOutcome> {
    let Some((xmem_root, _)) = xmem_context()? else {
        return Err(LauncherError::Validation(
            "Instale ou adote o Xmem antes de jogar o larp-xmem".into(),
        ));
    };
    require_idle()?;
    let _lock = processes::exclusive_lock(&xmem_root.join("install.lock"))?;
    let game_dir = crate::settings::game_directory()?.ok_or_else(|| {
        LauncherError::Validation(
            "Configure a pasta do jogo em Configurações antes de jogar.".into(),
        )
    })?;
    let game = crate::ports::xmem::game::validate(&game_dir)?;

    let pilot_fallback = if status()?.installed {
        None
    } else {
        let pilot = pilot().ok_or_else(|| {
            LauncherError::Validation("Instale o larp-xmem antes de jogar".into())
        })?;
        Some(pilot)
    };

    let (package, _version) = if let Some(pilot) = &pilot_fallback {
        (pilot.clone(), "pilot".into())
    } else {
        installed_package(&xmem_root)?
    };
    check_separate(&package, &game.directory)?;

    let larp_config = contract::load_configuration(&xmem_root)?;
    let save = if larp_config.save_directory.is_some() {
        let selected = contract::selected_save(&xmem_root)?;
        let validated = saves::validate(&selected, game.title_id)?;
        check_save_separate(&validated, &game.directory)?;
        validated
    } else {
        contract::selected_save(&xmem_root)?
    };

    let log_dir = log_dir(&xmem_root)?;
    runtime::ensure_runtime(&xmem_root, progress, &log_dir.join("install.log"))?;
    if !host::command("/usr/bin/test")
        .args(["-e", "/lib/ld-linux.so.2"])
        .status()
        .is_ok_and(|s| s.success())
        && !host::command("/usr/bin/test")
            .args(["-e", "/usr/lib/ld-linux.so.2"])
            .status()
            .is_ok_and(|s| s.success())
    {
        return Err(LauncherError::Validation(
            "Biblioteca 32-bit ausente (/lib/ld-linux.so.2, exigida pelo GE-Proton). Instale no terminal: sudo dnf install glibc.i686".into(),
        ));
    }
    let log_path = log_dir.join(format!(
        "play-{}-{}.log",
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_secs(),
        std::process::id()
    ));
    let mut log_file = open_log(&log_path)?;
    let start = format!(
        "[sen614-fusion] larp-xmem start package={} game={}\n",
        package.display(),
        game.directory.display()
    );
    log_file
        .write_all(start.as_bytes())
        .map_err(|error| LauncherError::io(&log_path, error))?;
    let stderr_file = log_file
        .try_clone()
        .map_err(|error| LauncherError::io(&log_path, error))?;

    let state_dir = contract::log_root(&xmem_root);
    fs::create_dir_all(&state_dir).map_err(|error| LauncherError::io(&state_dir, error))?;
    let spec = if let Some(pilot) = &pilot_fallback {
        LaunchSpec {
            program: "/usr/bin/systemd-inhibit".into(),
            args: vec![
                "--what=sleep:idle".into(),
                "--mode=block".into(),
                "--who=LarpCity RC.4".into(),
                "--why=Jogo em execução".into(),
                pilot.join("executar.sh").into_os_string(),
                "xmem".into(),
                xmem_root.as_os_str().to_os_string(),
            ],
            env: Vec::new(),
            env_remove: Vec::new(),
            cwd: contract::home(&xmem_root),
        }
    } else {
        let compiler = runtime::compiler(&xmem_root)?;
        let (proton_dir, mesa, prefix) = runtime::larp_runtime(&xmem_root)?;
        build_launch_spec(LaunchParams {
            xmem_root: &xmem_root,
            package: &package,
            state_dir: &state_dir,
            game_dir: &game.directory,
            compiler: &compiler,
            proton_dir: &proton_dir,
            mesa: &mesa,
            prefix: &prefix,
            save_dir: &save,
            console: larp_config.console,
        })
    };
    progress("Iniciando larp-xmem");
    let mut command = spec.to_command(host::inside_flatpak());
    command
        .stdin(Stdio::null())
        .stdout(Stdio::from(log_file))
        .stderr(Stdio::from(stderr_file));
    let status = command.status().map_err(|error| {
        LauncherError::Validation(format!(
            "Falha ao iniciar o larp-xmem: {error} (log: {})",
            log_path.display()
        ))
    })?;
    let finish = format!(
        "[sen614-fusion] larp-xmem finish success={} code={:?}\n",
        status.success(),
        status.code()
    );
    if let Ok(mut file) = OpenOptions::new().append(true).open(&log_path) {
        let _ = file.write_all(finish.as_bytes());
    }
    Ok(LaunchOutcome {
        log: log_path,
        success: status.success(),
        code: status.code(),
    })
}

pub fn rollback(progress: &dyn Fn(&str)) -> Result<String> {
    let Some((xmem_root, _)) = xmem_context()? else {
        return Err(LauncherError::Validation(
            "Instale ou adote o Xmem antes de restaurar o larp-xmem".into(),
        ));
    };
    require_idle()?;
    let _lock = processes::exclusive_lock(&xmem_root.join("install.lock"))?;
    if contract::load_configuration(&xmem_root)?
        .directory
        .is_some()
    {
        return Err(LauncherError::Validation(
            "A restauração de versões está disponível na instalação gerenciada do larp-xmem".into(),
        ));
    }
    let mut state = contract::load_state(&xmem_root)?;
    let previous = state.previous.take().ok_or_else(|| {
        LauncherError::Validation("Nenhuma versão anterior do larp-xmem disponível".into())
    })?;
    runtime::validate_runtime(&xmem_root)?;
    let previous_dir = contract::release_path(&xmem_root, &previous)?;
    progress("Validando a versão anterior do larp-xmem");
    validate_package(&previous_dir, &previous.executable_sha256)?;
    state.previous = Some(std::mem::replace(&mut state.current, previous));
    contract::save_state(&xmem_root, &state)?;
    Ok("Versão anterior do larp-xmem restaurada.".into())
}

pub fn active_version() -> Result<String> {
    let Some((xmem_root, _)) = xmem_context()? else {
        return Ok("xmem ausente".into());
    };
    if contract::load_configuration(&xmem_root)?
        .directory
        .is_some()
    {
        return Ok("manual".into());
    }
    Ok(contract::load_state(&xmem_root)?.current.tag)
}

pub fn build_launch_spec_for_test(
    xmem_root: &Path,
    package: &Path,
    state_dir: &Path,
    game: &Game,
    save: &Path,
) -> Result<LaunchSpec> {
    let compiler = runtime::compiler(xmem_root)?;
    let (proton_dir, mesa, prefix) = runtime::larp_runtime(xmem_root)?;
    let console = contract::load_configuration(xmem_root)?.console;
    Ok(build_launch_spec(LaunchParams {
        xmem_root,
        package,
        state_dir,
        game_dir: &game.directory,
        compiler: &compiler,
        proton_dir: &proton_dir,
        mesa: &mesa,
        prefix: &prefix,
        save_dir: save,
        console,
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temporary(name: &str) -> PathBuf {
        let path =
            std::env::temp_dir().join(format!("sen614-larp-install-{}-{name}", std::process::id()));
        let _ = fs::remove_dir_all(&path);
        fs::create_dir_all(&path).unwrap();
        path
    }

    #[test]
    fn manual_package_requires_linux_build_exe_and_fsr() {
        let root = temporary("manual");
        let package = root.join("Larp");
        fs::create_dir_all(package.join("bin/fsr")).unwrap();
        fs::write(package.join("bin/larp.exe"), b"exe").unwrap();
        fs::write(package.join("BUILD.txt"), "LarpCity Linux FULL").unwrap();
        fs::write(
            package.join("bin/fsr/amd_fidelityfx_loader_dx12.dll"),
            b"fsr",
        )
        .unwrap();
        assert_eq!(validate_manual(&root).unwrap(), package);
        fs::write(package.join("BUILD.txt"), "LarpCity Windows").unwrap();
        assert!(validate_manual(&root).is_err());
        fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn package_hash_mismatch_is_rejected() {
        let root = temporary("hash");
        let version = root.join("version");
        fs::create_dir_all(version.join("Larp/bin/fsr")).unwrap();
        fs::write(version.join("Larp/bin/larp.exe"), b"exe").unwrap();
        fs::write(
            version.join("Larp/bin/fsr/amd_fidelityfx_loader_dx12.dll"),
            b"fsr",
        )
        .unwrap();
        assert!(validate_package(&version, &"0".repeat(64)).is_err());
        let actual = processes::output(
            host::command("/usr/bin/sha256sum").arg(version.join("Larp/bin/larp.exe")),
        )
        .unwrap()
        .split_whitespace()
        .next()
        .unwrap()
        .to_string();
        validate_package(&version, &actual).unwrap();
        fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn custom_save_must_stay_separate_from_game() {
        assert!(check_separate(Path::new("/games/Larp"), Path::new("/games")).is_err());
        assert!(check_separate(Path::new("/home/a/Larp"), Path::new("/games")).is_ok());
    }

    #[test]
    fn empty_manual_and_save_paths_are_rejected_friendly() {
        let manual = validate_manual(Path::new("")).unwrap_err().to_string();
        assert!(manual.contains("Informe a pasta"), "{manual}");
        assert!(!manual.contains("No such file"));
        let save = select_save(Path::new("   ")).unwrap_err().to_string();
        assert!(save.contains("pasta de saves"), "{save}");
        assert!(!save.contains("No such file"));
    }
}
