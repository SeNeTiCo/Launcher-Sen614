use std::{
    fs,
    path::{Path, PathBuf},
};

use sen614_core::{
    error::{LauncherError, Result},
    services::{data_dir, paths, storage},
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AppKind {
    Hermes,
    Fusion,
}

impl AppKind {
    pub fn title(self) -> &'static str {
        match self {
            Self::Hermes => "Hermes",
            Self::Fusion => "Super Saiyajin 2",
        }
    }
}

pub fn default_root(app: AppKind) -> PathBuf {
    let home = paths::home();
    match app {
        AppKind::Hermes => paths::default_data_root_for(&home),
        AppKind::Fusion => home.join(".local/share/sen614-fusion"),
    }
}

pub fn config_path(app: AppKind) -> PathBuf {
    default_root(app).join("config.toml")
}

pub fn read_configured_root(app: AppKind) -> Option<PathBuf> {
    let text = fs::read_to_string(config_path(app)).ok()?;
    let value: toml::Value = toml::from_str(&text).ok()?;
    let raw = value.get("data_directory")?.as_str()?;
    let path = PathBuf::from(raw);
    path.is_absolute().then_some(path)
}

pub fn effective_root(app: AppKind) -> PathBuf {
    read_configured_root(app).unwrap_or_else(|| default_root(app))
}

pub fn set_data_directory(app: AppKind, path: Option<&Path>) -> Result<PathBuf> {
    let target = match path {
        Some(dir) => Some(data_dir::validate(dir)?),
        None => None,
    };
    let cfg_path = config_path(app);
    let mut table = if cfg_path.is_file() {
        let text = fs::read_to_string(&cfg_path).map_err(|e| LauncherError::io(&cfg_path, e))?;
        let parsed: toml::Value = toml::from_str(&text)?;
        parsed.as_table().cloned().ok_or_else(|| {
            LauncherError::Validation("O arquivo de configuração não é uma tabela TOML.".into())
        })?
    } else {
        let mut map = toml::map::Map::new();
        map.insert("schema_version".into(), toml::Value::Integer(1));
        map
    };
    match &target {
        Some(dir) => {
            let text = dir.to_str().ok_or_else(|| {
                LauncherError::Validation("A pasta de dados precisa ser UTF-8.".into())
            })?;
            table.insert(
                "data_directory".into(),
                toml::Value::String(text.to_string()),
            );
        }
        None => {
            table.remove("data_directory");
        }
    }
    let serialized = toml::to_string_pretty(&toml::Value::Table(table))?;
    storage::write_text(&cfg_path, &serialized)?;
    let effective = target.clone().unwrap_or_else(|| default_root(app));
    if app == AppKind::Hermes {
        paths::set_data_root(target);
    }
    Ok(effective)
}
