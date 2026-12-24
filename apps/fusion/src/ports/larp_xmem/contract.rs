use std::{
    fs,
    path::{Path, PathBuf},
};

use sen614_core::{
    error::{LauncherError, Result},
    services::storage,
};
use serde::{Deserialize, Serialize};

use super::super::{ConsoleProfile, xmem::contract::LaunchSpec};

pub const VERSION: &str = "v1.3.1-linux-rc.4";
pub const COMMIT: &str = "8e011c6809c5e4c0c1b7277e6011064da3fc4e16";
pub const ZIP_NAME: &str = "larp-v1.3.1-linux-rc.4-linux-FULL.zip";
pub const ZIP_URL: &str = "https://github.com/larpcity/larp/releases/download/v1.3.1-linux-rc.4/larp-v1.3.1-linux-rc.4-linux-FULL.zip";
pub const ZIP_SHA256: &str = "563c92d63fa9481085730c0edcd50ebd93394a82161132ee13f04791655cb1ef";
pub const EXE_SHA256: &str = "3e8358c7160e8b40ca5086005ff1aa78611019a81aaf75048d2b7f04107fe45f";
pub const BASE_XMEM: &str = "6d35379e9622b490ffcd1ff6b77da212c4554aa5";
pub const BASE_PROTON: &str = "GE-Proton11-16-x86_64";
pub const SCRIPT: &str = include_str!("config/larpcity-launch.sh");
pub const MAX_CONFIG_BYTES: usize = 64 * 1024;
pub const MAX_STATE_BYTES: usize = 8192;

pub fn home(xmem_root: &Path) -> PathBuf {
    xmem_root.join("ports/larpcity")
}

pub fn config_path(xmem_root: &Path) -> PathBuf {
    home(xmem_root).join("config.toml")
}

pub fn state_path(xmem_root: &Path) -> PathBuf {
    home(xmem_root).join("versions.toml")
}

pub fn log_root(xmem_root: &Path) -> PathBuf {
    home(xmem_root).join("state")
}

#[derive(Debug, Clone, Deserialize, Serialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct Release {
    pub tag: String,
    pub executable_sha256: String,
}

impl Default for Release {
    fn default() -> Self {
        Self {
            tag: VERSION.into(),
            executable_sha256: EXE_SHA256.into(),
        }
    }
}

impl Release {
    pub fn validate(&self) -> Result<()> {
        if valid_tag(&self.tag) && valid_sha256(&self.executable_sha256) {
            Ok(())
        } else {
            Err(LauncherError::Validation(
                "Registro de versão do larp-xmem inválido".into(),
            ))
        }
    }
}

#[derive(Default, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct State {
    pub current: Release,
    pub previous: Option<Release>,
}

impl State {
    pub fn validate(&self) -> Result<()> {
        self.current.validate()?;
        if let Some(previous) = &self.previous {
            previous.validate()?;
            if previous.tag == self.current.tag {
                return Err(LauncherError::Validation(
                    "Versões ativa e anterior do larp-xmem duplicadas".into(),
                ));
            }
        }
        Ok(())
    }
}

pub fn valid_tag(tag: &str) -> bool {
    !tag.is_empty()
        && tag.len() <= 64
        && tag.starts_with('v')
        && tag
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-'))
}

pub fn valid_sha256(digest: &str) -> bool {
    digest.len() == 64 && digest.bytes().all(|byte| byte.is_ascii_hexdigit())
}

pub fn load_state(xmem_root: &Path) -> Result<State> {
    let path = state_path(xmem_root);
    match fs::read_to_string(&path) {
        Ok(text) => {
            if text.len() > MAX_STATE_BYTES {
                return Err(LauncherError::Validation(
                    "Estado de versões do larp-xmem excede o limite".into(),
                ));
            }
            let state: State = toml::from_str(&text)?;
            state.validate()?;
            Ok(state)
        }
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(State::default()),
        Err(error) => Err(LauncherError::io(path, error)),
    }
}

pub fn save_state(xmem_root: &Path, state: &State) -> Result<()> {
    state.validate()?;
    storage::write_text(&state_path(xmem_root), &toml::to_string_pretty(state)?)
}

#[derive(Default, Deserialize, Serialize)]
#[serde(default, deny_unknown_fields)]
pub struct Configuration {
    pub directory: Option<PathBuf>,
    pub save_directory: Option<PathBuf>,
    pub console: ConsoleProfile,
}

pub fn load_configuration(xmem_root: &Path) -> Result<Configuration> {
    let path = config_path(xmem_root);
    match fs::read_to_string(&path) {
        Ok(text) => {
            if text.len() > MAX_CONFIG_BYTES {
                return Err(LauncherError::ConfigTooLarge(MAX_CONFIG_BYTES));
            }
            Ok(toml::from_str(&text)?)
        }
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(Configuration::default()),
        Err(error) => Err(LauncherError::io(path, error)),
    }
}

