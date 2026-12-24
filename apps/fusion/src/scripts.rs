use std::{
    fs,
    os::unix::fs::{MetadataExt, PermissionsExt},
    path::{Path, PathBuf},
};

use sen614_core::{
    error::{LauncherError, Result},
    services::storage,
};

pub fn scripts_dir() -> PathBuf {
    crate::paths::data_root().join("scripts")
}

fn validate_name(name: &str) -> Result<()> {
    if name.is_empty()
        || name == "."
        || name == ".."
        || name.len() > 128
        || !name
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-'))
    {
        return Err(LauncherError::Validation(format!(
            "Nome de script do Fusion inválido: {name}"
        )));
    }
    Ok(())
}

fn ensure_private_directory(base: &Path) -> Result<()> {
    if base
        .symlink_metadata()
        .is_ok_and(|metadata| metadata.file_type().is_symlink())
    {
        return Err(LauncherError::Validation(format!(
            "Diretório de scripts não pode ser um link simbólico: {}",
            base.display()
        )));
    }
    fs::create_dir_all(base).map_err(|error| LauncherError::io(base, error))?;
    let metadata = base
        .symlink_metadata()
        .map_err(|error| LauncherError::io(base, error))?;
    let owner = rustix::process::geteuid().as_raw();
    if !metadata.is_dir() || metadata.uid() != owner {
        return Err(LauncherError::Validation(format!(
            "Diretório de scripts do Fusion inválido ou com proprietário divergente: {}",
            base.display()
        )));
    }
    fs::set_permissions(base, fs::Permissions::from_mode(0o700))
        .map_err(|error| LauncherError::io(base, error))
}

/// Writes a script into a private directory visible to the host and returns
/// its absolute path. Existing symlinks and non-regular files are rejected.
pub fn materialize_in(base: &Path, name: &str, content: &str) -> Result<PathBuf> {
    validate_name(name)?;
    ensure_private_directory(base)?;
    let target = base.join(name);
    if let Ok(metadata) = target.symlink_metadata()
        && (!metadata.is_file() || metadata.file_type().is_symlink())
    {
        return Err(LauncherError::Validation(format!(
            "Destino de script do Fusion não é um arquivo regular: {}",
            target.display()
        )));
    }
    storage::write_text(&target, content)?;
    fs::set_permissions(&target, fs::Permissions::from_mode(0o700))
        .map_err(|error| LauncherError::io(&target, error))?;
    let metadata = target
        .symlink_metadata()
        .map_err(|error| LauncherError::io(&target, error))?;
    if !metadata.is_file()
        || metadata.file_type().is_symlink()
        || metadata.uid() != rustix::process::geteuid().as_raw()
    {
        return Err(LauncherError::Validation(format!(
            "Script do Fusion materializado com estado inválido: {}",
            target.display()
        )));
    }
    Ok(target)
}

/// Materializes a script under `~/.local/share/sen614-fusion/scripts`.
pub fn materialize(name: &str, content: &str) -> Result<PathBuf> {
    validate_name(name)?;
    if !crate::paths::data_root().is_absolute() {
        return Err(LauncherError::Validation(
            "Pasta de dados do Fusion não é um caminho absoluto".into(),
        ));
    }
    materialize_in(&scripts_dir(), name, content)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::os::unix::fs::symlink;

    fn temporary(name: &str) -> PathBuf {
        let path = std::env::temp_dir().join(format!(
            "sen614-fusion-scripts-{}-{name}",
            std::process::id()
        ));
        let _ = fs::remove_dir_all(&path);
        path
    }

    #[test]
    fn scripts_are_written_privately_and_regularly() {
        let root = temporary("ok");
        let script = materialize_in(&root, "probe.sh", "#!/usr/bin/env bash\nexit 0\n").unwrap();
        assert_eq!(script, root.join("probe.sh"));
        assert_eq!(
            fs::read_to_string(&script).unwrap(),
            "#!/usr/bin/env bash\nexit 0\n"
        );
        assert_eq!(
            fs::metadata(&root).unwrap().permissions().mode() & 0o777,
            0o700
        );
        assert_eq!(
            fs::metadata(&script).unwrap().permissions().mode() & 0o777,
            0o700
        );
        let rewritten = materialize_in(&root, "probe.sh", "#!/bin/sh\nexit 1\n").unwrap();
        assert_eq!(rewritten, script);
        assert_eq!(fs::read_to_string(&script).unwrap(), "#!/bin/sh\nexit 1\n");
        fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn invalid_names_and_symlinks_are_rejected() {
        let root = temporary("reject");
        for bad in ["", ".", "..", "../evil", "sub/script", "with space", "a\\b"] {
            assert!(materialize_in(&root, bad, "echo bad").is_err(), "{bad}");
        }
        fs::create_dir_all(&root).unwrap();
        let outside = root.join("outside");
        fs::write(&outside, "preserved").unwrap();
        let link = root.join("link.sh");
        symlink(&outside, &link).unwrap();
        assert!(materialize_in(&root, "link.sh", "echo overwrite").is_err());
        assert_eq!(fs::read_to_string(&outside).unwrap(), "preserved");

        let linked_dir = root.join("linked-dir");
        symlink(&outside, &linked_dir).unwrap();
        assert!(materialize_in(&linked_dir, "script.sh", "echo nope").is_err());
        fs::remove_dir_all(&root).unwrap();
    }
}
