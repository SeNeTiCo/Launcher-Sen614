use std::{
    ffi::OsString,
    fs::File,
    io::Read,
    path::{Path, PathBuf},
    process::Command,
};

use sen614_core::{
    error::{LauncherError, Result},
    services::{processes, storage},
};
use serde::{Deserialize, Serialize};

use super::super::ConsoleProfile;
use super::profiles::{FrameGeneration, GraphicsSettings, validate_setting};

pub const INITIAL_XMEM_COMMIT: &str = "b581f7e0a8086158953a64068ba29305d5450d68";
pub const UPSTREAM_ORIGIN: &str = "https://github.com/lobomfz/VIctory-xmem";
pub const BASE_PROTON: &str = "GE-Proton11-16-x86_64";
pub const BASE_XMEM: &str = "6d35379e9622b490ffcd1ff6b77da212c4554aa5";
pub const EXE: &str = "target/x86_64-pc-windows-msvc/release/victory.exe";
pub const SETUP_STEPS: [&str; 8] = [
    "sdk", "dlls", "mesa", "vkd3d", "wine", "prefix", "victory", "fsr4",
];
pub const MAX_CONFIG_BYTES: usize = 64 * 1024;
pub const MAX_RUN_CONF_BYTES: usize = 64 * 1024;
pub const CONFIG_SCHEMA_VERSION: u32 = 1;
pub const VERSION_STATE_SCHEMA: u32 = 1;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RunMode {
    Shaders,
    Warm,
    Play,
}

