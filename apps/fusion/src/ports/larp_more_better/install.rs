use std::{
    fs,
    os::unix::fs::PermissionsExt,
    path::{Path, PathBuf},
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

use super::contract::{
    self, ASSET_NAME, ASSET_SHA256, ASSET_SIZE, ASSET_URL, BUILD_REL, Configuration, DISPLAY_NAME,
    EXE_REL, LAUNCHER_REL, LAUNCHER_SHA256, PACKAGE_ROOT, Release, VERSION, ZEN5_EXE_REL,
};
use crate::ports::{ConsoleProfile, larp_xmem as larp, xmem};

pub(crate) const EXTRACT: &str = r#"
import pathlib, stat, sys, zipfile

EXPECTED_ROOT = "LarpMoreBetter-0.8.1"
with zipfile.ZipFile(sys.argv[1]) as archive:
    entries = archive.infolist()
    if len(entries) > 4096 or sum(item.file_size for item in entries) > 1024 * 1024**2:
        raise ValueError("Arquivo do larp-more-better excede os limites de instalação")
    seen = set()
    for item in entries:
        path = pathlib.PurePosixPath(item.filename)
        kind = stat.S_IFMT(item.external_attr >> 16)
        if (not path.parts or path.parts[0] != EXPECTED_ROOT or ".." in path.parts
                or "\\" in item.filename or item.filename.startswith("/")
                or kind not in (0, stat.S_IFREG, stat.S_IFDIR) or path in seen):
            raise ValueError("Entrada inválida no pacote do larp-more-better")
        seen.add(path)
    archive.extractall(sys.argv[2])
"#;

pub const LMB_PACKAGE_KEYS: &[&str] = &[
    "base",
    "curl",
    "archive",
    "python",
    "vulkan",
    "radv_driver",
    "larpcity_runtime",
];

pub struct LmbDependencies;

impl DependencyProvider for LmbDependencies {
    fn dependencies(&self) -> PortDependencies {
        PortDependencies {
            packages: LMB_PACKAGE_KEYS,
            tools: &[],
        }
    }

    fn package_extras(&self, family: DistroFamily) -> Option<&'static str> {
        Some(crate::packages::extra_catalog(family))
    }
}

pub fn dependency_plan() -> Result<InstallPlan> {
    dependencies::plan(&LmbDependencies)
}

fn ensure_dependencies(authorized: bool, progress: &dyn Fn(&str)) -> Result<()> {
    dependencies::ensure(&LmbDependencies, authorized, progress)
}