pub fn save_configuration(xmem_root: &Path, config: &Configuration) -> Result<()> {
    let path = config_path(xmem_root);
    if path.is_file() {
        let backup = home(xmem_root).join("config.toml.launcher-backup");
        if !backup.exists() {
            fs::copy(&path, &backup).map_err(|error| LauncherError::io(&backup, error))?;
        }
    }
    storage::write_text(&path, &toml::to_string_pretty(config)?)
}

pub fn release_path(xmem_root: &Path, release: &Release) -> Result<PathBuf> {
    release.validate()?;
    Ok(home(xmem_root).join("versions").join(&release.tag))
}

pub fn package_path(xmem_root: &Path, release: &Release) -> Result<PathBuf> {
    Ok(release_path(xmem_root, release)?.join("Larp"))
}

pub fn selected_directory(xmem_root: &Path) -> Result<PathBuf> {
    if let Some(directory) = load_configuration(xmem_root)?.directory {
        return Ok(directory);
    }
    package_path(xmem_root, &load_state(xmem_root)?.current)
}

pub fn selected_save(xmem_root: &Path) -> Result<PathBuf> {
    Ok(load_configuration(xmem_root)?
        .save_directory
        .unwrap_or_else(|| log_root(xmem_root).join("data")))
}

pub fn prefix_for_proton(name: &str) -> String {
    if name == BASE_PROTON {
        "prefix".into()
    } else {
        format!("prefix-{name}")
    }
}

pub struct LaunchParams<'a> {
    pub xmem_root: &'a Path,
    pub package: &'a Path,
    pub state_dir: &'a Path,
    pub game_dir: &'a Path,
    pub compiler: &'a Path,
    pub proton_dir: &'a Path,
    pub mesa: &'a Path,
    pub prefix: &'a str,
    pub save_dir: &'a Path,
    pub console: ConsoleProfile,
}

