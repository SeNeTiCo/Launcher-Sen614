use std::path::PathBuf;

use serde::{Deserialize, Serialize};

use crate::error::{LauncherError, Result};

pub const CONFIG_SCHEMA_VERSION: u32 = 1;
pub const MAX_CONFIG_BYTES: usize = 64 * 1024;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SupportPreference {
    #[default]
    Remind,
    AlreadyStarred,
    NeverRemind,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct LauncherConfig {
    pub schema_version: u32,
    pub language: crate::i18n::Language,
    pub game_directory: Option<PathBuf>,
    pub support_preference: SupportPreference,
    pub github_url: Option<String>,
    pub support_elapsed_seconds: u64,
    pub existing_port_directory: Option<PathBuf>,
    pub save_data_directory: Option<PathBuf>,
    pub use_existing_environment: bool,
    pub active_profile_id: Option<u64>,
    pub graphics: crate::models::graphics::GraphicsSettings,
    pub mangohud_total_fps: bool,
    pub initial_setup_complete: bool,
}

impl Default for LauncherConfig {
    fn default() -> Self {
        Self {
            schema_version: CONFIG_SCHEMA_VERSION,
            language: crate::i18n::Language::default(),
            game_directory: None,
            support_preference: SupportPreference::Remind,
            github_url: None,
            support_elapsed_seconds: 0,
            existing_port_directory: None,
            save_data_directory: None,
            use_existing_environment: false,
            active_profile_id: None,
            graphics: crate::models::graphics::GraphicsSettings::default(),
            mangohud_total_fps: true,
            initial_setup_complete: false,
        }
    }
}

impl LauncherConfig {
    pub fn validate(&self) -> Result<()> {
        self.graphics.validate()?;
        if self.save_data_directory.as_ref().is_some_and(|p| {
            !p.is_absolute()
                || p.to_str()
                    .is_none_or(|s| s.chars().any(char::is_control) || s.contains('\\'))
        }) {
            return Err(LauncherError::Validation("Pasta de save inválida".into()));
        }
        if self.existing_port_directory.as_ref().is_some_and(|p| {
            !p.is_absolute() || p.to_str().is_none_or(|s| s.chars().any(char::is_control))
        }) {
            return Err(LauncherError::Validation(
                "O caminho do port deve ser absoluto e válido".into(),
            ));
        }
        if self.schema_version != CONFIG_SCHEMA_VERSION {
            return Err(LauncherError::UnsupportedSchema {
                found: self.schema_version,
                expected: CONFIG_SCHEMA_VERSION,
            });
        }
        if self
            .game_directory
            .as_ref()
            .is_some_and(|path| !path.is_absolute())
        {
            return Err(LauncherError::InvalidGamePath);
        }
        if let Some(url) = &self.github_url {
            let path = url.strip_prefix("https://github.com/").unwrap_or("");
            let parts: Vec<_> = path.split('/').collect();
            if parts.len() != 2
                || parts.iter().any(|p| {
                    p.is_empty()
                        || *p == "."
                        || *p == ".."
                        || !p
                            .bytes()
                            .all(|c| c.is_ascii_alphanumeric() || b"._-".contains(&c))
                })
            {
                return Err(LauncherError::Validation(
                    "Informe o GitHub do launcher como https://github.com/dono/repositorio".into(),
                ));
            }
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
