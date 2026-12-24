use std::path::{Path, PathBuf};

pub fn home() -> PathBuf {
    sen614_core::services::paths::home()
}

pub fn data_root_for(home: &Path) -> PathBuf {
    home.join(".local/share/sen614-fusion")
}

pub fn data_root() -> PathBuf {
    data_root_for(&home())
}

pub fn config_path() -> PathBuf {
    data_root().join("config.toml")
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
