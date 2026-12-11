//! Temporary development adapter. Never installs or rewrites the reference environment.
use crate::{
    core::{execution::RunMode, installation::validate_artifacts, versions},
    error::{LauncherError, Result},
    models::{config::LauncherConfig, version::INITIAL_XMEM_COMMIT},
    services::{
        game, processes,
        session::{self, SessionEvent, SessionOutcome},
        storage::ConfigStore,
    },
};
use std::{
    path::Path,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
        mpsc::SyncSender,
    },
};
pub const ENABLED: bool = true;
pub fn selected(root: &Path) -> bool {
    ENABLED
        && ConfigStore::new(root.join("config.toml"))
            .load()
            .map(|c| c.use_existing_environment)
            .unwrap_or(true)
}
pub fn run(
    root: &Path,
    modes: &[RunMode],
    cancel: Arc<AtomicBool>,
    tx: SyncSender<SessionEvent>,
) -> Result<SessionOutcome> {
    crate::services::system::inspect()?;
    let _lock = processes::exclusive_lock(&root.join("install.lock"))?;
    let config = ConfigStore::new(root.join("config.toml")).load()?;
    let reference = if let Some(path) = &config.existing_port_directory {
        validate_at(path)?
    } else {
        validate()?
    };
    let commit = super::port_updates::commit(&reference, INITIAL_XMEM_COMMIT)?;
    let selected = config
        .game_directory
        .as_ref()
        .ok_or_else(|| LauncherError::Validation("Confirme a pasta do jogo".into()))?;
    let selected = game::validate(selected)?;
    if let Some(path) = &config.save_data_directory {
        super::saves::validate(path, selected.title_id)?;
    }
    let original = crate::services::signatures::read_text(&reference.join("run.conf"), 65536)?;
    let literal = original
        .lines()
        .filter_map(|line| line.strip_prefix("GAME="))
        .next_back()
        .ok_or_else(|| {
            LauncherError::Validation("GAME não encontrado na configuração funcional".into())
        })?;
    let literal = if let Some(s) = literal.strip_prefix('"').and_then(|s| s.strip_suffix('"')) {
        s
    } else if let Some(s) = literal
        .strip_prefix('\'')
        .and_then(|s| s.strip_suffix('\''))
    {
        s
    } else {
        literal
    };
    if literal.contains(['$', '`', '\\'])
        || game::validate(Path::new(literal))?.directory != selected.directory
    {
        return Err(LauncherError::Validation("A pasta selecionada deve coincidir com GAME da instalação funcional; a configuração original não será alterada".into()));
    }
    let active = processes::output(processes::command("/usr/bin/systemctl").args([
        "--user",
        "list-units",
        "--state=active",
        "--no-legend",
        "um-*.scope",
    ]))?;
    if !active.trim().is_empty() {
        return Err(LauncherError::Validation(
            "Já existe uma sessão xmem ativa".into(),
        ));
    }
    let logs = root.join("logs");
    std::fs::create_dir_all(&logs).map_err(|e| LauncherError::io(&logs, e))?;
    let mut outcome = None;
    for mode in modes {
        if cancel.load(Ordering::Relaxed) {
            return Err(LauncherError::Validation("Operação cancelada".into()));
        }
        let command = super::execution::protect_game(
            &selected.directory,
            &command(&reference, &config, *mode),
        );
        let result = session::supervise_version(
            command,
            mode.name(),
            &logs.join(format!("reference-{}.log", mode.name())),
            &cancel,
            &tx,
            &commit,
        )?;
        let failed = !result.success;
        outcome = Some(result);
        if failed {
            break;
        }
    }
    outcome.ok_or_else(|| LauncherError::Validation("Nenhuma operação selecionada".into()))
}
pub fn validate() -> Result<std::path::PathBuf> {
    let home =
        std::env::var_os("HOME").ok_or_else(|| LauncherError::Validation("HOME ausente".into()))?;
    let path = std::path::PathBuf::from(home).join(".local/share/LauncherDoRafa/xmem");
    validate_at(&path)
}
pub fn validate_at(path: &Path) -> Result<std::path::PathBuf> {
    let path = std::fs::canonicalize(path).map_err(|e| LauncherError::io(path, e))?;
    let commit = super::port_updates::commit(&path, INITIAL_XMEM_COMMIT)?;
    versions::validate_code(&path, &commit)?;
    validate_artifacts(&path)?;
    Ok(path)
}
fn command(reference: &Path, config: &LauncherConfig, mode: RunMode) -> std::process::Command {
    let mut cmd = processes::command("/usr/bin/bash");
    cmd.arg(reference.join("run.sh"))
        .arg(mode.name())
        .args(config.graphics.operational_arguments())
        // XMEM defaults to info. Keep its explicit VICTORY_LOG setting, but
        // do not let the launcher's parent environment silence game statistics.
        .env_remove("RUST_LOG")
        .env("UM_LAUNCHER_PID", std::process::id().to_string())
        .current_dir(reference);
    if let Some(path) = &config.save_data_directory {
        cmd.arg(format!(
            "VICTORY_DATA_DIR=Z:{}",
            path.to_string_lossy().replace('/', "\\")
        ));
    }
    if matches!(mode, RunMode::Play) && config.mangohud_total_fps {
        crate::services::mangohud::apply(&mut cmd);
    }
    // An explicit save selection overrides only the data path. Runtime selection stays with the port.
    cmd
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn selected_save_root_is_passed_to_existing_port() {
        let config = LauncherConfig {
            save_data_directory: Some("/tmp/save existente".into()),
            ..LauncherConfig::default()
        };
        let cmd = command(Path::new("/tmp/reference"), &config, RunMode::Play);
        assert!(
            cmd.get_args()
                .any(|arg| arg == "VICTORY_DATA_DIR=Z:\\tmp\\save existente")
        );
    }
    #[test]
    fn game_logging_ignores_parent_filter_and_preserves_explicit_choice() {
        let mut config = LauncherConfig::default();
        config
            .graphics
            .overrides
            .insert("VICTORY_LOG".into(), "warn".into());
        let cmd = command(Path::new("/tmp/reference"), &config, RunMode::Play);
        assert!(cmd.get_envs().any(|(k, v)| k == "RUST_LOG" && v.is_none()));
        assert!(cmd.get_args().any(|arg| arg == "VICTORY_LOG=warn"));
    }
    #[test]
    fn reference_preserves_original_save_and_runtime_selection() {
        let cmd = command(
            Path::new("/tmp/reference"),
            &LauncherConfig::default(),
            RunMode::Play,
        );
        let args: Vec<_> = cmd
            .get_args()
            .map(|a| a.to_string_lossy().into_owned())
            .collect();
        assert!(
            !args
                .iter()
                .any(|a| a.starts_with("VICTORY_DATA_DIR=") || a.starts_with("VICTORY_GAME_DIR="))
        );
        assert_eq!(args[1], "play");
        assert!(!cmd.get_envs().any(|(k, v)| k == "PROTON" && v.is_some()));
    }
}
