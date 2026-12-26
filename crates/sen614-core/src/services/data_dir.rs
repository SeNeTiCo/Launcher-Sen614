use std::{
    fs,
    path::{Component, Path, PathBuf},
    sync::atomic::{AtomicU64, Ordering},
};

use crate::{
    error::{LauncherError, Result},
    services::{host, paths},
};

static NEXT_PROBE: AtomicU64 = AtomicU64::new(1);

const FORBIDDEN_ROOTS: [&str; 14] = [
    "/bin", "/boot", "/dev", "/etc", "/lib", "/lib32", "/lib64", "/libx32", "/proc", "/root",
    "/sbin", "/sys", "/usr", "/var",
];

const EXTERNAL_ROOTS: [&str; 3] = ["/run/media", "/media", "/mnt"];

pub fn lexical_normalize(path: &Path) -> Result<PathBuf> {
    if !path.is_absolute() {
        return Err(LauncherError::Validation(
            "Informe o caminho completo da pasta de dados.".into(),
        ));
    }
    let mut normalized = PathBuf::new();
    for component in path.components() {
        match component {
            Component::ParentDir => {
                return Err(LauncherError::Validation(
                    "A pasta de dados não pode conter \"..\".".into(),
                ));
            }
            Component::CurDir => {}
            other => normalized.push(other.as_os_str()),
        }
    }
    Ok(normalized)
}

fn is_forbidden_system_path(path: &Path) -> bool {
    if path == Path::new("/") {
        return true;
    }
    FORBIDDEN_ROOTS
        .iter()
        .any(|root| path.starts_with(Path::new(root)))
}

pub fn external_root(path: &Path) -> Option<&'static Path> {
    EXTERNAL_ROOTS
        .iter()
        .map(Path::new)
        .find(|root| path.starts_with(root))
}

pub fn nearest_existing_ancestor(path: &Path) -> Option<PathBuf> {
    let mut current = Some(path);
    while let Some(candidate) = current {
        if candidate.exists() {
            return Some(candidate.to_path_buf());
        }
        current = candidate.parent();
    }
    None
}

pub fn validate_flatpak_visibility(path: &Path) -> Result<()> {
    if !host::inside_flatpak() {
        return Ok(());
    }
    let home = paths::home();
    if path.starts_with(&home) || external_root(path).is_some() {
        return Ok(());
    }
    Err(LauncherError::Validation(
        "No Flatpak, escolha uma pasta dentro da sua pasta pessoal ou em um disco externo montado (/run/media, /media ou /mnt). Monte o disco antes de escolher; se ele for montado depois de abrir o app, feche e abra o Sen614 novamente.".into(),
    ))
}

pub fn probe_filesystem_capabilities(path: &Path) -> Result<()> {
    let ancestor = nearest_existing_ancestor(path).ok_or_else(|| {
        LauncherError::Validation(format!(
            "Sem permissão para criar a pasta de dados em: {}",
            path.display()
        ))
    })?;
    if !ancestor.is_dir() {
        return Err(LauncherError::Validation(format!(
            "O caminho de dados passa por um arquivo: {}",
            ancestor.display()
        )));
    }
    let probe_id = NEXT_PROBE.fetch_add(1, Ordering::Relaxed);
    let probe_file = ancestor.join(format!(
        ".sen614-probe-{}-{probe_id}",
        std::process::id()
    ));
    fs::write(&probe_file, b"ok").map_err(|_| {
        LauncherError::Validation(format!(
            "Sem permissão de escrita na pasta de dados: {}",
            ancestor.display()
        ))
    })?;
    let _ = fs::remove_file(&probe_file);
    Ok(())
}

pub fn validate(path: &Path) -> Result<PathBuf> {
    let normalized = lexical_normalize(path)?;
    if is_forbidden_system_path(&normalized) {
        return Err(LauncherError::Validation(format!(
            "Pasta de dados não permitida (local do sistema): {}",
            normalized.display()
        )));
    }
    validate_flatpak_visibility(&normalized)?;
    if let Ok(meta) = fs::symlink_metadata(&normalized)
        && !meta.is_dir()
    {
        return Err(LauncherError::Validation(format!(
            "O caminho de dados passa por um arquivo: {}",
            normalized.display()
        )));
    }
    if let Some(ext) = external_root(&normalized)
        && (!ext.is_dir() || normalized == ext)
    {
        return Err(LauncherError::Validation(format!(
            "A unidade externa não parece estar montada ou está inacessível: {}",
            normalized.display()
        )));
    }
    probe_filesystem_capabilities(&normalized)?;
    Ok(normalized)
}

pub fn free_bytes(path: &Path) -> Result<u64> {
    let target = nearest_existing_ancestor(path).unwrap_or_else(paths::home);
    let stat = rustix::fs::statvfs(&target)
        .map_err(|e| LauncherError::Validation(format!("Falha ao consultar espaço livre: {e}")))?;
    Ok((stat.f_bavail as u64).saturating_mul(stat.f_frsize as u64))
}

pub fn directory_size(path: &Path) -> u64 {
    let Ok(meta) = fs::symlink_metadata(path) else {
        return 0;
    };
    if meta.file_type().is_symlink() {
        return 0;
    }
    if meta.is_file() {
        return meta.len();
    }
    if !meta.is_dir() {
        return 0;
    }
    let mut total = 0u64;
    if let Ok(entries) = fs::read_dir(path) {
        for entry in entries.flatten() {
            total = total.saturating_add(directory_size(&entry.path()));
        }
    }
    total
}

pub fn format_bytes(bytes: u64) -> String {
    const UNITS: [&str; 5] = ["B", "KiB", "MiB", "GiB", "TiB"];
    let mut value = bytes as f64;
    let mut idx = 0usize;
    while value >= 1024.0 && idx + 1 < UNITS.len() {
        value /= 1024.0;
        idx += 1;
    }
    if idx == 0 {
        format!("{bytes} B")
    } else {
        format!("{value:.1} {}", UNITS[idx])
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_relative_parent_and_system_paths() {
        assert!(validate(Path::new("relative/dir")).is_err());
        assert!(validate(Path::new("/tmp/../etc/sen614")).is_err());
        assert!(validate(Path::new("/usr/local/sen614")).is_err());
        assert!(validate(Path::new("/")).is_err());
    }

    #[test]
    fn accepts_writable_temp_directory_and_formats_sizes() {
        let dir = std::env::temp_dir().join(format!("sen614-datadir-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        let validated = validate(&dir).unwrap();
        assert_eq!(validated, dir);
        fs::write(dir.join("sample.bin"), vec![0u8; 2048]).unwrap();
        assert_eq!(directory_size(&dir), 2048);
        assert_eq!(format_bytes(512), "512 B");
        assert_eq!(format_bytes(2048), "2.0 KiB");
        fs::remove_dir_all(&dir).unwrap();
    }
}