pub fn build_launch_spec(params: LaunchParams<'_>) -> LaunchSpec {
    let mut args = vec![
        "--what=sleep:idle".into(),
        "--mode=block".into(),
        "--who=LarpCity RC.4".into(),
        "--why=Jogo em execução".into(),
        "/usr/bin/bash".into(),
        "-c".into(),
        SCRIPT.into(),
        "sen614-larpcity".into(),
        params.package.as_os_str().to_os_string(),
        params.state_dir.as_os_str().to_os_string(),
        params.game_dir.as_os_str().to_os_string(),
        params.compiler.as_os_str().to_os_string(),
        params.proton_dir.as_os_str().to_os_string(),
        params.mesa.as_os_str().to_os_string(),
        params.prefix.into(),
        params.save_dir.as_os_str().to_os_string(),
    ];
    if params.console == ConsoleProfile::SeriesS {
        args.push(ConsoleProfile::SeriesS.as_arg().into());
    }
    LaunchSpec {
        program: "/usr/bin/systemd-inhibit".into(),
        args,
        env: Vec::new(),
        env_remove: Vec::new(),
        cwd: home(params.xmem_root),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::ffi::OsString;

    fn temporary(name: &str) -> PathBuf {
        let path = std::env::temp_dir().join(format!(
            "sen614-larp-contract-{}-{name}",
            std::process::id()
        ));
        let _ = fs::remove_dir_all(&path);
        fs::create_dir_all(&path).unwrap();
        path
    }

    #[test]
    fn launch_spec_matches_v1_argument_contract() {
        let xmem_root = Path::new("/root/xmem");
        let spec = build_launch_spec(LaunchParams {
            xmem_root,
            package: Path::new("/root/xmem/ports/larpcity/versions/v1.3.1-linux-rc.4/Larp"),
            state_dir: Path::new("/root/xmem/ports/larpcity/state"),
            game_dir: Path::new("/games/gta vi"),
            compiler: Path::new("/root/xmem/versions/base/deps/d3dcompiler_47.dll"),
            proton_dir: Path::new("/root/xmem/runtimes/GE-Proton11-16-x86_64"),
            mesa: Path::new("/root/xmem/versions/base/deps/mesa-inst"),
            prefix: "prefix",
            save_dir: Path::new("/root/xmem/ports/larpcity/state/data"),
            console: ConsoleProfile::SeriesX,
        });
        assert_eq!(spec.program, OsString::from("/usr/bin/systemd-inhibit"));
        let args: Vec<_> = spec
            .args
            .iter()
            .map(|arg| arg.to_string_lossy().into_owned())
            .collect();
        assert_eq!(
            &args[..8],
            [
                "--what=sleep:idle",
                "--mode=block",
                "--who=LarpCity RC.4",
                "--why=Jogo em execução",
                "/usr/bin/bash",
                "-c",
                SCRIPT,
                "sen614-larpcity"
            ]
        );
        assert_eq!(
            &args[8..],
            [
                "/root/xmem/ports/larpcity/versions/v1.3.1-linux-rc.4/Larp",
                "/root/xmem/ports/larpcity/state",
                "/games/gta vi",
                "/root/xmem/versions/base/deps/d3dcompiler_47.dll",
                "/root/xmem/runtimes/GE-Proton11-16-x86_64",
                "/root/xmem/versions/base/deps/mesa-inst",
                "prefix",
                "/root/xmem/ports/larpcity/state/data",
            ]
        );
        assert_eq!(spec.cwd, Path::new("/root/xmem/ports/larpcity"));
        assert!(spec.env.is_empty());
        assert!(spec.env_remove.is_empty());
        assert!(SCRIPT.contains("--bind \"$saves\" /saves"));
        assert!(SCRIPT.contains("--setenv LARP_DSTORAGE_STAGING_MB 128"));
        assert!(SCRIPT.contains("exec /proton/bin/wine /port/bin/larp.exe run"));
        assert!(SCRIPT.contains("--setenv LARP_CONSOLE \"$console\""));
        assert!(SCRIPT.contains("console_args=(--console \"$LARP_CONSOLE\")"));
        assert!(SCRIPT.contains("\"${console_args[@]}\" --execute"));

        let series_s = build_launch_spec(LaunchParams {
            xmem_root,
            package: Path::new("/root/xmem/ports/larpcity/versions/v1.3.1-linux-rc.4/Larp"),
            state_dir: Path::new("/root/xmem/ports/larpcity/state"),
            game_dir: Path::new("/games/gta vi"),
            compiler: Path::new("/root/xmem/versions/base/deps/d3dcompiler_47.dll"),
            proton_dir: Path::new("/root/xmem/runtimes/GE-Proton11-16-x86_64"),
            mesa: Path::new("/root/xmem/versions/base/deps/mesa-inst"),
            prefix: "prefix",
            save_dir: Path::new("/root/xmem/ports/larpcity/state/data"),
            console: ConsoleProfile::SeriesS,
        });
        assert_eq!(series_s.args.last().unwrap(), &OsString::from("series-s"));
    }

    #[test]
    fn state_versions_and_config_backup_roundtrip() {
        let xmem_root = temporary("state");
        let state = load_state(&xmem_root).unwrap();
        assert_eq!(state.current, Release::default());
        assert!(state.previous.is_none());

        let mut state = state;
        let next = Release {
            tag: "v1.3.2-linux-rc.1".into(),
            executable_sha256: "a".repeat(64),
        };
        state.previous = Some(std::mem::replace(&mut state.current, next.clone()));
        save_state(&xmem_root, &state).unwrap();
        let loaded = load_state(&xmem_root).unwrap();
        assert_eq!(loaded.current, next);
        assert_eq!(loaded.previous.unwrap(), Release::default());

        let config = Configuration {
            directory: Some(PathBuf::from("/manual/Larp")),
            save_directory: Some(PathBuf::from("/saves")),
            console: ConsoleProfile::SeriesX,
        };
        save_configuration(&xmem_root, &config).unwrap();
        let text = fs::read_to_string(config_path(&xmem_root)).unwrap();
        assert!(text.contains("/manual/Larp"));
        save_configuration(
            &xmem_root,
            &Configuration {
                directory: None,
                save_directory: None,
                console: ConsoleProfile::SeriesS,
            },
        )
        .unwrap();
        assert_eq!(
            load_configuration(&xmem_root).unwrap().console,
            ConsoleProfile::SeriesS
        );
        let backup =
            fs::read_to_string(home(&xmem_root).join("config.toml.launcher-backup")).unwrap();
        assert_eq!(backup, text);
        assert_eq!(prefix_for_proton(BASE_PROTON), "prefix");
        assert_eq!(
            prefix_for_proton("GE-Proton11-17-x86_64"),
            "prefix-GE-Proton11-17-x86_64"
        );
        fs::remove_dir_all(&xmem_root).unwrap();
    }

    #[test]
    fn old_config_without_console_defaults_to_series_x() {
        let config: Configuration = toml::from_str("save_directory = \"/saves\"\n").unwrap();
        assert_eq!(config.console, ConsoleProfile::SeriesX);
        assert_eq!(config.save_directory.as_deref(), Some(Path::new("/saves")));
    }

    #[test]
    fn invalid_release_records_are_rejected() {
        assert!(valid_tag("v1.3.1-linux-rc.4"));
        assert!(!valid_tag("../../evil"));
        assert!(!valid_tag("1.0"));
        assert!(valid_sha256(&"a".repeat(64)));
        assert!(!valid_sha256("abc"));
    }
}
