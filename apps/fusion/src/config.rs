use std::{
    fs::File,
    io::Read,
    path::{Path, PathBuf},
};

use serde::{Deserialize, Serialize};

use sen614_core::error::{LauncherError, Result};

pub const FUSION_CONFIG_SCHEMA_VERSION: u32 = 1;
pub const MAX_CONFIG_BYTES: usize = 64 * 1024;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct FusionConfig {
    pub schema_version: u32,
    pub language: crate::i18n::Language,
    pub game_directory: Option<PathBuf>,
    pub data_directory: Option<PathBuf>,
}

impl Default for FusionConfig {
    fn default() -> Self {
        Self {
            schema_version: FUSION_CONFIG_SCHEMA_VERSION,
            language: crate::i18n::Language::default(),
            game_directory: None,
            data_directory: None,
        }
    }
}

impl FusionConfig {
    pub fn validate(&self) -> Result<()> {
        if self.schema_version != FUSION_CONFIG_SCHEMA_VERSION {
            return Err(LauncherError::UnsupportedSchema {
                found: self.schema_version,
                expected: FUSION_CONFIG_SCHEMA_VERSION,
            });
        }
        if self
            .game_directory
            .as_ref()
            .is_some_and(|path| !path.is_absolute())
        {
            return Err(LauncherError::Validation(
                "A pasta do jogo precisa ser um caminho absoluto.".into(),
            ));
        }
        if self
            .data_directory
            .as_ref()
            .is_some_and(|path| !path.is_absolute())
        {
            return Err(LauncherError::Validation(
                "A pasta de dados precisa ser um caminho absoluto.".into(),
            ));
        }
        Ok(())
    }

    pub fn from_toml(text: &str) -> Result<Self> {
        if text.len() > MAX_CONFIG_BYTES {
            return Err(LauncherError::ConfigTooLarge(MAX_CONFIG_BYTES));
        }
        let config: Self = toml::from_str(text)?;
        config.validate()?;
        Ok(config)
    }

    pub fn to_toml(&self) -> Result<String> {
        self.validate()?;
        let text = toml::to_string_pretty(self)?;
        if text.len() > MAX_CONFIG_BYTES {
            return Err(LauncherError::ConfigTooLarge(MAX_CONFIG_BYTES));
        }
        Ok(text)
    }
}

pub fn load(path: &Path) -> Result<FusionConfig> {
    let file = match File::open(path) {
        Ok(file) => file,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
            return Ok(FusionConfig::default());
        }
        Err(error) => return Err(LauncherError::io(path, error)),
    };
    let mut text = String::new();
    let mut reader = file.take((MAX_CONFIG_BYTES + 1) as u64);
    reader
        .read_to_string(&mut text)
        .map_err(|error| LauncherError::io(path, error))?;
    FusionConfig::from_toml(&text)
}

pub fn save(path: &Path, config: &FusionConfig) -> Result<()> {
    let text = config.to_toml()?;
    sen614_core::services::storage::write_text(path, &text)
}

pub fn load_or_init(path: &Path) -> Result<FusionConfig> {
    if path.exists() {
        load(path)
    } else {
        let config = FusionConfig::default();
        save(path, &config)?;
        Ok(config)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temporary(name: &str) -> std::path::PathBuf {
        let path = std::env::temp_dir().join(format!(
            "sen614-fusion-config-{}-{name}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&path);
        path
    }

    #[test]
    fn missing_config_uses_default_without_creating_directories() {
        let dir = temporary("missing");
        let path = dir.join("config.toml");
        assert_eq!(load(&path).unwrap(), FusionConfig::default());
        assert!(!dir.exists());
    }

    #[test]
    fn config_roundtrip_and_invalid_values_are_rejected() {
        let dir = temporary("roundtrip");
        let path = dir.join("config.toml");
        let config = FusionConfig {
            schema_version: 1,
            language: crate::i18n::Language::Portuguese,
            game_directory: Some(PathBuf::from("/games/gta")),
            data_directory: None,
        };
        save(&path, &config).unwrap();
        assert_eq!(load(&path).unwrap(), config);
        assert!(FusionConfig::from_toml("schema_version = 2").is_err());
        assert!(FusionConfig::from_toml("unknown = 1").is_err());
        assert!(
            FusionConfig::from_toml("schema_version = 1\ngame_directory = \"relative/game\"")
                .is_err()
        );
        assert!(load_or_init(&path).is_ok());
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn older_config_without_new_fields_loads_with_defaults() {
        let config = FusionConfig::from_toml("schema_version = 1").unwrap();
        assert_eq!(config.game_directory, None);
        assert_eq!(config.language, crate::i18n::Language::Portuguese);
    }
}
