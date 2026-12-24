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
    services::{host, packages::DistroFamily, paths, processes, storage},
};
use serde::{Deserialize, Serialize};

use super::{
    artifacts,
    contract::{
        self, BASE_PROTON, EXE, Game, INITIAL_XMEM_COMMIT, InstalledVersion, LaunchSpec, RunMode,
        SETUP_STEPS, VersionState, XmemConfig, configure_run_conf, load_version_state,
        migrate_run_conf, save_version_state,
    },
    game, git, graphics, proton, saves, toolchains,
};

pub const FUSION_XMEM_MARKER: &str = "victory-xmem-launcher:1";

pub struct FusionDependencies;

impl DependencyProvider for FusionDependencies {
    fn dependencies(&self) -> PortDependencies {
        PortDependencies {
            packages: crate::packages::FUSION_PACKAGE_KEYS,
            tools: &[],
        }
    }

    fn package_extras(&self, family: DistroFamily) -> Option<&'static str> {
        Some(crate::packages::extra_catalog(family))
    }
}

pub fn dependency_plan() -> Result<InstallPlan> {
    dependencies::plan(&FusionDependencies)
}

fn ensure_dependencies(authorized: bool, progress: &dyn Fn(&str)) -> Result<()> {
    dependencies::ensure(&FusionDependencies, authorized, progress)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Source {
    Fusion,
    LegacyV1,
}

impl Source {
    pub fn label(self) -> &'static str {
        match self {
            Self::Fusion => "Instalação do Fusion",
            Self::LegacyV1 => "Instalação v1 adotada no lugar",
        }
    }
}

#[derive(Debug, Clone)]
pub struct StatusInfo {
    pub root: Option<PathBuf>,
    pub source: Option<Source>,
    pub active_commit: Option<String>,
    pub previous_commit: Option<String>,
    pub checkout: Option<PathBuf>,
    pub config_path: PathBuf,
}

impl StatusInfo {
    pub fn installed(&self) -> bool {
        self.root.is_some() && self.checkout.is_some()
    }
}

#[derive(Debug, Clone)]
pub struct LaunchOutcome {
    pub log: PathBuf,
    pub success: bool,
    pub code: Option<i32>,
}

pub fn port_dir() -> PathBuf {
    paths::data_root().join("ports/xmem")
}

pub fn config_path() -> PathBuf {
    port_dir().join("config.toml")
}

pub fn fusion_root() -> PathBuf {
    port_dir().join("root")
}

pub fn legacy_root() -> PathBuf {
    paths::home().join(".local/share/victory-xmem-launcher")
}

pub fn logs_dir() -> PathBuf {
    paths::data_root().join("logs/xmem")
}

fn valid_root(root: &Path) -> bool {
    let marker_ok = fs::read_to_string(root.join(".launcher-managed"))
        .is_ok_and(|marker| marker == FUSION_XMEM_MARKER);
    if !marker_ok {
        return false;
    }
    let Ok(state) = load_version_state(root) else {
        return false;
    };
    let checkout = contract::checkout(root, &state.current);
    checkout.join(EXE).is_file() && checkout.join("run.sh").is_file()
}

fn find_root() -> Option<(PathBuf, Source, VersionState)> {
    for (root, source) in [
        (fusion_root(), Source::Fusion),
        (legacy_root(), Source::LegacyV1),
    ] {
        if valid_root(&root)
            && let Ok(state) = load_version_state(&root)
        {
            return Some((root, source, state));
        }
    }
    None
}

pub fn status() -> Result<StatusInfo> {
    if let Some((root, source, state)) = find_root() {
        let checkout = contract::checkout(&root, &state.current);
        return Ok(StatusInfo {
            root: Some(root),
            source: Some(source),
            active_commit: Some(state.current.commit.clone()),
            previous_commit: state
                .previous
                .as_ref()
                .map(|version| version.commit.clone()),
            checkout: Some(checkout),
            config_path: config_path(),
        });
    }
    Ok(StatusInfo {
        root: None,
        source: None,
        active_commit: None,
        previous_commit: None,
        checkout: None,
        config_path: config_path(),
    })
}

