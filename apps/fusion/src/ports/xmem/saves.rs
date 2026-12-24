//! Native XMEM data layout, ported from v1 `core/saves.rs`.

use std::{
    fs,
    path::{Path, PathBuf},
};

use sen614_core::error::{LauncherError, Result};

/// Accepts the data root, its title directory, its saves directory, the
/// `0009000000000001` slot directory, or any folder inside that slot tree.
/// Returns the data root because the games append `<TITLE_ID>/saves` itself.
pub fn validate(selected: &Path, title_id: u32) -> Result<PathBuf> {
    let selected =
        fs::canonicalize(selected).map_err(|error| LauncherError::io(selected, error))?;
    let text = selected
        .to_str()
        .ok_or_else(|| LauncherError::Validation("Pasta de save precisa ser UTF-8".into()))?;
    if text.chars().any(char::is_control) || text.contains('\\') {
        return Err(LauncherError::Validation(
            "Caminho da pasta de save incompatível com Wine".into(),
        ));
    }
    let title = format!("{title_id:08X}");
    let root = root_candidate(&selected, &title)
        .ok_or_else(|| LauncherError::Validation("Pasta de dados do save ausente".into()))?;
    let user = root.join(&title).join("saves/0009000000000001");
    if !user.is_dir() {
        return Err(LauncherError::Validation(format!(
            "Selecione a pasta de saves do jogo (a pasta {title}, a pasta saves ou a pasta 0009000000000001)"
        )));
    }
    for provider in directories(&user)? {
        for container in directories(&provider)? {
            if !container
                .file_name()
                .is_some_and(|name| name.to_string_lossy().contains('~'))
            {
                for entry in fs::read_dir(&container)
                    .map_err(|error| LauncherError::io(&container, error))?
                {
                    let entry = entry.map_err(|error| LauncherError::io(&container, error))?;
                    let name = entry.file_name();
                    if entry.file_type().is_ok_and(|kind| kind.is_file())
                        && !name.to_string_lossy().contains('.')
                    {
                        return Ok(root);
                    }
                }
            }
            for version in directories(&container)? {
                let name = version.file_name().unwrap().to_string_lossy();
                if name
                    .strip_prefix('v')
                    .and_then(|number| number.parse::<u64>().ok())
                    .is_some_and(|number| number > 0 && name == format!("v{number}"))
                    && valid_version(&version)?
                {
                    return Ok(root);
                }
            }
        }
    }
    Err(LauncherError::Validation(
        "Nenhum save XMEM válido encontrado para este jogo. Preserve toda a estrutura da pasta saves, incluindo manifest e os arquivos de dados.".into(),
    ))
}

fn root_candidate(selected: &Path, title: &str) -> Option<PathBuf> {
    for ancestor in selected.ancestors() {
        if ancestor.file_name().and_then(|name| name.to_str()) != Some(title) {
            continue;
        }
        let saves = ancestor.join("saves");
        if selected == ancestor || selected.starts_with(&saves) {
            return ancestor.parent().map(Path::to_path_buf);
        }
    }
    Some(selected.to_path_buf())
}

fn directories(path: &Path) -> Result<Vec<PathBuf>> {
    fs::read_dir(path)
        .map_err(|error| LauncherError::io(path, error))?
        .map(|entry| {
            let entry = entry.map_err(|error| LauncherError::io(entry_path(path), error))?;
            Ok(entry
                .file_type()
                .map_err(|error| LauncherError::io(entry.path(), error))?
                .is_dir()
                .then(|| entry.path()))
        })
        .filter_map(|entry: Result<Option<PathBuf>>| entry.transpose())
        .collect()
}

fn entry_path(path: &Path) -> PathBuf {
    path.to_path_buf()
}

fn valid_version(path: &Path) -> Result<bool> {
    let manifest = path.join("manifest");
    if !manifest.is_file() {
        return Ok(false);
    }
    let bytes = fs::read(&manifest).map_err(|error| LauncherError::io(&manifest, error))?;
    if bytes.len() > 128 * 1024 {
        return Ok(false);
    }
    let mut rest = bytes.as_slice();
    let mut names = 0;
    while !rest.is_empty() {
        let Some((length, tail)) = rest.split_first_chunk::<4>() else {
            return Ok(false);
        };
        let length = u32::from_le_bytes(*length) as usize;
        let Some(name) = tail.get(..length) else {
            return Ok(false);
        };
        if std::str::from_utf8(name).is_err() {
            return Ok(false);
        }
        names += 1;
        rest = &tail[length..];
    }
    Ok(names > 2 && (0..names - 2).all(|index| path.join(index.to_string()).is_file()))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temporary(name: &str) -> PathBuf {
        let path =
            std::env::temp_dir().join(format!("sen614-xmem-saves-{}-{name}", std::process::id()));
        let _ = fs::remove_dir_all(&path);
        fs::create_dir_all(&path).unwrap();
        path
    }

    #[test]
    fn native_root_title_and_saves_select_same_data_directory() {
        let root = temporary("native");
        let version = root.join("7952987A/saves/0009000000000001/default/slot~abcd/v1");
        fs::create_dir_all(&version).unwrap();
        let mut manifest = Vec::new();
        for name in ["slot", "Slot", "progress"] {
            manifest.extend_from_slice(&(name.len() as u32).to_le_bytes());
            manifest.extend_from_slice(name.as_bytes());
        }
        fs::write(version.join("manifest"), &manifest).unwrap();
        fs::write(version.join("0"), "existing-save").unwrap();
        for selected in [
            root.clone(),
            root.join("7952987A"),
            root.join("7952987A/saves"),
            root.join("7952987A/saves/0009000000000001"),
            root.join("7952987A/saves/0009000000000001/default/slot~abcd/v1"),
        ] {
            assert_eq!(validate(&selected, 0x7952_987A).unwrap(), root);
        }
        assert!(validate(&root, 0x1234_5678).is_err());
        let unrelated = root.join("7952987A/temp");
        fs::create_dir_all(&unrelated).unwrap();
        assert!(validate(&unrelated, 0x7952_987A).is_err());
        fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn legacy_blob_layout_is_accepted_and_unrelated_folders_are_rejected() {
        let root = temporary("legacy");
        assert!(validate(&root, 0x7952_987A).is_err());
        let container = root.join("7952987A/saves/0009000000000001/default/slot");
        fs::create_dir_all(&container).unwrap();
        fs::write(container.join("progress"), "legacy-save").unwrap();
        assert_eq!(validate(&root, 0x7952_987A).unwrap(), root);
        fs::remove_dir_all(&root).unwrap();
    }
}
