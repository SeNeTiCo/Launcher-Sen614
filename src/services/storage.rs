use std::{
    fs::{self, File, OpenOptions},
    io::{Read, Write},
    path::{Path, PathBuf},
    sync::atomic::{AtomicU64, Ordering},
};

#[cfg(unix)]
use std::os::unix::fs::OpenOptionsExt;

use crate::{
    error::{LauncherError, Result},
    models::config::{LauncherConfig, MAX_CONFIG_BYTES},
};

static NEXT_TEMP_FILE: AtomicU64 = AtomicU64::new(0);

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
        let mut config = LauncherConfig::from_toml(&text)?;
        let document: toml::Table = toml::from_str(&text)?;
        // Migrate only existing configuration files from the local development patch.
        // New installations default to their own managed environment.
        if !document.contains_key("use_existing_environment")
            && crate::core::reference::ENABLED
            && std::env::var_os("HOME").is_some_and(|h| {
                PathBuf::from(h)
                    .join(".local/share/LauncherDoRafa/xmem/run.sh")
                    .is_file()
            })
        {
            config.use_existing_environment = true;
        }
        Ok(config)
    }

    /// Writes a new file next to the destination before atomically replacing it.
    pub fn save(&self, config: &LauncherConfig) -> Result<()> {
        let text = config.to_toml()?;
        self.write_text(&text)
    }

    pub(crate) fn write_text(&self, text: &str) -> Result<()> {
        self.write_bytes(text.as_bytes())
    }
    pub(crate) fn write_bytes(&self, bytes: &[u8]) -> Result<()> {
        let parent = self
            .path
            .parent()
            .filter(|p| !p.as_os_str().is_empty())
            .unwrap_or(Path::new("."));
        fs::create_dir_all(parent).map_err(|error| LauncherError::io(parent, error))?;
        let (temporary, mut file) = self.create_temporary(parent)?;
        let result = (|| {
            file.write_all(bytes)
                .map_err(|error| LauncherError::io(&temporary, error))?;
            file.sync_all()
                .map_err(|error| LauncherError::io(&temporary, error))?;
            drop(file);
            fs::rename(&temporary, &self.path)
                .map_err(|error| LauncherError::io(&self.path, error))?;
            File::open(parent)
                .and_then(|directory| directory.sync_all())
                .map_err(|error| LauncherError::io(parent, error))?;
            Ok(())
        })();
        if result.is_err() {
            let _ = fs::remove_file(&temporary);
        }
        result
    }

    fn create_temporary(&self, parent: &Path) -> Result<(PathBuf, File)> {
        for _ in 0..32 {
            let sequence = NEXT_TEMP_FILE.fetch_add(1, Ordering::Relaxed);
            let path = parent.join(format!(
                ".launcher-config-{}-{sequence}.tmp",
                std::process::id()
            ));
            let mut options = OpenOptions::new();
            options.write(true).create_new(true);
            #[cfg(unix)]
            options.mode(0o600);
            match options.open(&path) {
                Ok(file) => return Ok((path, file)),
                Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => continue,
                Err(error) => return Err(LauncherError::io(path, error)),
            }
        }
        Err(LauncherError::io(
            parent,
            std::io::Error::new(
                std::io::ErrorKind::AlreadyExists,
                "Não foi possível reservar um arquivo temporário de configuração",
            ),
        ))
    }
}
