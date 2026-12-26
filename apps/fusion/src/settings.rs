use std::path::{Path, PathBuf};

use sen614_core::error::{LauncherError, Result};

use crate::{
    config::{self, FusionConfig},
    paths,
    ports::xmem,
};

pub fn apply_runtime_paths(config: &FusionConfig) {
    paths::configure(config.data_directory.clone());
}

/// Loads the global Fusion configuration and migrates the legacy per-Xmem
/// game directory once, without rewriting the old Xmem/v1 configuration.
pub fn load() -> Result<FusionConfig> {
    let config_path = paths::config_path();
    let mut config = config::load_or_init(&config_path)?;
    apply_runtime_paths(&config);
    if config.game_directory.is_none()
        && let Some(game_directory) = legacy_game_directory()
    {
        config.game_directory = Some(game_directory);
        config.validate()?;
        config::save(&config_path, &config)?;
    }
    Ok(config)
}

fn legacy_game_directory() -> Option<PathBuf> {
    if let Ok(status) = xmem::status()
        && status.installed()
        && let Ok(config) = xmem::load_config(&status)
        && let Some(directory) = config.game_directory
    {
        return Some(directory);
    }
    let legacy_config = xmem::legacy_root().join("config.toml");
    let text = std::fs::read_to_string(legacy_config).ok()?;
    xmem::XmemConfig::from_legacy(&text).ok()?.game_directory
}

pub fn game_directory() -> Result<Option<PathBuf>> {
    Ok(load()?.game_directory)
}

pub fn set_language(language: crate::i18n::Language) -> Result<FusionConfig> {
    let mut config = load()?;
    config.language = language;
    config.validate()?;
    config::save(&paths::config_path(), &config)?;
    Ok(config)
}

pub fn set_game_directory(path: &Path) -> Result<(xmem::Game, FusionConfig)> {
    if !path.is_absolute() {
        return Err(LauncherError::Validation(
            "Informe o caminho completo da pasta do jogo.".into(),
        ));
    }
    let game = xmem::game::validate(path)?;
    let mut config = load()?;
    config.game_directory = Some(game.directory.clone());
    config.validate()?;
    config::save(&paths::config_path(), &config)?;
    Ok((game, config))
}

pub fn set_data_directory(path: Option<&Path>) -> Result<FusionConfig> {
    let mut config = load()?;
    config.data_directory = match path {
        Some(dir) => Some(sen614_core::services::data_dir::validate(dir)?),
        None => None,
    };
    config.validate()?;
    config::save(&paths::config_path(), &config)?;
    apply_runtime_paths(&config);
    Ok(config)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn non_absolute_game_path_is_rejected_before_host_validation() {
        let error = set_game_directory(Path::new("relative/game"))
            .unwrap_err()
            .to_string();
        assert!(error.contains("caminho completo"), "{error}");
    }
}
