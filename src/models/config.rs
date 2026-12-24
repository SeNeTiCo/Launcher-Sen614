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
}

impl Default for LauncherConfig {
    fn default() -> Self {
        Self {
            schema_version: CONFIG_SCHEMA_VERSION,
            language: crate::i18n::Language::default(),
            auto_update: true,
            last_update_check: None,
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
