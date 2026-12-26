use std::path::{Path, PathBuf};

use sen614_core::{
    error::{LauncherError, Result},
    services::storage,
};
use serde::{Deserialize, Serialize};

use crate::ports::ConsoleProfile;

// Official larp-more-better v0.8.1 release and package contract.
pub const REPO: &str = "larp-more-better/larp-more-better";
pub const VERSION: &str = "v0.8.1";
pub const RELEASE_VERSION: &str = "0.8.1";
pub const ASSET_NAME: &str = "LarpMoreBetter-0.8.1.zip";
pub const ASSET_URL: &str = "https://github.com/larp-more-better/larp-more-better/releases/download/v0.8.1/LarpMoreBetter-0.8.1.zip";
pub const ASSET_SIZE: u64 = 227_701_264;
pub const ASSET_SHA256: &str = "4366518eda1362ad040477a591da75699098dbb70355e000490974cc29d7c724";

pub const PACKAGE_ROOT: &str = "LarpMoreBetter-0.8.1";
pub const PACKAGE_FILE_COUNT: usize = 38;
pub const PACKAGE_UNCOMPRESSED_BYTES: u64 = 401_660_591;

pub const LAUNCHER_REL: &str = "larp-launcher.exe";
pub const EXE_REL: &str = "bin/larp.exe";
pub const ZEN5_EXE_REL: &str = "bin/larp-znver5.exe";
pub const BUILD_REL: &str = "bin/BUILD.txt";
pub const SHA256SUMS_REL: &str = "bin/SHA256SUMS.txt";
pub const VERSION_JSON_REL: &str = "bin/version.json";
pub const LICENSE_REL: &str = "bin/legal/LICENSE.txt";
pub const THIRD_PARTY_REL: &str = "bin/legal/THIRD-PARTY.txt";

pub const LAUNCHER_SHA256: &str =
    "1ec50381afcfe71178a49cf4d50ea440fb8c2d2cc5729ed33f763c30f5afd866";
pub const EXE_SHA256: &str = "b5c223483973cadf346830588501bda7d236e008aa8fbc70b55db7ea39efda3d";
pub const ZEN5_EXE_SHA256: &str =
    "cde07a26fa27976267251d26699509898adb6dcdcd6ea228aff314637f8909b7";

pub const ENGINE_COMMIT: &str = "ec5b73abe2899ad708eef8b95baaf36c93896a8f";
pub const LAUNCHER_COMMIT: &str = "258ed190c4ee86d00766a24101be700ad8bcd346";
pub const CACHE_EPOCH: &str = "v080-a";
pub const SHADER_HASH: &str = "1b3ed57b2809074f3ad7d4a28fca95720ed75ce97af8cacba46905224044d077";

pub const PORT_ID: &str = "larp_more_better";
pub const DISPLAY_NAME: &str = "larp-more-better";
pub const MAX_CONFIG_BYTES: usize = 64 * 1024;
pub const MAX_STATE_BYTES: usize = 8192;
pub const WINE_PREFIX: &str = "prefix-larp-more-better";

/// Required files inside the extracted package root.
pub const REQUIRED_FILES: &[&str] = &[
    LAUNCHER_REL,
    EXE_REL,
    ZEN5_EXE_REL,
    BUILD_REL,
    SHA256SUMS_REL,
    VERSION_JSON_REL,
    LICENSE_REL,
    THIRD_PARTY_REL,
    "bin/D3D12/D3D12Core.dll",
    "bin/SDL3.dll",
    "bin/fsr/amd_fidelityfx_loader_dx12.dll",
    "bin/msvcp140.dll",
    "bin/vcruntime140.dll",
    "bin/vcruntime140_1.dll",
];

// Sandbox paths used by the future launch wrapper. The game executable is
// validated by xmem::game and mounted read-only at /game.
pub const SANDBOX_PACKAGE: &str = "/port";
pub const SANDBOX_GAME: &str = "/game";
pub const SANDBOX_STATE: &str = "/state";
pub const SANDBOX_SAVES: &str = "/saves";
pub const SANDBOX_GAME_EXE: &str = r"Z:\game\game_scarlett_master.exe";
pub const SANDBOX_CONFIG: &str = r"Z:\state\lmb.toml";
pub const SANDBOX_PROGRESS: &str = r"Z:\state\logs\prewarm-progress.json";
pub const SANDBOX_CACHE: &str = r"Z:\state\cache";
pub const SANDBOX_DATA: &str = r"Z:\saves";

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

