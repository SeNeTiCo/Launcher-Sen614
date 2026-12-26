//! Native XMEM data layout, ported from v1 `core/saves.rs`.

use std::{
    fs,
    path::{Path, PathBuf},
};

use sen614_core::error::{LauncherError, Result};

/// Accepts any reasonable save folder layout:
/// - Native data root, `<TITLE_ID>`, `<TITLE_ID>/saves`, `<TITLE_ID>/saves/0009000000000001`,
///   or any subfolder inside that slot tree;
/// - Game folder containing `data/<TITLE_ID>/saves/0009000000000001` (or `game/data/...`);
/// - Direct slot variations without `saves/` or without `<TITLE_ID>/`, such as
///   `<TITLE_ID>/0009000000000001`, `<backup>/saves/0009000000000001`, or `0009000000000001`
///   directly (or a subfolder inside `0009000000000001`).
///
/// Returns the native data root when a `<root>/<TITLE_ID>/saves/0009000000000001` layout
/// exists, or the canonical `0009000000000001` slot directory for direct slot variations.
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
    let mut found_slot_dir = false;

    for root in native_root_candidates(&selected, &title) {
        if let Some(slot) = find_native_slot(&root, &title) {
            found_slot_dir = true;
            if has_valid_save(&slot)? {
                return Ok(root);
            }
        }
    }

    for slot in direct_slot_candidates(&selected, &title) {
        if !slot.is_dir() || belongs_to_other_title(&slot, &title) {
            continue;
        }
        found_slot_dir = true;
        if has_valid_save(&slot)? {
            return Ok(slot);
        }
    }

    if !found_slot_dir {
        return Err(LauncherError::Validation(format!(
            "Selecione a pasta de saves do jogo (a pasta data, {title}, saves ou 0009000000000001)"
        )));
    }
    Err(LauncherError::Validation(
        "Nenhum save XMEM válido encontrado para este jogo. Preserve toda a estrutura da pasta saves, incluindo manifest e os arquivos de dados.".into(),
    ))
}

fn find_child_ci(parent: &Path, expected: &str) -> Option<PathBuf> {
    let direct = parent.join(expected);
    if direct.is_dir() {
        return Some(direct);
    }
    let entries = fs::read_dir(parent).ok()?;
    for entry in entries.flatten() {
        if entry
            .file_name()
            .to_str()
            .is_some_and(|name| name.eq_ignore_ascii_case(expected))
            && entry.file_type().is_ok_and(|kind| kind.is_dir())
        {
            return Some(entry.path());
        }
    }
    None
}

fn find_native_slot(root: &Path, title: &str) -> Option<PathBuf> {
    let title_dir = find_child_ci(root, title)?;
    let saves_dir = find_child_ci(&title_dir, "saves")?;
    let slot = saves_dir.join("0009000000000001");
    slot.is_dir().then_some(slot)
}

fn push_unique(list: &mut Vec<PathBuf>, path: PathBuf) {
    if !list.contains(&path) {
        list.push(path);
    }
}

fn native_root_candidates(selected: &Path, title: &str) -> Vec<PathBuf> {
    let mut candidates = Vec::new();
    for ancestor in selected.ancestors() {
        if ancestor
            .file_name()
            .and_then(|name| name.to_str())
            .is_some_and(|name| name.eq_ignore_ascii_case(title))
        {
            let in_saves = find_child_ci(ancestor, "saves")
                .is_some_and(|saves| selected.starts_with(&saves));
            if (selected == ancestor || in_saves)
                && let Some(parent) = ancestor.parent()
            {
                push_unique(&mut candidates, parent.to_path_buf());
            }
        }
    }
    push_unique(&mut candidates, selected.to_path_buf());
    if let Some(data_dir) = find_child_ci(selected, "data") {
        push_unique(&mut candidates, data_dir);
    }
    if let Some(game_dir) = find_child_ci(selected, "game")
        && let Some(data_dir) = find_child_ci(&game_dir, "data")
    {
        push_unique(&mut candidates, data_dir);
    }
    candidates
}

fn direct_slot_candidates(selected: &Path, title: &str) -> Vec<PathBuf> {
    const SLOT: &str = "0009000000000001";
    let mut candidates = Vec::new();
    for ancestor in selected.ancestors() {
        if ancestor.file_name().and_then(|name| name.to_str()) == Some(SLOT) {
            push_unique(&mut candidates, ancestor.to_path_buf());
        }
    }
    push_unique(&mut candidates, selected.join(SLOT));
    if let Some(saves_dir) = find_child_ci(selected, "saves") {
        push_unique(&mut candidates, saves_dir.join(SLOT));
    }
    if let Some(title_dir) = find_child_ci(selected, title) {
        push_unique(&mut candidates, title_dir.join(SLOT));
    }
    if let Some(data_dir) = find_child_ci(selected, "data")
        && let Some(title_dir) = find_child_ci(&data_dir, title)
    {
        push_unique(&mut candidates, title_dir.join(SLOT));
    }
    candidates
}

fn is_hex_title_id(name: &str) -> bool {
    name.len() == 8 && name.bytes().all(|byte| byte.is_ascii_hexdigit())
}

fn belongs_to_other_title(slot: &Path, title: &str) -> bool {
    for ancestor in slot.ancestors().skip(1).take(3) {
        if let Some(name) = ancestor.file_name().and_then(|name| name.to_str())
            && is_hex_title_id(name)
        {
            return !name.eq_ignore_ascii_case(title);
        }
    }
    false
}

fn has_valid_save(user: &Path) -> Result<bool> {
    for provider in directories(user)? {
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
                        return Ok(true);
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
                    return Ok(true);
                }
            }
        }
    }
    Ok(false)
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

    #[test]
    fn accepts_game_data_and_direct_slot_variations() {
        let root = temporary("variations");
        let game_data = root.join("game/data");
        let version = game_data.join("7952987A/saves/0009000000000001/default/slot~abcd/v1");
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
            root.join("game"),
            game_data.clone(),
            game_data.join("7952987A"),
        ] {
            assert_eq!(validate(&selected, 0x7952_987A).unwrap(), game_data);
        }

        // Direct slot without intermediate `saves/` directory: 7952987A/0009000000000001
        let no_saves_slot = root.join("no_saves/7952987A/0009000000000001");
        let no_saves_v1 = no_saves_slot.join("default/slot~abcd/v1");
        fs::create_dir_all(&no_saves_v1).unwrap();
        fs::write(no_saves_v1.join("manifest"), &manifest).unwrap();
        fs::write(no_saves_v1.join("0"), "existing-save").unwrap();
        for selected in [
            root.join("no_saves/7952987A"),
            no_saves_slot.clone(),
            no_saves_v1.clone(),
        ] {
            assert_eq!(validate(&selected, 0x7952_987A).unwrap(), no_saves_slot);
        }
        assert!(validate(&no_saves_slot, 0x1234_5678).is_err());

        // Backup folder without title ID parent: backup/saves/0009000000000001
        let backup_slot = root.join("backup/saves/0009000000000001");
        let backup_v1 = backup_slot.join("default/slot~abcd/v1");
        fs::create_dir_all(&backup_v1).unwrap();
        fs::write(backup_v1.join("manifest"), &manifest).unwrap();
        fs::write(backup_v1.join("0"), "existing-save").unwrap();
        for selected in [
            root.join("backup"),
            root.join("backup/saves"),
            backup_slot.clone(),
        ] {
            assert_eq!(validate(&selected, 0x7952_987A).unwrap(), backup_slot);
        }

        fs::remove_dir_all(&root).unwrap();
    }
}
