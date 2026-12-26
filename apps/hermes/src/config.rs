use std::{
    fs::File,
    io::Read,
    path::{Path, PathBuf},
};

use serde::{Deserialize, Serialize};

use crate::error::{LauncherError, Result};

pub const CONFIG_SCHEMA_VERSION: u32 = 1;
pub const MAX_CONFIG_BYTES: usize = 64 * 1024;

pub const DEFAULT_UPDATE_INTERVAL_SECS: u64 = 24 * 60 * 60;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct LauncherConfig {
    pub schema_version: u32,
    pub language: crate::i18n::Language,
    pub auto_update: bool,
    pub last_update_check: Option<u64>,
    pub data_directory: Option<PathBuf>,
}

impl Default for LauncherConfig {
    fn default() -> Self {
        Self {
            schema_version: CONFIG_SCHEMA_VERSION,
            language: crate::i18n::Language::default(),
            auto_update: true,
            last_update_check: None,
            data_directory: None,
        }
    }
}

impl LauncherConfig {
    pub fn validate(&self) -> Result<()> {
        if self.schema_version != CONFIG_SCHEMA_VERSION {
            return Err(LauncherError::UnsupportedSchema {
                found: self.schema_version,
                expected: CONFIG_SCHEMA_VERSION,
            });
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

    pub fn update_due(&self, now: u64) -> bool {
        self.last_update_check
            .is_none_or(|last| now.saturating_sub(last) >= DEFAULT_UPDATE_INTERVAL_SECS)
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

pub struct ConfigStore {
    path: PathBuf,
}

impl ConfigStore {
    pub fn new(path: impl Into<PathBuf>) -> Self {
        Self { path: path.into() }
    }

    /// A missing file returns defaults without creating files.
    pub fn load(&self) -> Result<LauncherConfig> {
        let file = match File::open(&self.path) {
            Ok(file) => file,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
                return Ok(LauncherConfig::default());
            }
            Err(error) => return Err(LauncherError::io(&self.path, error)),
        };
        let mut text = String::new();
        file.take((MAX_CONFIG_BYTES + 1) as u64)
            .read_to_string(&mut text)
            .map_err(|error| LauncherError::io(&self.path, error))?;
        LauncherConfig::from_toml(&text)
    }

    /// Writes a new file next to the destination before atomically replacing it.
    pub fn save(&self, config: &LauncherConfig) -> Result<()> {
        let text = config.to_toml()?;
        crate::services::storage::write_text(Path::new(&self.path), &text)
    }
}

pub fn apply_runtime_paths(config: &LauncherConfig) {
    crate::services::paths::set_data_root(config.data_directory.clone());
}

pub fn set_data_directory(path: Option<&Path>) -> Result<LauncherConfig> {
    let store = ConfigStore::new(crate::services::paths::config_path());
    let mut config = store.load()?;
    config.data_directory = match path {
        Some(dir) => Some(crate::services::data_dir::validate(dir)?),
        None => None,
    };
    config.validate()?;
    store.save(&config)?;
    apply_runtime_paths(&config);
    Ok(config)
}
