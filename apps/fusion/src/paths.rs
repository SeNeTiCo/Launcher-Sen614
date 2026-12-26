use std::{
    path::{Path, PathBuf},
    sync::{OnceLock, RwLock},
};

fn configured_root() -> &'static RwLock<Option<PathBuf>> {
    static ROOT: OnceLock<RwLock<Option<PathBuf>>> = OnceLock::new();
    ROOT.get_or_init(|| RwLock::new(None))
}

pub fn home() -> PathBuf {
    sen614_core::services::paths::home()
}

pub fn data_root_for(home: &Path) -> PathBuf {
    home.join(".local/share/sen614-fusion")
}

pub fn default_data_root() -> PathBuf {
    data_root_for(&home())
}

pub fn configure(root: Option<PathBuf>) {
    if let Ok(mut guard) = configured_root().write() {
        *guard = root.filter(|path| path.is_absolute());
    }
}

pub fn data_root() -> PathBuf {
    if let Ok(guard) = configured_root().read()
        && let Some(path) = guard.as_ref()
    {
        return path.clone();
    }
    default_data_root()
}

pub fn config_path() -> PathBuf {
    default_data_root().join("config.toml")
}

pub fn logs_dir() -> PathBuf {
    data_root().join("logs")
}

pub fn ports_dir() -> PathBuf {
    data_root().join("ports")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fusion_data_root_is_separate_from_hermes() {
        let root = data_root_for(Path::new("/home/test"));
        assert_eq!(root, Path::new("/home/test/.local/share/sen614-fusion"));
        assert_ne!(root, Path::new("/home/test/.local/share/sen614"));
        assert_eq!(root.join("logs"), logs_dir_for_test(&root));
    }

    fn logs_dir_for_test(root: &Path) -> PathBuf {
        root.join("logs")
    }
}
