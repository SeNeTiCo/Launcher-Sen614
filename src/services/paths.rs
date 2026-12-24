use std::path::PathBuf;

/// Real user home. Inside Flatpak `HOME` still points to the user's home; only
/// the XDG directories are redirected to the sandbox, so we do not use
/// `XDG_DATA_HOME` for host-facing paths.
pub fn home() -> PathBuf {
    std::env::var_os("HOME")
        .map(PathBuf::from)
        .filter(|path| path.is_absolute())
        .unwrap_or_else(|| PathBuf::from("/tmp"))
}

/// Root of data owned by the launcher (tools, radicle profile, ports source).
pub fn data_root() -> PathBuf {
    home().join(".local/share/sen614")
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
    data_root().join("config.toml")
}

/// Default `$XDG_DATA_HOME` on the host, passed to installers/launchers.
pub fn host_xdg_data_home() -> PathBuf {
    home().join(".local/share")
}

/// Where PengVIn's own installer installs its binary.
pub fn pengvin_binary() -> PathBuf {
    host_xdg_data_home()
        .join("PengVIn")
        .join("current")
        .join("pengvin")
}