pub fn home(fusion_data_root: &Path) -> PathBuf {
    fusion_data_root.join("ports").join(PORT_ID)
}

pub fn config_path(home: &Path) -> PathBuf {
    home.join("config.toml")
}

pub fn state_path(home: &Path) -> PathBuf {
    home.join("versions.toml")
}

pub fn release_path(home: &Path, release: &Release) -> Result<PathBuf> {
    release.validate()?;
    Ok(home.join("versions").join(&release.tag))
}

pub fn package_root_for_tag(tag: &str) -> String {
    let version = tag.strip_prefix('v').unwrap_or(tag);
    format!("LarpMoreBetter-{version}")
}

pub fn package_path(home: &Path, release: &Release) -> Result<PathBuf> {
    Ok(release_path(home, release)?.join(package_root_for_tag(&release.tag)))
}

#[derive(Debug, Clone, Deserialize, Serialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct Release {
    pub tag: String,
    pub executable_sha256: String,
    #[serde(default)]
    pub znver5_sha256: Option<String>,
}

impl Default for Release {
    fn default() -> Self {
        Self {
            tag: VERSION.into(),
            executable_sha256: EXE_SHA256.into(),
            znver5_sha256: Some(ZEN5_EXE_SHA256.into()),
        }
    }
}

impl Release {
    pub fn validate(&self) -> Result<()> {
        if !valid_tag(&self.tag)
            || !valid_sha256(&self.executable_sha256)
            || self
                .znver5_sha256
                .as_deref()
                .is_some_and(|digest| !valid_sha256(digest))
        {
            return Err(LauncherError::Validation(
                "Registro de versão do larp-more-better inválido".into(),
            ));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Default, Deserialize, Serialize)]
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
                    "Versões ativa e anterior do larp-more-better duplicadas".into(),
                ));
            }
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Default, Deserialize, Serialize, PartialEq, Eq)]
#[serde(default, deny_unknown_fields)]
pub struct Configuration {
    /// Optional manual installation root containing bin/larp.exe.
    pub directory: Option<PathBuf>,
    /// Optional save root; empty uses home/state/data.
    pub save_directory: Option<PathBuf>,
    pub console: ConsoleProfile,
    /// Optional flag to skip the game's intro videos (LARP_SKIP_INTRO=1).
    pub skip_intro: bool,
}