impl RunMode {
    pub fn name(self) -> &'static str {
        match self {
            Self::Shaders => "shaders",
            Self::Warm => "warm",
            Self::Play => "play",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Game {
    pub directory: PathBuf,
    pub title_id: u32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LaunchSpec {
    pub program: OsString,
    pub args: Vec<OsString>,
    pub env: Vec<(OsString, OsString)>,
    pub env_remove: Vec<OsString>,
    pub cwd: PathBuf,
}

impl LaunchSpec {
    pub fn arg(&mut self, value: impl Into<OsString>) {
        self.args.push(value.into());
    }

    pub fn set_env(&mut self, key: impl Into<OsString>, value: impl Into<OsString>) {
        let key = key.into();
        let value = value.into();
        if let Some(entry) = self.env.iter_mut().find(|(k, _)| *k == key) {
            entry.1 = value;
        } else {
            self.env.push((key, value));
        }
    }

    pub fn env_value(&self, key: &str) -> Option<String> {
        self.env
            .iter()
            .find(|(k, _)| k == key)
            .and_then(|(_, value)| value.to_str().map(str::to_owned))
    }

    pub fn to_command(&self, inside_flatpak: bool) -> Command {
        if inside_flatpak {
            let mut command = processes::command("/usr/bin/flatpak-spawn");
            command.arg("--host").arg("/usr/bin/env");
            for key in &self.env_remove {
                command.arg("-u").arg(key);
            }
            for (key, value) in &self.env {
                let mut pair = OsString::from(key);
                pair.push("=");
                pair.push(value);
                command.arg(pair);
            }
            command
                .arg("/usr/bin/bash")
                .args(["-c", "cd -- \"$1\" && shift && exec \"$@\"", "sen614-cwd"])
                .arg(&self.cwd)
                .arg(&self.program)
                .args(&self.args);
            return command;
        }
        let mut command = processes::command(&self.program);
        command.args(&self.args).current_dir(&self.cwd);
        for (key, value) in &self.env {
            command.env(key, value);
        }
        for key in &self.env_remove {
            command.env_remove(key);
        }
        command
    }
}

pub fn windows_path(path: &Path) -> Result<String> {
    let text = path
        .to_str()
        .ok_or_else(|| LauncherError::Validation("Caminho deve ser UTF-8".into()))?;
    if text.contains('\\') || text.chars().any(char::is_control) {
        return Err(LauncherError::Validation(
            "Caminho contém caractere incompatível com Wine".into(),
        ));
    }
    Ok(format!("Z:{}", text.replace('/', "\\")))
}

pub fn shell_quote(value: &str) -> String {
    format!("'{}'", value.replace('\'', "'\\''"))
}

pub fn build_base_spec_with(
    root: &Path,
    checkout: &Path,
    game: &Game,
    config: &XmemConfig,
    mode: RunMode,
    pid: u32,
    mangohud_available: bool,
) -> Result<LaunchSpec> {
    config.validate()?;
    let default_data = root.join("data");
    let data = config
        .save_data_directory
        .as_deref()
        .unwrap_or(&default_data);
    let mut spec = LaunchSpec {
        program: "/usr/bin/bash".into(),
        args: vec![checkout.join("run.sh").into_os_string(), mode.name().into()],
        env: vec![
            (
                "PROTON".into(),
                root.join("runtimes").join(BASE_PROTON).into_os_string(),
            ),
            (
                "CARGO_HOME".into(),
                root.join("toolchains/cargo").into_os_string(),
            ),
            (
                "RUSTUP_HOME".into(),
                root.join("toolchains/rustup").into_os_string(),
            ),
            ("UM_LAUNCHER_PID".into(), pid.to_string().into()),
        ],
        env_remove: vec!["RUST_LOG".into()],
        cwd: checkout.to_path_buf(),
    };
    for argument in config.graphics.operational_arguments() {
        spec.arg(argument);
    }
    spec.arg(format!("CONSOLE={}", config.console_profile().as_arg()));
    spec.arg(format!("VICTORY_DATA_DIR={}", windows_path(data)?));
    spec.arg(format!(
        "VICTORY_GAME_DIR={}",
        windows_path(&game.directory)?
    ));
    if mode == RunMode::Play && config.mangohud_total_fps {
        if mangohud_available {
            spec.set_env("MANGOHUD", "1");
            spec.set_env("MANGOHUD_CONFIG", "read_cfg,fps,position=top-right");
        } else {
            spec.set_env("MANGOHUD", "0");
        }
    }
    Ok(spec)
}

pub fn build_base_spec(
    root: &Path,
    checkout: &Path,
    game: &Game,
    config: &XmemConfig,
    mode: RunMode,
    mangohud_available: bool,
) -> Result<LaunchSpec> {
    build_base_spec_with(
        root,
        checkout,
        game,
        config,
        mode,
        std::process::id(),
        mangohud_available,
    )
}

pub fn protect_game(game_directory: &Path, base: LaunchSpec) -> LaunchSpec {
    let mut args = vec![
        "--user".into(),
        "--map-current-user".into(),
        "--keep-caps".into(),
        "--mount".into(),
        "--propagation".into(),
        "private".into(),
        "--".into(),
        "/usr/bin/bash".into(),
        "-euc".into(),
        r#"
        /usr/bin/mount -o rbind,ro=recursive -- "$1" "$1"
        options=$(/usr/bin/findmnt -n -o VFS-OPTIONS --target "$1")
        case ",$options," in *,ro,*) ;; *) exit 1 ;; esac
        printf 'Jogo montado somente para leitura: %s\n' "$options"
        shift
        exec /usr/bin/setpriv --bounding-set=-all --inh-caps=-all --ambient-caps=-all --no-new-privs -- "$@"
        "#
        .into(),
        "sen614-game-read-only".into(),
        game_directory.as_os_str().to_os_string(),
        base.program.clone(),
    ];
    args.extend(base.args.iter().cloned());
    LaunchSpec {
        program: "/usr/bin/unshare".into(),
        args,
        env: base.env,
        env_remove: base.env_remove,
        cwd: base.cwd,
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct XmemConfig {
    pub schema_version: u32,
    pub game_directory: Option<PathBuf>,
    pub save_data_directory: Option<PathBuf>,
    pub active_profile_id: Option<u64>,
    pub mangohud_total_fps: bool,
    pub graphics: GraphicsSettings,
}

impl Default for XmemConfig {
    fn default() -> Self {
        Self {
            schema_version: CONFIG_SCHEMA_VERSION,
            game_directory: None,
            save_data_directory: None,
            active_profile_id: None,
            mangohud_total_fps: true,
            graphics: GraphicsSettings::default(),
        }
    }
}

impl XmemConfig {
    pub fn console_profile(&self) -> ConsoleProfile {
        match self.graphics.overrides.get("CONSOLE").map(String::as_str) {
            Some("series-s") => ConsoleProfile::SeriesS,
            _ => ConsoleProfile::SeriesX,
        }
    }

    /// Updates only the console profile and the hidden compatibility values
    /// required by the v1 validation rules. Other graphics options are kept
    /// untouched and remain controlled by the port's own menu.
    pub fn set_console_profile(&mut self, profile: ConsoleProfile) -> Result<()> {
        match profile {
            ConsoleProfile::SeriesX => {
                self.graphics
                    .overrides
                    .insert("CONSOLE".into(), "series-x".into());
            }
            ConsoleProfile::SeriesS => {
                self.graphics.frame_generation = FrameGeneration::Off;
                self.graphics
                    .overrides
                    .insert("VICTORY_FSR_4K".into(), String::new());
                self.graphics
                    .overrides
                    .insert("VICTORY_OUTPUT".into(), "1920x1080".into());
                self.graphics
                    .overrides
                    .insert("CONSOLE".into(), "series-s".into());
            }
        }
        self.validate()
    }

    pub fn validate(&self) -> Result<()> {
        if self.schema_version != CONFIG_SCHEMA_VERSION {
            return Err(LauncherError::UnsupportedSchema {
                found: self.schema_version,
                expected: CONFIG_SCHEMA_VERSION,
            });
        }
        self.graphics.validate()?;
        if self.save_data_directory.as_ref().is_some_and(|path| {
            !path.is_absolute()
                || path
                    .to_str()
                    .is_none_or(|text| text.chars().any(char::is_control) || text.contains('\\'))
        }) {
            return Err(LauncherError::Validation("Pasta de save inválida".into()));
        }
        if self
            .game_directory
            .as_ref()
            .is_some_and(|path| !path.is_absolute())
        {
            return Err(LauncherError::Validation("Pasta do jogo inválida".into()));
        }
        Ok(())
    }

    pub fn from_toml(text: &str) -> Result<Self> {
        if text.len() > MAX_CONFIG_BYTES {
            return Err(LauncherError::ConfigTooLarge(MAX_CONFIG_BYTES));
        }
        let config: Self = toml::from_str(text)?;
        config.validate()?;
        Ok(config)
    }

    pub fn to_toml(&self) -> Result<String> {
        self.validate()?;
        let text = toml::to_string_pretty(self)?;
        if text.len() > MAX_CONFIG_BYTES {
            return Err(LauncherError::ConfigTooLarge(MAX_CONFIG_BYTES));
        }
        Ok(text)
    }

    pub fn from_legacy(text: &str) -> Result<Self> {
        if text.len() > MAX_CONFIG_BYTES {
            return Err(LauncherError::ConfigTooLarge(MAX_CONFIG_BYTES));
        }
        #[derive(Default, Deserialize)]
        struct Legacy {
            game_directory: Option<PathBuf>,
            save_data_directory: Option<PathBuf>,
            active_profile_id: Option<u64>,
            mangohud_total_fps: Option<bool>,
            graphics: Option<GraphicsSettings>,
        }
        let legacy: Legacy = toml::from_str(text)?;
        let config = Self {
            schema_version: CONFIG_SCHEMA_VERSION,
            game_directory: legacy.game_directory,
            save_data_directory: legacy.save_data_directory,
            active_profile_id: legacy.active_profile_id,
            mangohud_total_fps: legacy.mangohud_total_fps.unwrap_or(true),
            graphics: legacy.graphics.unwrap_or_default(),
        };
        config.validate()?;
        Ok(config)
    }

    pub fn load(path: &Path, legacy_root: Option<&Path>) -> Result<Self> {
        match File::open(path) {
            Ok(file) => {
                let mut text = String::new();
                let mut reader = file.take((MAX_CONFIG_BYTES + 1) as u64);
                reader
                    .read_to_string(&mut text)
                    .map_err(|error| LauncherError::io(path, error))?;
                Self::from_toml(&text)
            }
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
                if let Some(root) = legacy_root {
                    let legacy = root.join("config.toml");
                    if let Ok(text) = std::fs::read_to_string(&legacy)
                        && let Ok(config) = Self::from_legacy(&text)
                    {
                        return Ok(config);
                    }
                }
                Ok(Self::default())
            }
            Err(error) => Err(LauncherError::io(path, error)),
        }
    }

    pub fn save(&self, path: &Path) -> Result<()> {
        let text = self.to_toml()?;
        storage::write_text(path, &text)
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct InstalledVersion {
    pub commit: String,
    pub sequence: u64,
    pub manifest_digest: Option<String>,
}

impl InstalledVersion {
    pub fn initial() -> Self {
        Self {
            commit: INITIAL_XMEM_COMMIT.into(),
            sequence: 0,
            manifest_digest: None,
        }
    }

    pub fn validate(&self) -> Result<()> {
        if self.commit.len() != 40 || !self.commit.bytes().all(|b| b.is_ascii_hexdigit()) {
            return Err(LauncherError::Validation(
                "Commit de versão local inválido".into(),
            ));
        }
        match &self.manifest_digest {
            None if self.sequence == 0 => Ok(()),
            Some(digest) if digest.len() == 64 && digest.bytes().all(|b| b.is_ascii_hexdigit()) => {
                Ok(())
            }
            _ => Err(LauncherError::Validation(
                "Referência de aprovação inválida".into(),
            )),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct VersionState {
    pub schema_version: u32,
    pub current: InstalledVersion,
    pub previous: Option<InstalledVersion>,
    pub highest_revision: u64,
    pub highest_manifest_digest: Option<String>,
    pub highest_sequence: u64,
    pub highest_commit: Option<String>,
}

impl VersionState {
    pub fn initial() -> Self {
        Self {
            schema_version: VERSION_STATE_SCHEMA,
            current: InstalledVersion::initial(),
            previous: None,
            highest_revision: 0,
            highest_manifest_digest: None,
            highest_sequence: 0,
            highest_commit: None,
        }
    }

    pub fn validate(&self) -> Result<()> {
        if self.schema_version != VERSION_STATE_SCHEMA {
            return Err(LauncherError::Validation(
                "Estado de versões incompatível".into(),
            ));
        }
        self.current.validate()?;
        if let Some(previous) = &self.previous {
            previous.validate()?;
            if previous.commit == self.current.commit {
                return Err(LauncherError::Validation(
                    "Versões ativa e anterior duplicadas".into(),
                ));
            }
        }
        if self.highest_sequence < self.current.sequence
            || self
                .previous
                .as_ref()
                .is_some_and(|previous| self.highest_sequence < previous.sequence)
        {
            return Err(LauncherError::Validation(
                "Sequência local inconsistente".into(),
            ));
        }
        Ok(())
    }

    pub fn activate(&mut self, version: InstalledVersion) -> Result<()> {
        version.validate()?;
        if version.commit == self.current.commit {
            return Err(LauncherError::Validation("Versão já está ativa".into()));
        }
        self.previous = Some(self.current.clone());
        self.current = version;
        self.validate()
    }

    pub fn rollback(&mut self) -> Result<()> {
        let previous = self.previous.take().ok_or_else(|| {
            LauncherError::Validation("Nenhuma versão anterior disponível".into())
        })?;
        self.previous = Some(std::mem::replace(&mut self.current, previous));
        self.validate()
    }
}

#[derive(Debug, Deserialize)]
struct InstallationRecord {
    schema_version: u32,
    commit: String,
    ready: bool,
}

pub fn checkout(root: &Path, version: &InstalledVersion) -> PathBuf {
    root.join("versions").join(&version.commit)
}

pub fn load_version_state(root: &Path) -> Result<VersionState> {
    let path = root.join("version-state.toml");
    match std::fs::read_to_string(&path) {
        Ok(text) => {
            if text.len() > 65536 {
                return Err(LauncherError::Validation(
                    "Estado de versões excede o limite".into(),
                ));
            }
            let state: VersionState = toml::from_str(&text)?;
            state.validate()?;
            Ok(state)
        }
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
            let record: InstallationRecord = toml::from_str(
                &std::fs::read_to_string(root.join("installation.toml"))
                    .map_err(|error| LauncherError::io(root.join("installation.toml"), error))?,
            )?;
            if !(record.schema_version == 1 && record.ready && record.commit == INITIAL_XMEM_COMMIT)
            {
                return Err(LauncherError::Validation(
                    "A instalação inicial ainda não foi concluída".into(),
                ));
            }
            Ok(VersionState::initial())
        }
        Err(error) => Err(LauncherError::io(path, error)),
    }
}

pub fn save_version_state(root: &Path, state: &VersionState) -> Result<()> {
    state.validate()?;
    storage::write_text(
        &root.join("version-state.toml"),
        &toml::to_string_pretty(state)?,
    )
}

fn read_config_text(path: &Path) -> Result<String> {
    let mut text = String::new();
    File::open(path)
        .map_err(|error| LauncherError::io(path, error))?
        .take((MAX_RUN_CONF_BYTES + 1) as u64)
        .read_to_string(&mut text)
        .map_err(|error| LauncherError::io(path, error))?;
    if text.len() > MAX_RUN_CONF_BYTES {
        return Err(LauncherError::Validation(format!(
            "Arquivo excede 64 KiB: {}",
            path.display()
        )));
    }
    Ok(text)
}

pub fn configuration_text(
    previous: &str,
    definitions: &str,
    game: Option<&Game>,
) -> Result<String> {
    let mut lines = Vec::new();
    for line in previous.lines() {
        if line.starts_with("GAME=") {
            continue;
        }
        if !line.trim().is_empty() && !line.trim_start().starts_with('#') {
            let (name, value) = line.split_once('=').ok_or_else(|| {
                LauncherError::Validation("run.conf contém instrução não suportada".into())
            })?;
            if !definitions
                .lines()
                .any(|entry| entry.starts_with(&format!("{name}=")))
                || !value
                    .chars()
                    .all(|c| c.is_ascii_alphanumeric() || "._-".contains(c))
            {
                return Err(LauncherError::Validation(
                    "run.conf deve conter somente configurações suportadas".into(),
                ));
            }
        }
        lines.push(line.to_string());
    }
    if let Some(game) = game {
        let directory = game
            .directory
            .to_str()
            .ok_or_else(|| LauncherError::Validation("Caminho do jogo deve ser UTF-8".into()))?;
        lines.push(format!("GAME={}", shell_quote(directory)));
    }
    Ok(lines.join("\n") + "\n")
}

pub fn configure_run_conf(checkout: &Path, game: &Game) -> Result<()> {
    let path = checkout.join("run.conf");
    let previous = match read_config_text(&path) {
        Ok(text) => text,
        Err(LauncherError::Io { source, .. }) if source.kind() == std::io::ErrorKind::NotFound => {
            String::new()
        }
        Err(error) => return Err(error),
    };
    let definitions = read_config_text(&checkout.join("run.conf.default"))?;
    let text = configuration_text(&previous, &definitions, Some(game))?;
    storage::write_text(&path, &text)
}

pub fn migrate_run_conf(from: &Path, to: &Path) -> Result<()> {
    let previous = match read_config_text(&from.join("run.conf")) {
        Ok(text) => text,
        Err(LauncherError::Io { source, .. }) if source.kind() == std::io::ErrorKind::NotFound => {
            String::new()
        }
        Err(error) => return Err(error),
    };
    let definitions = read_config_text(&to.join("run.conf.default"))?;
    let text = configuration_text(&previous, &definitions, None)?;
    storage::write_text(&to.join("run.conf"), &text)
}

pub fn validate_config_settings(config: &XmemConfig) -> Result<()> {
    for (key, value) in &config.graphics.overrides {
        validate_setting(key, value)?;
    }
    config.graphics.validate()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_game() -> Game {
        Game {
            directory: "/tmp/game dir/ ação".into(),
            title_id: 0x7952_987A,
        }
    }

    #[test]
    fn contract_command_matches_v1_arguments_environment_and_cwd() {
        let root = Path::new("/tmp/launcher");
        let checkout = Path::new("/tmp/port");
        let game = Game {
            directory: "/tmp/game".into(),
            title_id: 0x7952_987A,
        };
        let mut config = XmemConfig {
            save_data_directory: Some("/tmp/save existente".into()),
            ..XmemConfig::default()
        };
        config
            .graphics
            .overrides
            .insert("VICTORY_LOG".into(), "warn".into());
        let spec = build_base_spec_with(root, checkout, &game, &config, RunMode::Play, 4242, false)
            .unwrap();
        assert_eq!(spec.program, "/usr/bin/bash");
        let args: Vec<_> = spec
            .args
            .iter()
            .map(|arg| arg.to_string_lossy().into_owned())
            .collect();
        assert_eq!(
            args,
            [
                "/tmp/port/run.sh",
                "play",
                "VICTORY_LOG=warn",
                "CONSOLE=series-x",
                "VICTORY_DATA_DIR=Z:\\tmp\\save existente",
                "VICTORY_GAME_DIR=Z:\\tmp\\game"
            ]
        );
        assert_eq!(spec.cwd, Path::new("/tmp/port"));
        assert_eq!(
            spec.env_value("PROTON").unwrap(),
            "/tmp/launcher/runtimes/GE-Proton11-16-x86_64"
        );
        assert_eq!(
            spec.env_value("CARGO_HOME").unwrap(),
            "/tmp/launcher/toolchains/cargo"
        );
        assert_eq!(
            spec.env_value("RUSTUP_HOME").unwrap(),
            "/tmp/launcher/toolchains/rustup"
        );
        assert_eq!(spec.env_value("UM_LAUNCHER_PID").unwrap(), "4242");
        assert_eq!(spec.env_value("MANGOHUD").unwrap(), "0");
        assert!(spec.env_remove.contains(&OsString::from("RUST_LOG")));
    }

    #[test]
    fn protect_game_wraps_with_read_only_namespace_and_keeps_environment() {
        let game = sample_game();
        let base = build_base_spec_with(
            Path::new("/root"),
            Path::new("/checkout"),
            &game,
            &XmemConfig::default(),
            RunMode::Play,
            77,
            true,
        )
        .unwrap();
        let protected = protect_game(&game.directory, base.clone());
        assert_eq!(protected.program, "/usr/bin/unshare");
        let args: Vec<_> = protected
            .args
            .iter()
            .map(|arg| arg.to_string_lossy().into_owned())
            .collect();
        assert_eq!(args[0], "--user");
        assert_eq!(args[1], "--map-current-user");
        assert_eq!(args[2], "--keep-caps");
        assert_eq!(args[3], "--mount");
        assert_eq!(args[4], "--propagation");
        assert_eq!(args[5], "private");
        assert_eq!(args[6], "--");
        assert_eq!(args[7], "/usr/bin/bash");
        assert_eq!(args[8], "-euc");
        assert!(args[9].contains("/usr/bin/mount -o rbind,ro=recursive"));
        assert_eq!(args[10], "sen614-game-read-only");
        assert_eq!(args[11], "/tmp/game dir/ ação");
        assert_eq!(args[12], "/usr/bin/bash");
        assert_eq!(args[13], "/checkout/run.sh");
        assert_eq!(args[14], "play");
        assert_eq!(args[15], "CONSOLE=series-x");
        assert_eq!(protected.env, base.env);
        assert_eq!(protected.env_remove, base.env_remove);
        assert_eq!(protected.cwd, base.cwd);
        assert_eq!(protected.env_value("MANGOHUD").unwrap(), "1");
        assert_eq!(
            protected.env_value("MANGOHUD_CONFIG").unwrap(),
            "read_cfg,fps,position=top-right"
        );
    }

    #[test]
    fn flatpak_wrapper_preserves_environment_removal_and_cwd() {
        let game = Game {
            directory: "/tmp/game".into(),
            title_id: 1,
        };
        let spec = protect_game(
            &game.directory,
            build_base_spec_with(
                Path::new("/root"),
                Path::new("/checkout"),
                &game,
                &XmemConfig::default(),
                RunMode::Play,
                10,
                false,
            )
            .unwrap(),
        );
        let command = spec.to_command(true);
        assert_eq!(command.get_program(), "/usr/bin/flatpak-spawn");
        let args: Vec<_> = command
            .get_args()
            .map(|arg| arg.to_string_lossy().into_owned())
            .collect();
        assert_eq!(args[0], "--host");
        assert_eq!(args[1], "/usr/bin/env");
        assert_eq!(args[2], "-u");
        assert_eq!(args[3], "RUST_LOG");
        assert!(
            args.iter()
                .any(|arg| arg == "PROTON=/root/runtimes/GE-Proton11-16-x86_64")
        );
        assert!(args.iter().any(|arg| arg == "UM_LAUNCHER_PID=10"));
        let bash_index = args.iter().position(|arg| arg == "/usr/bin/bash").unwrap();
        assert_eq!(args[bash_index + 1], "-c");
        assert_eq!(args[bash_index + 3], "sen614-cwd");
        assert_eq!(args[bash_index + 4], "/checkout");
        assert_eq!(args[bash_index + 5], "/usr/bin/unshare");
        assert_eq!(args[bash_index + 6], "--user");
    }

    #[test]
    fn console_profile_updates_command_and_series_s_compatibility_values() {
        let root = Path::new("/root");
        let checkout = Path::new("/checkout");
        let game = Game {
            directory: "/tmp/game".into(),
            title_id: 1,
        };
        let mut config = XmemConfig::default();
        config
            .graphics
            .overrides
            .insert("VICTORY_FULLSCREEN".into(), "1".into());
        config.set_console_profile(ConsoleProfile::SeriesS).unwrap();
        assert_eq!(config.console_profile(), ConsoleProfile::SeriesS);
        assert_eq!(
            config.graphics.overrides.get("VICTORY_FULLSCREEN").unwrap(),
            "1"
        );
        assert_eq!(config.graphics.effective("VICTORY_FSR_4K"), String::new());
        let spec =
            build_base_spec_with(root, checkout, &game, &config, RunMode::Play, 1, false).unwrap();
        let args: Vec<_> = spec
            .args
            .iter()
            .map(|arg| arg.to_string_lossy().into_owned())
            .collect();
        assert!(args.contains(&"CONSOLE=series-s".to_string()));
        config.set_console_profile(ConsoleProfile::SeriesX).unwrap();
        assert_eq!(config.console_profile(), ConsoleProfile::SeriesX);
        let spec =
            build_base_spec_with(root, checkout, &game, &config, RunMode::Play, 1, false).unwrap();
        let args: Vec<_> = spec
            .args
            .iter()
            .map(|arg| arg.to_string_lossy().into_owned())
            .collect();
        assert!(args.contains(&"CONSOLE=series-x".to_string()));
    }

    #[test]
    fn windows_path_and_run_conf_preserve_safe_settings_and_quote_game() {
        assert_eq!(
            windows_path(Path::new("/tmp/a b/c")).unwrap(),
            "Z:\\tmp\\a b\\c"
        );
        assert!(windows_path(Path::new("/tmp/a\\b")).is_err());
        let definitions = "KEEP_FREE=8192\nVICTORY_FIDELITYFX_FRAMEGEN=4\n";
        let previous = "# settings\nKEEP_FREE=4096\nGAME='/old'\n";
        let game = Game {
            directory: "/media/Jogos ' ação $(printf injected)".into(),
            title_id: 1,
        };
        let text = configuration_text(previous, definitions, Some(&game)).unwrap();
        assert!(text.contains("KEEP_FREE=4096"));
        assert_eq!(
            shell_quote(game.directory.to_str().unwrap()),
            "'/media/Jogos '\\'' ação $(printf injected)'"
        );
        assert!(configuration_text("KEEP_FREE=$(bad)\n", definitions, Some(&game)).is_err());
    }

    #[test]
    fn load_imports_legacy_config_without_writing_to_legacy() {
        let root =
            std::env::temp_dir().join(format!("sen614-xmem-config-import-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let legacy = root.join("legacy");
        std::fs::create_dir_all(&legacy).unwrap();
        let legacy_text = r#"
            game_directory = "/tmp/game"
            mangohud_total_fps = false
            [graphics]
            frame_generation = "off"
            preset = "medium"
        "#;
        std::fs::write(legacy.join("config.toml"), legacy_text).unwrap();
        let fusion_config = root.join("fusion/config.toml");
        let config = XmemConfig::load(&fusion_config, Some(&legacy)).unwrap();
        assert_eq!(
            config.game_directory.as_deref(),
            Some(Path::new("/tmp/game"))
        );
        assert!(!config.mangohud_total_fps);
        assert!(!fusion_config.exists());
        assert_eq!(
            std::fs::read_to_string(legacy.join("config.toml")).unwrap(),
            legacy_text
        );
        std::fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn legacy_config_is_imported_and_version_state_rolls_back() {
        let legacy = r#"
            schema_version = 1
            game_directory = "/tmp/game"
            save_data_directory = "/home/user/Downloads"
            mangohud_total_fps = true
            active_profile_id = 7

            [graphics]
            frame_generation = "machine_learning"
            preset = "high"

            [graphics.overrides]
            VICTORY_BVH_BUILDER = "1"
            VICTORY_FULLSCREEN = "1"
        "#;
        let config = XmemConfig::from_legacy(legacy).unwrap();
        assert_eq!(
            config.game_directory.as_deref(),
            Some(Path::new("/tmp/game"))
        );
        assert_eq!(
            config.save_data_directory.as_deref(),
            Some(Path::new("/home/user/Downloads"))
        );
        assert_eq!(
            config.graphics.preset,
            super::super::profiles::QualityPreset::High
        );
        assert_eq!(
            config.graphics.overrides.get("VICTORY_FULLSCREEN").unwrap(),
            "1"
        );

        let mut state = VersionState::initial();
        let next = InstalledVersion {
            commit: "a".repeat(40),
            sequence: 0,
            manifest_digest: None,
        };
        state.activate(next.clone()).unwrap();
        assert_eq!(state.current, next);
        assert_eq!(state.previous, Some(InstalledVersion::initial()));
        state.rollback().unwrap();
        assert_eq!(state.current, InstalledVersion::initial());
        assert_eq!(state.previous, Some(next));
    }
}