#[derive(Debug, Clone)]
pub struct StatusInfo {
    pub xmem_root: Option<PathBuf>,
    pub port_home: Option<PathBuf>,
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

fn home() -> PathBuf {
    contract::home(&paths::data_root())
}

fn logs_dir() -> Result<PathBuf> {
    let directory = paths::data_root().join("logs").join(contract::PORT_ID);
    fs::create_dir_all(&directory).map_err(|error| LauncherError::io(&directory, error))?;
    fs::set_permissions(&directory, fs::Permissions::from_mode(0o700))
        .map_err(|error| LauncherError::io(&directory, error))?;
    Ok(directory)
}

fn sha256_file(path: &Path) -> Result<String> {
    let output = processes::output(host::command("/usr/bin/sha256sum").arg("--").arg(path))?;
    let digest = output
        .split_whitespace()
        .next()
        .unwrap_or_default()
        .to_string();
    if contract::valid_sha256(&digest) {
        Ok(digest.to_ascii_lowercase())
    } else {
        Err(LauncherError::Validation(
            "Não foi possível calcular o SHA-256 do arquivo do larp-more-better".into(),
        ))
    }
}

fn verify_hash(path: &Path, expected: &str) -> Result<()> {
    let actual = sha256_file(path)?;
    if !actual.eq_ignore_ascii_case(expected) {
        return Err(LauncherError::Validation(format!(
            "Arquivo do larp-more-better com SHA-256 divergente: {}",
            path.display()
        )));
    }
    Ok(())
}

/// Validates an extracted managed or manual v0.8.1 package without changing it.
pub fn validate_package(root: &Path, release: &Release) -> Result<()> {
    release.validate()?;
    if !root.is_dir() {
        return Err(LauncherError::Validation(
            "Pacote do larp-more-better não encontrado".into(),
        ));
    }
    for relative in contract::REQUIRED_FILES {
        let path = root.join(relative);
        let metadata =
            fs::symlink_metadata(&path).map_err(|error| LauncherError::io(path.clone(), error))?;
        if !metadata.file_type().is_file() {
            return Err(LauncherError::Validation(format!(
                "Arquivo obrigatório do larp-more-better ausente ou inválido: {relative}"
            )));
        }
    }
    if release.tag == VERSION {
        let build = fs::read_to_string(root.join(BUILD_REL))
            .map_err(|error| LauncherError::io(root.join(BUILD_REL), error))?;
        contract::validate_build_metadata(&build)?;
        let version_path = root.join(contract::VERSION_JSON_REL);
        let version_json: serde_json::Value = serde_json::from_str(
            &fs::read_to_string(&version_path)
                .map_err(|error| LauncherError::io(&version_path, error))?,
        )?;
        if version_json
            .get("version")
            .and_then(serde_json::Value::as_str)
            != Some("0.8.1")
            || version_json
                .get("compat_version")
                .and_then(serde_json::Value::as_str)
                != Some(VERSION)
        {
            return Err(LauncherError::Validation(
                "Versão interna do larp-more-better divergente".into(),
            ));
        }
    }
    verify_hash(&root.join(EXE_REL), &release.executable_sha256)?;
    if let Some(expected) = &release.znver5_sha256 {
        verify_hash(&root.join(ZEN5_EXE_REL), expected)?;
    }
    if release.tag == VERSION {
        verify_hash(&root.join(LAUNCHER_REL), LAUNCHER_SHA256)?;
    }
    Ok(())
}

pub fn validate_manual(path: &Path) -> Result<PathBuf> {
    if path.as_os_str().is_empty() || path.to_str().is_none_or(|text| text.trim().is_empty()) {
        return Err(LauncherError::Validation(
            "Informe a pasta que contém o larp-more-better (bin/larp.exe).".into(),
        ));
    }
    let path = fs::canonicalize(path).map_err(|error| LauncherError::io(path, error))?;
    let package = if path.join(EXE_REL).is_file() {
        path
    } else {
        let nested = path.join(PACKAGE_ROOT);
        if nested.join(EXE_REL).is_file() {
            nested
        } else {
            return Err(LauncherError::Validation(
                "Selecione a pasta extraída do larp-more-better que contém bin/larp.exe".into(),
            ));
        }
    };
    validate_package(&package, &Release::default()).map_err(|_| {
        LauncherError::Validation(format!(
            "Selecione uma instalação oficial do {DISPLAY_NAME} {VERSION} (arquivos e hashes validados)"
        ))
    })?;
    fs::canonicalize(&package).map_err(|error| LauncherError::io(package, error))
}

pub fn status() -> Result<StatusInfo> {
    let xmem_status = xmem::status()?;
    let xmem_root = xmem_status.root.clone();
    let source = xmem_status.source;
    if xmem_root.is_none() {
        return Ok(StatusInfo {
            xmem_root: None,
            port_home: None,
            installed: false,
            manual: false,
            active_version: None,
            previous_version: None,
            package: None,
            source: None,
        });
    }
    let home = home();
    let config = contract::load_configuration(&home)?;
    if let Some(directory) = &config.directory
        && let Ok(package) = validate_manual(directory)
    {
        return Ok(StatusInfo {
            xmem_root,
            port_home: Some(home),
            installed: true,
            manual: true,
            active_version: Some("manual".into()),
            previous_version: None,
            package: Some(package),
            source,
        });
    }
    let state = contract::load_state(&home)?;
    let package = contract::package_path(&home, &state.current)?;
    if validate_package(&package, &state.current).is_ok() {
        return Ok(StatusInfo {
            xmem_root,
            port_home: Some(home),
            installed: true,
            manual: false,
            active_version: Some(state.current.tag.clone()),
            previous_version: state.previous.as_ref().map(|release| release.tag.clone()),
            package: Some(package),
            source,
        });
    }
    Ok(StatusInfo {
        xmem_root,
        port_home: Some(home),
        installed: false,
        manual: false,
        active_version: None,
        previous_version: state.previous.map(|release| release.tag),
        package: None,
        source,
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

pub fn install(authorized: bool, progress: &dyn Fn(&str)) -> Result<String> {
    let Some((xmem_root, _source)) = larp::install::xmem_context()? else {
        return Err(LauncherError::Validation(
            "Instale ou adote o Xmem antes de instalar o larp-more-better".into(),
        ));
    };
    larp::runtime::validate_runtime(&xmem_root)?;
    let home = home();
    let config = contract::load_configuration(&home)?;
    if config.directory.is_some() {
        return Ok("larp-more-better manual já configurado.".into());
    }
    let state = contract::load_state(&home)?;
    let target_version = contract::release_path(&home, &state.current)?;
    let target_package = contract::package_path(&home, &state.current)?;
    if target_package.exists() {
        validate_package(&target_package, &state.current)?;
        return Ok("larp-more-better já está instalado no Fusion.".into());
    }
    if target_version.exists() {
        return Err(LauncherError::Validation(
            "Instalação anterior do larp-more-better incompleta; remova a versão com problema antes de reinstalar"
                .into(),
        ));
    }
    larp::install::require_idle()?;
    ensure_dependencies(authorized, progress)?;
    let versions = home.join("versions");
    for directory in [&home, &versions] {
        fs::create_dir_all(directory).map_err(|error| LauncherError::io(directory, error))?;
        fs::set_permissions(directory, fs::Permissions::from_mode(0o700))
            .map_err(|error| LauncherError::io(directory, error))?;
    }
    let _lock = processes::exclusive_lock(&home.join("install.lock"))?;
    let free = rustix::fs::statvfs(&versions).map_err(|error| {
        LauncherError::Validation(format!("Falha ao consultar espaço: {error}"))
    })?;
    if (free.f_bavail as u64).saturating_mul(free.f_frsize as u64) < 2 * 1024 * 1024 * 1024 {
        return Err(LauncherError::Validation(
            "A instalação do larp-more-better requer pelo menos 2 GiB livre".into(),
        ));
    }
    let logs = logs_dir()?;
    let install_log = logs.join("install.log");
    let downloads = home.join("downloads");
    fs::create_dir_all(&downloads).map_err(|error| LauncherError::io(&downloads, error))?;
    let archive = downloads.join(ASSET_NAME);
    progress("Baixando o pacote oficial do larp-more-better v0.8.1");
    downloads::fetch(
        ASSET_URL,
        &archive,
        &Digest::Sha256(ASSET_SHA256.into()),
        &install_log,
    )?;
    let archive_size = fs::metadata(&archive)
        .map_err(|error| LauncherError::io(&archive, error))?
        .len();
    if archive_size != ASSET_SIZE {
        return Err(LauncherError::Validation(
            "Tamanho do pacote do larp-more-better divergente".into(),
        ));
    }
    let staging = versions.join(temporary_name(".staging"));
    if staging.exists() {
        fs::remove_dir_all(&staging).map_err(|error| LauncherError::io(&staging, error))?;
    }
    fs::create_dir_all(&staging).map_err(|error| LauncherError::io(&staging, error))?;
    let result: Result<()> = (|| {
        progress("Extraindo e validando o larp-more-better");
        extract_package(&archive, &staging, &install_log)?;
        validate_package(&staging.join(PACKAGE_ROOT), &state.current)?;
        fs::rename(&staging, &target_version)
            .map_err(|error| LauncherError::io(&target_version, error))?;
        Ok(())
    })();
    if result.is_err() {
        let _ = fs::remove_dir_all(&staging);
    }
    result?;
    if !contract::state_path(&home).exists() {
        state.validate()?;
        contract::save_state(&home, &state)?;
    }
    progress("larp-more-better instalado e validado");
    Ok("larp-more-better v0.8.1 instalado. Use Jogar para iniciar.".into())
}

fn canonical_or_raw(path: &Path) -> PathBuf {
    fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf())
}

fn check_separate(package: &Path, game: &Path) -> Result<()> {
    let package = canonical_or_raw(package);
    let game = canonical_or_raw(game);
    if package.starts_with(&game) || game.starts_with(&package) {
        return Err(LauncherError::Validation(
            "A instalação do larp-more-better precisa ficar separada dos arquivos do jogo".into(),
        ));
    }
    Ok(())
}

fn check_save_separate(save: &Path, game: &Path) -> Result<()> {
    let save = canonical_or_raw(save);
    let game = canonical_or_raw(game);
    if save.starts_with(&game) || game.starts_with(&save) {
        return Err(LauncherError::Validation(
            "A pasta de saves do larp-more-better precisa ficar separada dos arquivos do jogo"
                .into(),
        ));
    }
    Ok(())
}

pub fn select_manual(path: &Path) -> Result<PathBuf> {
    if path.as_os_str().is_empty() || path.to_str().is_none_or(|text| text.trim().is_empty()) {
        return Err(LauncherError::Validation(
            "Informe a pasta que contém o larp-more-better (bin/larp.exe).".into(),
        ));
    }
    let home = home();
    fs::create_dir_all(&home).map_err(|error| LauncherError::io(&home, error))?;
    let _lock = processes::exclusive_lock(&home.join("install.lock"))?;
    let package = validate_manual(path)?;
    if let Some(game) = crate::settings::game_directory()?
        && game.exists()
    {
        check_separate(&package, &game)?;
    }
    let mut config = contract::load_configuration(&home)?;
    let state = contract::load_state(&home)?;
    let managed = contract::package_path(&home, &state.current)?;
    config.directory = if canonical_or_raw(&managed) == package {
        None
    } else {
        Some(package.clone())
    };
    contract::save_configuration(&home, &config)?;
    Ok(package)
}

pub fn select_save(path: &Path) -> Result<PathBuf> {
    if path.as_os_str().is_empty() || path.to_str().is_none_or(|text| text.trim().is_empty()) {
        return Err(LauncherError::Validation(
            "Informe uma pasta de saves válida.".into(),
        ));
    }
    let home = home();
    fs::create_dir_all(&home).map_err(|error| LauncherError::io(&home, error))?;
    let _lock = processes::exclusive_lock(&home.join("install.lock"))?;
    let game_dir = crate::settings::game_directory()?.ok_or_else(|| {
        LauncherError::Validation("Configure a pasta do jogo em Configurações primeiro.".into())
    })?;
    let game = xmem::game::validate(&game_dir)?;
    let save = xmem::saves::validate(path, game.title_id)?;
    check_save_separate(&save, &game.directory)?;
    let mut config = contract::load_configuration(&home)?;
    config.save_directory = Some(save.clone());
    contract::save_configuration(&home, &config)?;
    Ok(save)
}

pub fn clear_save() -> Result<Configuration> {
    let home = home();
    fs::create_dir_all(&home).map_err(|error| LauncherError::io(&home, error))?;
    let _lock = processes::exclusive_lock(&home.join("install.lock"))?;
    let mut config = contract::load_configuration(&home)?;
    config.save_directory = None;
    contract::save_configuration(&home, &config)?;
    Ok(config)
}

pub fn set_console(profile: ConsoleProfile) -> Result<Configuration> {
    let home = home();
    fs::create_dir_all(&home).map_err(|error| LauncherError::io(&home, error))?;
    let _lock = processes::exclusive_lock(&home.join("install.lock"))?;
    let mut config = contract::load_configuration(&home)?;
    config.console = profile;
    contract::save_configuration(&home, &config)?;
    Ok(config)
}

pub fn rollback(progress: &dyn Fn(&str)) -> Result<String> {
    larp::install::require_idle()?;
    let home = home();
    rollback_at(&home, progress)
}

fn rollback_at(home: &Path, progress: &dyn Fn(&str)) -> Result<String> {
    fs::create_dir_all(home).map_err(|error| LauncherError::io(home, error))?;
    let _lock = processes::exclusive_lock(&home.join("install.lock"))?;
    if contract::load_configuration(home)?.directory.is_some() {
        return Err(LauncherError::Validation(
            "A restauração de versões está disponível na instalação gerenciada do larp-more-better"
                .into(),
        ));
    }
    let mut state = contract::load_state(home)?;
    let previous = state.previous.take().ok_or_else(|| {
        LauncherError::Validation("Nenhuma versão anterior do larp-more-better disponível".into())
    })?;
    progress("Validando a versão anterior do larp-more-better");
    let previous_package = contract::package_path(home, &previous)?;
    validate_package(&previous_package, &previous)?;
    state.previous = Some(std::mem::replace(&mut state.current, previous));
    contract::save_state(home, &state)?;
    Ok("Versão anterior do larp-more-better restaurada.".into())
}

pub fn installed_package(home: &Path) -> Result<(PathBuf, String)> {
    let config = contract::load_configuration(home)?;
    if let Some(directory) = config.directory {
        let package = validate_manual(&directory)?;
        return Ok((package, "manual".into()));
    }
    let state = contract::load_state(home)?;
    let package = contract::package_path(home, &state.current)?;
    validate_package(&package, &state.current)?;
    Ok((package, state.current.tag))
}

pub fn dry_run_lines() -> Result<Vec<String>> {
    let Some((xmem_root, _source)) = larp::install::xmem_context()? else {
        return Err(LauncherError::Validation(
            "Instale ou adote o Xmem antes de jogar o larp-more-better".into(),
        ));
    };
    larp::runtime::validate_runtime(&xmem_root)?;
    let home = home();
    let status = status()?;
    if !status.installed {
        return Err(LauncherError::Validation(
            "Instale o larp-more-better antes de jogar".into(),
        ));
    }
    let (package, version) = installed_package(&home)?;
    let game_dir = crate::settings::game_directory()?.ok_or_else(|| {
        LauncherError::Validation(
            "Configure a pasta do jogo em Configurações antes de jogar.".into(),
        )
    })?;
    let game = xmem::game::validate(&game_dir)?;
    check_separate(&package, &game.directory)?;
    let config = contract::load_configuration(&home)?;
    let save_root = if let Some(selected) = &config.save_directory {
        let save = xmem::saves::validate(selected, game.title_id)?;
        check_save_separate(&save, &game.directory)?;
        save
    } else {
        home.join("state/data")
    };
    let (proton, mesa, _prefix) = larp::runtime::larp_runtime(&xmem_root)?;
    let compiler = larp::runtime::compiler(&xmem_root)?;
    let invocation = contract::engine_invocation(config.console, contract::CpuVariant::X86_64V3);
    let mut lines = vec![
        format!("package: {}", package.display()),
        format!("version: {version}"),
        format!("game: {}", game.directory.display()),
        format!("title_id: {:08X}", game.title_id),
        format!("save_root: {}", save_root.display()),
        format!("config: {}", home.join("state/lmb.toml").display()),
        format!(
            "progress: {}",
            home.join("state/logs/prewarm-progress.json").display()
        ),
        format!("host_proton: {}", proton.display()),
        format!("host_mesa: {}", mesa.display()),
        format!("host_compiler: {}", compiler.display()),
        format!("wine_prefix: {}", contract::WINE_PREFIX),
        wrapper_status_line(),
        format!("engine_cwd: {}", invocation.cwd),
        format!("engine_program: /port/{}", invocation.relative_exe),
    ];
    for arg in invocation.args {
        lines.push(format!("engine_arg: {arg}"));
    }
    for (key, value) in invocation.env {
        lines.push(format!("engine_env: {key}={value}"));
    }
    lines.push("cpu_variant: automático via bin/larp.exe cpu-variant".into());
    Ok(lines)
}

fn wrapper_status_line() -> String {
    "wrapper: Fase C (bwrap/Proton ainda não implementado nesta fase)".into()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temporary(name: &str) -> PathBuf {
        let path =
            std::env::temp_dir().join(format!("sen614-lmb-install-{}-{name}", std::process::id()));
        let _ = fs::remove_dir_all(&path);
        fs::create_dir_all(&path).unwrap();
        path
    }

    fn fixture_package(root: &Path, exe: &[u8], zen: &[u8]) {
        for relative in contract::REQUIRED_FILES {
            let path = root.join(relative);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(&path, b"fixture").unwrap();
        }
        fs::write(root.join(contract::EXE_REL), exe).unwrap();
        fs::write(root.join(contract::ZEN5_EXE_REL), zen).unwrap();
    }

    fn fixture_release(root: &Path) -> Release {
        Release {
            tag: "vtest".into(),
            executable_sha256: sha256_file(&root.join(contract::EXE_REL)).unwrap(),
            znver5_sha256: Some(sha256_file(&root.join(contract::ZEN5_EXE_REL)).unwrap()),
        }
    }

    #[test]
    fn package_validation_requires_hashes_files_and_regular_files() {
        let root = temporary("package");
        let package = root.join(PACKAGE_ROOT);
        fixture_package(&package, b"exe", b"zen");
        let release = fixture_release(&package);
        release.validate().unwrap();
        validate_package(&package, &release).unwrap();

        fs::write(package.join(contract::EXE_REL), b"tampered").unwrap();
        assert!(validate_package(&package, &release).is_err());
        fs::remove_file(package.join(contract::LICENSE_REL)).unwrap();
        assert!(validate_package(&package, &release).is_err());
        fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn manual_selection_rejects_empty_and_missing_paths_friendly() {
        let manual = validate_manual(Path::new("")).unwrap_err().to_string();
        assert!(manual.contains("Informe a pasta"), "{manual}");
        assert!(!manual.contains("No such file"));

        let root = temporary("manual");
        let error = validate_manual(&root).unwrap_err().to_string();
        assert!(error.contains("contém bin/larp.exe"), "{error}");
        fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn extraction_rejects_traversal_symlinks_and_extra_roots() {
        let root = temporary("extract");
        let archive = root.join("bad.zip");
        let staging = root.join("staging");
        let log = root.join("extract.log");
        fs::create_dir_all(&staging).unwrap();
        let script = r#"
import stat, sys, zipfile
kind = sys.argv[1]
with zipfile.ZipFile(sys.argv[2], "w") as z:
    info = zipfile.ZipInfo("LarpMoreBetter-0.8.1/bin/ok")
    z.writestr(info, b"ok")
    if kind == "traversal":
        z.writestr("../evil", b"bad")
    elif kind == "symlink":
        link = zipfile.ZipInfo("LarpMoreBetter-0.8.1/bin/link")
        link.external_attr = (stat.S_IFLNK | 0o777) << 16
        z.writestr(link, "target")
    elif kind == "root":
        z.writestr("OtherRoot/bin/ok", b"bad")
"#;
        for kind in ["traversal", "symlink", "root"] {
            let _ = fs::remove_file(&archive);
            let status = std::process::Command::new("/usr/bin/python3")
                .args(["-I", "-c", script, kind])
                .arg(&archive)
                .status()
                .unwrap();
            assert!(status.success());
            let result = extract_package(&archive, &staging, &log);
            assert!(result.is_err(), "{kind}");
            assert!(!root.join("evil").exists());
        }
        // A safe package extracts with the expected root.
        let _ = fs::remove_file(&archive);
        let status = std::process::Command::new("/usr/bin/python3")
            .args(["-I", "-c", script, "safe"])
            .arg(&archive)
            .status()
            .unwrap();
        assert!(status.success());
        let safe_root = root.join("safe-staging");
        fs::create_dir_all(&safe_root).unwrap();
        extract_package(&archive, &safe_root, &log).unwrap();
        assert!(safe_root.join(PACKAGE_ROOT).join("bin/ok").is_file());
        fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn config_and_state_roundtrip_and_backup() {
        let home = temporary("config");
        let config = Configuration {
            directory: Some(PathBuf::from("/manual/LarpMoreBetter-0.8.1")),
            save_directory: Some(PathBuf::from("/saves/lmb")),
            console: ConsoleProfile::SeriesS,
        };
        contract::save_configuration(&home, &config).unwrap();
        assert_eq!(contract::load_configuration(&home).unwrap(), config);
        let first = fs::read_to_string(contract::config_path(&home)).unwrap();
        contract::save_configuration(
            &home,
            &Configuration {
                console: ConsoleProfile::SeriesX,
                ..Configuration::default()
            },
        )
        .unwrap();
        let backup = fs::read_to_string(home.join("config.toml.launcher-backup")).unwrap();
        assert_eq!(backup, first);
        assert_eq!(
            contract::load_configuration(&home).unwrap().console,
            ConsoleProfile::SeriesX
        );

        let state = contract::State::default();
        contract::save_state(&home, &state).unwrap();
        let loaded = contract::load_state(&home).unwrap();
        assert_eq!(loaded.current, Release::default());
        assert_eq!(loaded.previous, None);
        fs::remove_dir_all(&home).unwrap();
    }

    #[test]
    fn custom_save_must_stay_separate_from_game() {
        assert!(check_save_separate(Path::new("/games/LMB"), Path::new("/games")).is_err());
        assert!(check_save_separate(Path::new("/home/a/LMB"), Path::new("/games")).is_ok());
        assert!(check_separate(Path::new("/games/LMB"), Path::new("/games")).is_err());
        assert!(check_separate(Path::new("/home/a/LMB"), Path::new("/games")).is_ok());
    }

    #[test]
    fn empty_save_path_is_rejected_friendly() {
        let save = select_save(Path::new("   ")).unwrap_err().to_string();
        assert!(save.contains("pasta de saves"), "{save}");
        assert!(!save.contains("Configure a pasta do jogo"), "{save}");
    }

    #[test]
    fn rollback_swaps_preserving_both_packages() {
        let home = temporary("rollback");
        let current_pkg = home.join("versions/vnext").join(PACKAGE_ROOT);
        fixture_package(&current_pkg, b"exe", b"zen");
        let current = Release {
            tag: "vnext".into(),
            executable_sha256: sha256_file(&current_pkg.join(contract::EXE_REL)).unwrap(),
            znver5_sha256: Some(sha256_file(&current_pkg.join(contract::ZEN5_EXE_REL)).unwrap()),
        };
        let previous_pkg = home.join("versions/vprev").join(PACKAGE_ROOT);
        fixture_package(&previous_pkg, b"old-exe", b"old-zen");
        let previous = Release {
            tag: "vprev".into(),
            executable_sha256: sha256_file(&previous_pkg.join(contract::EXE_REL)).unwrap(),
            znver5_sha256: Some(sha256_file(&previous_pkg.join(contract::ZEN5_EXE_REL)).unwrap()),
        };
        let state = contract::State {
            current,
            previous: Some(previous),
        };
        contract::save_state(&home, &state).unwrap();
        rollback_at(&home, &|_| {}).unwrap();
        let after = contract::load_state(&home).unwrap();
        assert_eq!(after.current.tag, "vprev");
        assert_eq!(after.previous.unwrap().tag, "vnext");
        assert!(current_pkg.exists());
        assert!(previous_pkg.exists());
        fs::remove_dir_all(&home).unwrap();
    }
}