pub fn load_state(home: &Path) -> Result<State> {
    let path = state_path(home);
    match std::fs::read_to_string(&path) {
        Ok(text) => {
            if text.len() > MAX_STATE_BYTES {
                return Err(LauncherError::Validation(
                    "Estado de versões do larp-more-better excede o limite".into(),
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

pub fn save_state(home: &Path, state: &State) -> Result<()> {
    state.validate()?;
    storage::write_text(&state_path(home), &toml::to_string_pretty(state)?)
}

pub fn load_configuration(home: &Path) -> Result<Configuration> {
    let path = config_path(home);
    match std::fs::read_to_string(&path) {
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

pub fn save_configuration(home: &Path, config: &Configuration) -> Result<()> {
    let path = config_path(home);
    if path.is_file() {
        let backup = home.join("config.toml.launcher-backup");
        if !backup.exists() {
            std::fs::copy(&path, &backup).map_err(|error| LauncherError::io(&backup, error))?;
        }
    }
    storage::write_text(&path, &toml::to_string_pretty(config)?)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CpuVariant {
    X86_64V3,
    Znver5,
}

impl CpuVariant {
    /// Reads the output of `bin/larp.exe cpu-variant` without reimplementing
    /// CPU feature detection. The v0.8.1 package ships only x86-64-v3 and
    /// znver5; `alderlake` and unknown answers use the universal build.
    pub fn from_larp_output(output: &str) -> Self {
        output
            .lines()
            .map(str::trim)
            .find_map(|line| match line {
                "znver5" => Some(Self::Znver5),
                "x86-64-v3" | "alderlake" => Some(Self::X86_64V3),
                _ => None,
            })
            .unwrap_or(Self::X86_64V3)
    }

    pub fn relative_exe(self) -> &'static str {
        match self {
            Self::X86_64V3 => EXE_REL,
            Self::Znver5 => ZEN5_EXE_REL,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EngineInvocation {
    pub relative_exe: &'static str,
    pub args: Vec<&'static str>,
    pub env: Vec<(&'static str, &'static str)>,
    pub cwd: &'static str,
}

/// Frozen engine contract for v0.8.1, taken from the upstream launcher
/// (`launcher/apps/larp-launcher/src/launch.rs::args_v07`) and the engine CLI.
/// Only path bootstrap variables are injected; all gameplay/graphics settings
/// travel in lmb.toml and are resolved by the engine itself.
pub fn engine_invocation(console: ConsoleProfile, variant: CpuVariant) -> EngineInvocation {
    EngineInvocation {
        relative_exe: variant.relative_exe(),
        args: vec![
            "run",
            SANDBOX_GAME_EXE,
            "--execute",
            "--console",
            console.as_arg(),
            "--config",
            SANDBOX_CONFIG,
            "--progress-file",
            SANDBOX_PROGRESS,
            "--",
        ],
        env: vec![
            ("LARP_CACHE_DIR", SANDBOX_CACHE),
            ("LARP_DATA_DIR", SANDBOX_DATA),
        ],
        cwd: SANDBOX_PACKAGE,
    }
}

/// Validates the build metadata embedded in `bin/BUILD.txt`.
pub fn validate_build_metadata(text: &str) -> Result<()> {
    let lines: Vec<&str> = text.lines().map(str::trim).collect();
    for expected in [
        "LarpMoreBetter 0.8.1 for Windows x64",
        "version=0.8.1",
        "config_schema=1",
        "cpu_variants=x86-64-v3,znver5",
        "larp-launcher.exe.sha256=1ec50381afcfe71178a49cf4d50ea440fb8c2d2cc5729ed33f763c30f5afd866",
        "bin/larp.exe.sha256=b5c223483973cadf346830588501bda7d236e008aa8fbc70b55db7ea39efda3d",
        "bin/larp-znver5.exe.sha256=cde07a26fa27976267251d26699509898adb6dcdcd6ea228aff314637f8909b7",
    ] {
        if !lines.contains(&expected) {
            return Err(LauncherError::Validation(format!(
                "Metadados do larp-more-better divergentes: {expected}"
            )));
        }
    }
    for expected in [
        format!("engine_commit={ENGINE_COMMIT}"),
        format!("launcher_commit={LAUNCHER_COMMIT}"),
    ] {
        if !lines.contains(&expected.as_str()) {
            return Err(LauncherError::Validation(format!(
                "Metadados do larp-more-better divergentes: {expected}"
            )));
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn release_pins_are_well_formed() {
        assert_eq!(REPO, "larp-more-better/larp-more-better");
        assert_eq!(VERSION, "v0.8.1");
        assert_eq!(ASSET_NAME, "LarpMoreBetter-0.8.1.zip");
        assert_eq!(ASSET_SIZE, 227_701_264);
        assert!(valid_sha256(ASSET_SHA256));
        assert!(valid_sha256(LAUNCHER_SHA256));
        assert!(valid_sha256(EXE_SHA256));
        assert!(valid_sha256(ZEN5_EXE_SHA256));
        assert!(valid_sha256(SHADER_HASH));
        assert!(valid_tag(VERSION));
        assert!(!valid_tag("../../evil"));
        assert!(!valid_tag("0.8.1"));
        assert_eq!(PACKAGE_FILE_COUNT, 38);
        assert_eq!(PACKAGE_UNCOMPRESSED_BYTES, 401_660_591);
        for required in REQUIRED_FILES {
            assert!(
                !required.starts_with('/') && !required.contains("..") && !required.contains('\\'),
                "{required}"
            );
        }
    }

    #[test]
    fn build_metadata_contract_accepts_official_and_rejects_changes() {
        let official = "LarpMoreBetter 0.8.1 for Windows x64\nversion=0.8.1\nbuild_date=2026-12-21T08:27:30Z\nengine_commit=ec5b73abe2899ad708eef8b95baaf36c93896a8f\nlauncher_commit=258ed190c4ee86d00766a24101be700ad8bcd346\ncpu_variants=x86-64-v3,znver5\nconfig_schema=1\nshader_replace_files=0\ndedup_saved_bytes=66463456\nsdk_layers_included=false\nlarp-launcher.exe.sha256=1ec50381afcfe71178a49cf4d50ea440fb8c2d2cc5729ed33f763c30f5afd866\nbin/larp.exe.sha256=b5c223483973cadf346830588501bda7d236e008aa8fbc70b55db7ea39efda3d\nbin/larp-znver5.exe.sha256=cde07a26fa27976267251d26699509898adb6dcdcd6ea228aff314637f8909b7\n";
        validate_build_metadata(official).unwrap();
        assert!(validate_build_metadata(&official.replace("0.8.1", "0.8.2")).is_err());
        assert!(
            validate_build_metadata(
                &official.replace("bin/larp.exe.sha256=b5", "bin/larp.exe.sha256=00")
            )
            .is_err()
        );
    }

    #[test]
    fn state_and_configuration_defaults_are_predictable() {
        let state = State::default();
        state.validate().unwrap();
        assert_eq!(state.current, Release::default());
        assert_eq!(state.current.tag, VERSION);
        assert_eq!(state.current.executable_sha256, EXE_SHA256);
        assert!(state.previous.is_none());

        let invalid = State {
            current: state.current.clone(),
            previous: Some(state.current.clone()),
        };
        assert!(invalid.validate().is_err());

        let config = Configuration::default();
        assert_eq!(config.console, ConsoleProfile::SeriesX);
        assert!(config.directory.is_none());
        assert!(config.save_directory.is_none());

        let old: Configuration = toml::from_str("save_directory = '/saves'").unwrap();
        assert_eq!(old.console, ConsoleProfile::SeriesX);
        assert_eq!(old.save_directory.as_deref(), Some(Path::new("/saves")));
    }

    #[test]
    fn paths_match_fusion_port_layout() {
        let data_root = Path::new("/home/user/.local/share/sen614-fusion");
        let port_home = home(data_root);
        assert_eq!(port_home, data_root.join("ports").join("larp_more_better"));
        assert_eq!(config_path(&port_home), port_home.join("config.toml"));
        assert_eq!(state_path(&port_home), port_home.join("versions.toml"));
        let release = Release::default();
        assert_eq!(
            package_path(&port_home, &release).unwrap(),
            port_home
                .join("versions")
                .join("v0.8.1")
                .join("LarpMoreBetter-0.8.1")
        );
    }

    #[test]
    fn cpu_variant_uses_upstream_detection_output_with_safe_fallback() {
        assert_eq!(
            CpuVariant::from_larp_output("x86-64-v3\n"),
            CpuVariant::X86_64V3
        );
        assert_eq!(CpuVariant::from_larp_output("znver5\n"), CpuVariant::Znver5);
        assert_eq!(
            CpuVariant::from_larp_output("alderlake\n"),
            CpuVariant::X86_64V3
        );
        assert_eq!(
            CpuVariant::from_larp_output("erro inesperado\n"),
            CpuVariant::X86_64V3
        );
        assert_eq!(CpuVariant::X86_64V3.relative_exe(), "bin/larp.exe");
        assert_eq!(CpuVariant::Znver5.relative_exe(), "bin/larp-znver5.exe");
    }

    #[test]
    fn engine_invocation_matches_upstream_run_contract() {
        let series_x = engine_invocation(ConsoleProfile::SeriesX, CpuVariant::X86_64V3);
        assert_eq!(series_x.relative_exe, "bin/larp.exe");
        assert_eq!(
            series_x.args,
            [
                "run",
                r"Z:\game\game_scarlett_master.exe",
                "--execute",
                "--console",
                "series-x",
                "--config",
                r"Z:\state\lmb.toml",
                "--progress-file",
                r"Z:\state\logs\prewarm-progress.json",
                "--",
            ]
        );
        assert_eq!(
            series_x.env,
            [
                ("LARP_CACHE_DIR", r"Z:\state\cache"),
                ("LARP_DATA_DIR", r"Z:\saves"),
            ]
        );
        assert_eq!(series_x.cwd, "/port");

        let series_s = engine_invocation(ConsoleProfile::SeriesS, CpuVariant::Znver5);
        assert_eq!(series_s.relative_exe, "bin/larp-znver5.exe");
        assert_eq!(series_s.args[4], "series-s");
        assert_eq!(
            series_s
                .env
                .iter()
                .filter(|(key, _)| key.starts_with("LARP_"))
                .count(),
            2
        );
        assert!(!series_s.env.iter().any(|(key, _)| matches!(
            *key,
            "LARP_CONFIG"
                | "LARP_PROGRESS_FILE"
                | "LARP_GAME_DIR"
                | "LARP_UPSCALER"
                | "LARP_FRAME_GENERATION"
                | "LARP_MFG_UNLOCKER"
                | "LARP_PIPELINE_BLOBS"
                | "LARP_CORES"
        )));
    }
}