pub fn load_config(status: &StatusInfo) -> Result<XmemConfig> {
    let legacy = if status.source == Some(Source::LegacyV1) {
        status.root.as_deref()
    } else {
        None
    };
    XmemConfig::load(&config_path(), legacy)
}

pub fn save_config(config: &XmemConfig) -> Result<()> {
    let mut port_config = config.clone();
    // The game directory is global (Fusion settings), never persisted per port.
    port_config.game_directory = None;
    port_config.save(&config_path())
}

pub fn set_console(profile: crate::ports::ConsoleProfile) -> Result<XmemConfig> {
    let status = status()?;
    let mut config = load_config(&status)?;
    config.set_console_profile(profile)?;
    save_config(&config)?;
    Ok(config)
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

fn require_idle() -> Result<()> {
    host::require_regular_user()?;
    let scopes = active_scopes()?;
    if !scopes.trim().is_empty() {
        return Err(LauncherError::Validation(
            "Uma sessão xmem está ativa; encerre-a antes de continuar".into(),
        ));
    }
    Ok(())
}

fn claim_root(root: &Path) -> Result<()> {
    if !root.is_absolute()
        || root == paths::home()
        || root
            .components()
            .any(|component| matches!(component, std::path::Component::ParentDir))
    {
        return Err(LauncherError::Validation(
            "Diretório de instalação do Xmem inválido".into(),
        ));
    }
    if let Ok(metadata) = root.symlink_metadata()
        && (!metadata.is_dir() || metadata.file_type().is_symlink())
    {
        return Err(LauncherError::Validation(format!(
            "Destino do Xmem não é um diretório regular: {}",
            root.display()
        )));
    }
    let marker = root.join(".launcher-managed");
    if root.exists()
        && fs::read_dir(root)
            .map(|mut entries| entries.next().is_some())
            .unwrap_or(true)
    {
        if marker.is_file()
            && fs::read_to_string(&marker).is_ok_and(|text| text == FUSION_XMEM_MARKER)
        {
            return Ok(());
        }
        return Err(LauncherError::Validation(
            "Destino do Xmem não está vazio e não pertence ao launcher".into(),
        ));
    }
    fs::create_dir_all(root).map_err(|error| LauncherError::io(root, error))?;
    storage::write_text(&marker, FUSION_XMEM_MARKER)
}

#[derive(Debug, Serialize, Deserialize)]
struct InstallationRecord {
    schema_version: u32,
    commit: String,
    stage: String,
    ready: bool,
}

fn record_installation(root: &Path, stage: &str, ready: bool) -> Result<()> {
    let record = InstallationRecord {
        schema_version: 1,
        commit: INITIAL_XMEM_COMMIT.into(),
        stage: stage.into(),
        ready,
    };
    storage::write_text(
        &root.join("installation.toml"),
        &toml::to_string_pretty(&record)?,
    )
}

fn prepare_checkout(
    root: &Path,
    checkout: &Path,
    log: &Path,
    progress: &dyn Fn(&str),
    before: &mut dyn FnMut(&str) -> Result<()>,
) -> Result<()> {
    let proton_dir = root.join("runtimes").join(BASE_PROTON);
    let cargo = root.join("toolchains/cargo");
    let rustup = root.join("toolchains/rustup");
    for path in [
        proton_dir.join("files/bin/wine"),
        proton_dir.join("files/bin/wineserver"),
        cargo.join("bin/cargo"),
        cargo.join("bin/rustup"),
    ] {
        if !path.is_file() {
            return Err(LauncherError::Validation(format!(
                "Componente ausente: {}",
                path.display()
            )));
        }
    }
    let private_path = format!("{}:/usr/bin:/bin", cargo.join("bin").display());
    for step in SETUP_STEPS {
        before(step)?;
        progress(&format!("Preparando Xmem: {step}"));
        let envs = vec![
            ("PROTON", proton_dir.display().to_string()),
            ("CARGO_HOME", cargo.display().to_string()),
            ("RUSTUP_HOME", rustup.display().to_string()),
            ("PATH", private_path.clone()),
        ];
        let mut command = host::env_command_in("/usr/bin/bash", &envs, checkout);
        command.arg(checkout.join("setup.sh")).arg(step);
        processes::run(&mut command, log)?;
    }
    before("win11")?;
    progress("Configurando prefixo Windows 11");
    let runtime = proton_dir.join("files/bin");
    let prefix = checkout.join("local/prefix");
    let libraries = proton_dir.join("files/lib/x86_64-linux-gnu");
    let wine_envs = vec![
        ("WINEPREFIX", prefix.display().to_string()),
        (
            "WINESERVER",
            runtime.join("wineserver").display().to_string(),
        ),
        ("LD_LIBRARY_PATH", libraries.display().to_string()),
    ];
    let mut wine = host::env_command_in(runtime.join("wine"), &wine_envs, checkout);
    wine.args(["winecfg", "-v", "win11"]);
    processes::run(&mut wine, log)?;
    let mut wineserver = host::env_command_in(runtime.join("wineserver"), &wine_envs, checkout);
    wineserver.arg("-w");
    processes::run(&mut wineserver, log)?;
    Ok(())
}

pub fn install(authorized: bool, progress: &dyn Fn(&str)) -> Result<String> {
    if let Some((_, source, _)) = find_root() {
        return Ok(match source {
            Source::Fusion => "Xmem já está instalado no Fusion.".into(),
            Source::LegacyV1 => {
                "Xmem v1 existente detectado e adotado no lugar; nenhum arquivo da instalação v1 foi movido.".into()
            }
        });
    }
    let report = crate::preflight::check_system()?;
    if report.status == crate::preflight::ReportStatus::Unsupported {
        return Err(LauncherError::Validation(format!(
            "Xmem não suportado neste sistema: {}",
            report.unsupported.join("; ")
        )));
    }
    require_idle()?;
    progress("Verificando dependências do Fusion");
    ensure_dependencies(authorized, progress)?;
    let root = fusion_root();
    claim_root(&root)?;
    let logs = root.join("logs");
    fs::create_dir_all(&logs).map_err(|error| LauncherError::io(&logs, error))?;
    let log = logs.join("installation.log");
    let _lock = processes::exclusive_lock(&root.join("install.lock"))?;
    record_installation(&root, "dependencies", false)?;
    record_installation(&root, "proton", false)?;
    let proton_dir = proton::ensure(&root, progress, &log)?;
    let _ = proton_dir;
    record_installation(&root, "source", false)?;
    progress("Obtendo commit aprovado do Xmem");
    let checkout = root.join("versions").join(INITIAL_XMEM_COMMIT);
    if let Some(parent) = checkout.parent() {
        fs::create_dir_all(parent).map_err(|error| LauncherError::io(parent, error))?;
    }
    git::prepare(&checkout, &log)?;
    record_installation(&root, "rust", false)?;
    progress("Preparando toolchains Rust do Xmem");
    toolchains::ensure(&root, progress, &log)?;
    record_installation(&root, "validation", false)?;
    prepare_checkout(&root, &checkout, &log, progress, &mut |stage| {
        record_installation(&root, stage, false)
    })?;
    artifacts::validate(&checkout)?;
    record_installation(&root, "complete", true)?;
    progress("Instalação do Xmem validada");
    Ok("Xmem instalado e validado. Selecione a pasta do jogo para jogar.".into())
}

fn installed_context() -> Result<(StatusInfo, VersionState, PathBuf)> {
    let status = status()?;
    let Some(root) = status.root.as_ref() else {
        return Err(LauncherError::Validation(
            "Instale ou adote o Xmem antes de continuar".into(),
        ));
    };
    let state = load_version_state(root)?;
    let checkout = contract::checkout(root, &state.current);
    Ok((status, state, checkout))
}

pub fn build_launch_spec(
    root: &Path,
    checkout: &Path,
    game: &Game,
    config: &XmemConfig,
    mode: RunMode,
    mangohud_available: bool,
    graphics_log: &Path,
) -> Result<LaunchSpec> {
    let base = contract::build_base_spec(root, checkout, game, config, mode, mangohud_available)?;
    let mut base = base;
    graphics::apply_xmem_command(root, checkout, &mut base, mode, graphics_log)?;
    Ok(contract::protect_game(&game.directory, base))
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

pub fn launch(mode: RunMode, progress: &dyn Fn(&str)) -> Result<LaunchOutcome> {
    let (status, state, checkout) = installed_context()?;
    let root = status
        .root
        .as_ref()
        .ok_or_else(|| LauncherError::Validation("Xmem não instalado".into()))?;
    require_idle()?;
    let _lock = processes::exclusive_lock(&root.join("install.lock"))?;
    git::validate_revision(&checkout, &state.current.commit)?;
    artifacts::validate(&checkout)?;
    let config = load_config(&status)?;
    let game_dir = crate::settings::game_directory()?.ok_or_else(|| {
        LauncherError::Validation(
            "Configure a pasta do jogo em Configurações antes de jogar.".into(),
        )
    })?;
    let game = game::validate(&game_dir)?;
    if let Some(save_dir) = &config.save_data_directory {
        saves::validate(save_dir, game.title_id)?;
    }
    let data = root.join("data");
    fs::create_dir_all(&data).map_err(|error| LauncherError::io(&data, error))?;
    configure_run_conf(&checkout, &game)?;

    let log_dir = logs_dir();
    fs::create_dir_all(&log_dir).map_err(|error| LauncherError::io(&log_dir, error))?;
    fs::set_permissions(&log_dir, fs::Permissions::from_mode(0o700))
        .map_err(|error| LauncherError::io(&log_dir, error))?;
    let timestamp = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs();
    let log_path = log_dir.join(format!(
        "{}-{}-{}.log",
        mode.name(),
        timestamp,
        std::process::id()
    ));
    let mut log_file = open_log(&log_path)?;
    let start = format!(
        "[sen614-fusion] start mode={} commit={} root={}\n",
        mode.name(),
        state.current.commit,
        root.display()
    );
    log_file
        .write_all(start.as_bytes())
        .map_err(|error| LauncherError::io(&log_path, error))?;
    let stderr_file = log_file
        .try_clone()
        .map_err(|error| LauncherError::io(&log_path, error))?;

    let mangohud = host::host_has_program("mangohud");
    let graphics_log = log_dir.join("graphics-runtime.log");
    let spec = build_launch_spec(
        root,
        &checkout,
        &game,
        &config,
        mode,
        mangohud,
        &graphics_log,
    )?;
    progress(&format!("Iniciando Xmem (modo {})", mode.name()));
    let mut command = spec.to_command(host::inside_flatpak());
    command
        .stdin(Stdio::null())
        .stdout(Stdio::from(log_file))
        .stderr(Stdio::from(stderr_file));
    let status = command.status().map_err(|error| {
        LauncherError::Validation(format!(
            "Falha ao iniciar o Xmem: {error} (log: {})",
            log_path.display()
        ))
    })?;
    let finish = format!(
        "[sen614-fusion] finish mode={} success={} code={:?}\n",
        mode.name(),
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
    let (status, mut state, _) = installed_context()?;
    let root = status.root.as_ref().unwrap();
    require_idle()?;
    let _lock = processes::exclusive_lock(&root.join("install.lock"))?;
    let previous = state
        .previous
        .clone()
        .ok_or_else(|| LauncherError::Validation("Nenhuma versão anterior disponível".into()))?;
    let previous_checkout = contract::checkout(root, &previous);
    progress("Validando a versão anterior do Xmem");
    git::validate_revision(&previous_checkout, &previous.commit)?;
    artifacts::validate(&previous_checkout)?;
    state.rollback()?;
    save_version_state(root, &state)?;
    Ok("Xmem restaurado para a versão anterior. Saves e configurações foram preservados.".into())
}

const PORT_ABANDONED: bool = true;

pub fn update_from_main(progress: &dyn Fn(&str)) -> Result<String> {
    if PORT_ABANDONED {
        return Err(LauncherError::Validation(
            "O Xmem foi abandonado e não recebe mais atualizações.".into(),
        ));
    }
    let (status, mut state, active) = installed_context()?;
    let root = status.root.as_ref().unwrap();
    require_idle()?;
    let _lock = processes::exclusive_lock(&root.join("install.lock"))?;
    git::validate_revision(&active, &state.current.commit)?;
    artifacts::validate(&active)?;
    progress("Consultando a branch main do Xmem");
    let candidate = git::ls_remote_main()?;
    if candidate == state.current.commit {
        return Ok("O Xmem já está na versão mais recente.".into());
    }
    if let Some(previous) = state
        .previous
        .clone()
        .filter(|version| version.commit == candidate)
    {
        let previous_checkout = contract::checkout(root, &previous);
        if git::validate_revision(&previous_checkout, &previous.commit).is_ok()
            && artifacts::validate(&previous_checkout).is_ok()
        {
            state.activate(previous)?;
            save_version_state(root, &state)?;
            return Ok("Versão anterior já preparada ativada.".into());
        }
    }
    let log = root.join("logs/update-port.log");
    let checkout = contract::checkout(
        root,
        &InstalledVersion {
            commit: candidate.clone(),
            sequence: 0,
            manifest_digest: None,
        },
    );
    progress("Obtendo e preparando o novo commit do Xmem");
    git::prepare_commit(&checkout, &candidate, &log)?;
    git::validate_revision(&checkout, &candidate)?;
    if active.join("run.conf").exists() {
        migrate_run_conf(&active, &checkout)?;
    }
    toolchains::ensure(root, progress, &log)?;
    prepare_checkout(root, &checkout, &log, progress, &mut |_| Ok(()))?;
    artifacts::validate(&checkout)?;
    let version = InstalledVersion {
        commit: candidate,
        sequence: 0,
        manifest_digest: None,
    };
    state.activate(version)?;
    save_version_state(root, &state)?;
    Ok("Xmem atualizado e validado; a versão anterior foi preservada para restauração.".into())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temporary(name: &str) -> PathBuf {
        let path =
            std::env::temp_dir().join(format!("sen614-xmem-install-{}-{name}", std::process::id()));
        let _ = fs::remove_dir_all(&path);
        path
    }

    #[test]
    fn update_is_blocked_because_xmem_is_abandoned() {
        let error = update_from_main(&|_| {}).unwrap_err().to_string();
        assert!(error.contains("abandonado"), "{error}");
    }

    #[test]
    fn claim_root_rejects_foreign_nonempty_directory_and_accepts_owned() {
        let root = temporary("claim");
        claim_root(&root).unwrap();
        assert_eq!(
            fs::read_to_string(root.join(".launcher-managed")).unwrap(),
            FUSION_XMEM_MARKER
        );
        claim_root(&root).unwrap();

        let foreign = temporary("foreign");
        fs::create_dir_all(&foreign).unwrap();
        fs::write(foreign.join("keep.txt"), "preserved").unwrap();
        assert!(claim_root(&foreign).is_err());
        assert_eq!(
            fs::read_to_string(foreign.join("keep.txt")).unwrap(),
            "preserved"
        );

        fs::remove_dir_all(&root).unwrap();
        fs::remove_dir_all(&foreign).unwrap();
    }
}
