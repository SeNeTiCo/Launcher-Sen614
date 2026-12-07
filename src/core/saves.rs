//! Native XMEM data layout, as used by run.rs and modules/xgamesave.rs upstream.
use crate::{
    error::{LauncherError, Result},
    models::updates::require,
    services::signatures,
};
use std::{
    fs,
    path::{Path, PathBuf},
};

/// Accept the data root, its title directory, or that title's saves directory.
/// Return the data root because victory.exe appends <TITLE_ID>/saves itself.
pub fn validate(selected: &Path, title_id: u32) -> Result<PathBuf> {
    let selected = fs::canonicalize(selected).map_err(|e| LauncherError::io(selected, e))?;
    let text = selected
        .to_str()
        .ok_or_else(|| LauncherError::Validation("Pasta de save precisa ser UTF-8".into()))?;
    require(
        !text.chars().any(char::is_control) && !text.contains('\\'),
        "Caminho da pasta de save incompatível com Wine",
    )?;
    let title = format!("{title_id:08X}");
    let root = if selected.file_name().is_some_and(|n| n == "saves")
        && selected
            .parent()
            .and_then(Path::file_name)
            .is_some_and(|n| n == title.as_str())
    {
        selected.parent().and_then(Path::parent)
    } else if selected.file_name().is_some_and(|n| n == title.as_str()) {
        selected.parent()
    } else {
        Some(selected.as_path())
    }
    .ok_or_else(|| LauncherError::Validation("Pasta de dados do save ausente".into()))?;
    // The supported XMEM runtime uses this local user's XUID.
    let user = root.join(&title).join("saves/0009000000000001");
    require(
        user.is_dir(),
        &format!(
            "Selecione uma pasta data com {title}/saves/0009000000000001, a pasta {title} ou sua pasta saves"
        ),
    )?;
    for provider in directories(&user)? {
        for container in directories(&provider)? {
            // XMEM also migrates the older one-file-per-blob layout when opened.
            if !container
                .file_name()
                .is_some_and(|n| n.to_string_lossy().contains('~'))
            {
                for entry in
                    fs::read_dir(&container).map_err(|e| LauncherError::io(&container, e))?
                {
                    let entry = entry.map_err(|e| LauncherError::io(&container, e))?;
                    let name = entry.file_name();
                    if entry.file_type().is_ok_and(|t| t.is_file())
                        && !name.to_string_lossy().contains('.')
                    {
                        return Ok(root.to_path_buf());
                    }
                }
            }
            for version in directories(&container)? {
                let name = version.file_name().unwrap().to_string_lossy();
                if name
                    .strip_prefix('v')
                    .and_then(|n| n.parse::<u64>().ok())
                    .is_some_and(|n| n > 0 && name == format!("v{n}"))
                    && valid_version(&version)?
                {
                    return Ok(root.to_path_buf());
                }
            }
        }
    }
    Err(LauncherError::Validation("Nenhum save XMEM válido encontrado para este jogo. Preserve toda a estrutura da pasta saves, incluindo manifest e os arquivos de dados.".into()))
}

fn directories(path: &Path) -> Result<Vec<PathBuf>> {
    fs::read_dir(path)
        .map_err(|e| LauncherError::io(path, e))?
        .map(|entry| {
            let entry = entry.map_err(|e| LauncherError::io(path, e))?;
            Ok(entry
                .file_type()
                .map_err(|e| LauncherError::io(entry.path(), e))?
                .is_dir()
                .then(|| entry.path()))
        })
        .filter_map(|entry: Result<Option<PathBuf>>| entry.transpose())
        .collect()
}

fn valid_version(path: &Path) -> Result<bool> {
    let manifest = path.join("manifest");
    if !manifest.is_file() {
        return Ok(false);
    }
    let bytes = signatures::read(&manifest, 128 * 1024)?;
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
    Ok(names > 2 && (0..names - 2).all(|i| path.join(i.to_string()).is_file()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support;

    #[test]
    fn native_root_title_and_saves_select_same_data_directory_without_copying() {
        let temp = test_support::temporary();
        let version = temp
            .0
            .join("7952987A/saves/0009000000000001/default/slot~abcd/v1");
        fs::create_dir_all(&version).unwrap();
        let mut manifest = Vec::new();
        for name in ["slot", "Slot", "progress"] {
            manifest.extend_from_slice(&(name.len() as u32).to_le_bytes());
            manifest.extend_from_slice(name.as_bytes());
        }
        fs::write(version.join("manifest"), &manifest).unwrap();
        fs::write(version.join("0"), "existing-save").unwrap();
        for selected in [
            &temp.0,
            &temp.0.join("7952987A"),
            &temp.0.join("7952987A/saves"),
        ] {
            assert_eq!(validate(selected, 0x7952987A).unwrap(), temp.0);
        }
        assert!(validate(&temp.0, 0x12345678).is_err());
        fs::remove_file(version.join("0")).unwrap();
        assert!(validate(&temp.0, 0x7952987A).is_err());
        fs::write(version.join("manifest"), [255, 255, 255, 255]).unwrap();
        assert!(validate(&temp.0, 0x7952987A).is_err());
    }

    #[test]
    fn legacy_blob_layout_is_accepted_and_unrelated_folders_are_rejected() {
        let temp = test_support::temporary();
        assert!(validate(&temp.0, 0x7952987A).is_err());
        let container = temp.0.join("7952987A/saves/0009000000000001/default/slot");
        fs::create_dir_all(&container).unwrap();
        fs::write(container.join("progress"), "legacy-save").unwrap();
        assert_eq!(validate(&temp.0, 0x7952987A).unwrap(), temp.0);
        assert_eq!(
            fs::read_to_string(container.join("progress")).unwrap(),
            "legacy-save"
        );
    }
}
