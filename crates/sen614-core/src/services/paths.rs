use std::{
    path::{Path, PathBuf},
    sync::{OnceLock, RwLock},
};

fn configured_root() -> &'static RwLock<Option<PathBuf>> {
    static ROOT: OnceLock<RwLock<Option<PathBuf>>> = OnceLock::new();
    ROOT.get_or_init(|| RwLock::new(None))
}

/// Real user home. Inside Flatpak `HOME` still points to the user's home; only
/// the XDG directories are redirected to the sandbox, so we do not use
/// `XDG_DATA_HOME` for host-facing paths.
pub fn home() -> PathBuf {
    std::env::var_os("HOME")
        .map(PathBuf::from)
        .filter(|path| path.is_absolute())
        .unwrap_or_else(|| PathBuf::from("/tmp"))
}

pub fn default_data_root_for(home: &Path) -> PathBuf {
    home.join(".local/share/sen614")
}

pub fn default_data_root() -> PathBuf {
    default_data_root_for(&home())
}

pub fn set_data_root(root: Option<PathBuf>) {
    if let Ok(mut guard) = configured_root().write() {
        *guard = root.filter(|path| path.is_absolute());
    }
}

/// Root of data owned by the launcher (tools, radicle profile, ports source).
pub fn data_root() -> PathBuf {
    if let Ok(guard) = configured_root().read()
        && let Some(path) = guard.as_ref()
    {
        return path.clone();
    }
    default_data_root()
}

pub fn tools_dir() -> PathBuf {
    data_root().join("tools")
}

pub fn toolchains_dir() -> PathBuf {
    data_root().join("toolchains")
}

pub fn cargo_home() -> PathBuf {
    toolchains_dir().join("cargo")
}

pub fn rustup_home() -> PathBuf {
    toolchains_dir().join("rustup")
}

pub fn radicle_home() -> PathBuf {
    data_root().join("radicle")
}

pub fn ports_dir() -> PathBuf {
    data_root().join("ports")
}

pub fn logs_dir() -> PathBuf {
    data_root().join("logs")
}

pub fn downloads_dir() -> PathBuf {
    data_root().join("downloads")
}

pub fn config_path() -> PathBuf {
    default_data_root().join("config.toml")
}

/// Default `$XDG_DATA_HOME` on the host, passed to installers/launchers.
pub fn host_xdg_data_home() -> PathBuf {
    home().join(".local/share")
}
