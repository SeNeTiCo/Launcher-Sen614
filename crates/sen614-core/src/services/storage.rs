use std::{
    fs::{self, File, OpenOptions},
    io::Write,
    path::{Path, PathBuf},
    sync::atomic::{AtomicU64, Ordering},
};

#[cfg(unix)]
use std::os::unix::fs::OpenOptionsExt;

use crate::error::{LauncherError, Result};

static NEXT_TEMP_FILE: AtomicU64 = AtomicU64::new(0);

/// Writes text next to the destination and atomically replaces it.
pub fn write_text(path: &Path, text: &str) -> Result<()> {
    write_bytes(path, text.as_bytes())
}

/// Writes bytes next to the destination using a private temporary file and
/// atomically replaces the target after syncing.
pub fn write_bytes(path: &Path, bytes: &[u8]) -> Result<()> {
    let parent = path
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or(Path::new("."));
    fs::create_dir_all(parent).map_err(|error| LauncherError::io(parent, error))?;
    let (temporary, mut file) = create_temporary(parent)?;
    let result = (|| {
        file.write_all(bytes)
            .map_err(|error| LauncherError::io(&temporary, error))?;
        file.sync_all()
            .map_err(|error| LauncherError::io(&temporary, error))?;
        drop(file);
        fs::rename(&temporary, path).map_err(|error| LauncherError::io(path, error))?;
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

fn create_temporary(parent: &Path) -> Result<(PathBuf, File)> {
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
