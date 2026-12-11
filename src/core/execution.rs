use crate::{
    core::installation::Installer,
    error::{LauncherError, Result},
    models::config::LauncherConfig,
    services::{
        game::{self, Game},
        processes,
        session::{self, Session, SessionEvent, SessionOutcome},
        storage::ConfigStore,
    },
};
use std::{
    fs,
    io::Read,
    path::{Path, PathBuf},
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
        mpsc::SyncSender,
    },
};
#[derive(Debug, Clone, Copy)]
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
pub fn select_game(root: &Path, dir: &Path) -> Result<Game> {
    let game = game::validate(dir)?;
    Installer::new(root.into())?.claim_root()?;
    let _lock = processes::exclusive_lock(&root.join("install.lock"))?;
    let store = ConfigStore::new(root.join("config.toml"));
    let mut config = store.load()?;
    config.game_directory = Some(game.directory.clone());
    store.save(&config)?;
    Ok(game)
}
pub fn start(root: PathBuf, modes: Vec<RunMode>) -> Session {
    Session::spawn(move |cancel, tx| run(root, modes, cancel, tx))
}
fn run(
    root: PathBuf,
    modes: Vec<RunMode>,
    cancel: Arc<AtomicBool>,
    tx: SyncSender<SessionEvent>,
) -> Result<SessionOutcome> {
    if modes.is_empty() {
        return Err(LauncherError::Validation(
            "Nenhuma operação selecionada".into(),
        ));
    }
    Installer::new(root.clone())?;
    if crate::core::reference::selected(&root) {
        return crate::core::reference::run(&root, &modes, cancel, tx);
    }
    crate::services::system::inspect()?;
    if !fs::read_to_string(root.join(".launcher-managed"))
        .is_ok_and(|s| s == "victory-xmem-launcher:1")
    {
        return Err(LauncherError::Validation(
            "Instalação não pertence ao launcher".into(),
        ));
    }
    let _lock = processes::exclusive_lock(&root.join("install.lock"))?;
    let state = crate::core::versions::load(&root)?;
    let checkout = crate::core::versions::validate(&root, &state.current)?;
    let commit = super::port_updates::commit(&checkout, &state.current.commit)?;
    let config = ConfigStore::new(root.join("config.toml")).load()?;
    let dir = config
        .game_directory
        .as_ref()
        .ok_or_else(|| LauncherError::Validation("Selecione a pasta do jogo".into()))?;
    let game = game::validate(dir)?;
    let scopes = processes::output(processes::command("/usr/bin/systemctl").args([
        "--user",
        "list-units",
        "--state=active",
        "--no-legend",
        "um-*.scope",
    ]))?;
    if !scopes.trim().is_empty() {
        return Err(LauncherError::Validation(
            "Uma sessão xmem já está ativa".into(),
        ));
    }
    let data = root.join("data");
    fs::create_dir_all(&data).map_err(|e| LauncherError::io(&data, e))?;
    let logs = root.join("logs");
    fs::create_dir_all(&logs).map_err(|e| LauncherError::io(&logs, e))?;
    if let Some(path) = &config.save_data_directory {
        super::saves::validate(path, game.title_id)?;
    }
    configure(&checkout, &game)?;
    let mut outcome = None;
    for mode in modes {
        if cancel.load(Ordering::Relaxed) {
            return Err(LauncherError::Validation(
                "Operação cancelada antes do início".into(),
            ));
        }
        let mut command = build_command(&root, &checkout, &game, &config, mode)?;
        super::graphics_runtime::xmem_command(&root, &checkout, &mut command)?;
        let command = protect_game(&game.directory, &command);
        let result = session::supervise_version(
            command,
            mode.name(),
            &logs.join(format!("{}.log", mode.name())),
            &cancel,
            &tx,
            &commit,
        )?;
        let failed = !result.success;
        outcome = Some(result);
        if failed {
            break;
        }
    }
    outcome.ok_or_else(|| LauncherError::Validation("Nenhum processo iniciado".into()))
}
pub(crate) fn protect_game(
    directory: &Path,
    command: &std::process::Command,
) -> std::process::Command {
    // Keep the real UID and the PID used by Xmem's systemd scope. Mount the
    // game recursively in a private namespace before dropping mount privileges.
    let mut protected = processes::command("/usr/bin/unshare");
    protected.args([
        "--user", "--map-current-user", "--keep-caps", "--mount",
        "--propagation", "private", "--", "/usr/bin/bash", "-euc",
        r#"
        /usr/bin/mount -o rbind,ro=recursive -- "$1" "$1"
        options=$(/usr/bin/findmnt -n -o VFS-OPTIONS --target "$1")
        case ",$options," in *,ro,*) ;; *) exit 1 ;; esac
        printf 'Jogo montado somente para leitura: %s\n' "$options"
        shift
        exec /usr/bin/setpriv --bounding-set=-all --inh-caps=-all --ambient-caps=-all --no-new-privs -- "$@"
        "#,
        "sen614-game-read-only",
    ])
    .arg(directory)
    .arg(command.get_program())
    .args(command.get_args());
    if let Some(directory) = command.get_current_dir() {
        protected.current_dir(directory);
    }
    for (key, value) in command.get_envs() {
        match value {
            Some(value) => {
                protected.env(key, value);
            }
            None => {
                protected.env_remove(key);
            }
        }
    }
    protected
}

fn configure(checkout: &Path, game: &Game) -> Result<()> {
    let path = checkout.join("run.conf");
    let previous = match read_config_text(&path) {
        Ok(s) => s,
        Err(LauncherError::Io { source, .. }) if source.kind() == std::io::ErrorKind::NotFound => {
            String::new()
        }
        Err(e) => return Err(e),
    };
    let definitions = fs::read_to_string(checkout.join("run.conf.default"))
        .map_err(|e| LauncherError::io(checkout, e))?;
    let text = configuration_text(&previous, &definitions, Some(game))?;
    ConfigStore::new(&path).write_text(&text)
}
pub(crate) fn migrate_config(from: &Path, to: &Path) -> Result<()> {
    let previous = match read_config_text(&from.join("run.conf")) {
        Err(LauncherError::Io { source, .. }) if source.kind() == std::io::ErrorKind::NotFound => {
            String::new()
        }
        other => other?,
    };
    let definitions = read_config_text(&to.join("run.conf.default"))?;
    let text = configuration_text(&previous, &definitions, None)?;
    ConfigStore::new(to.join("run.conf")).write_text(&text)
}
fn configuration_text(previous: &str, definitions: &str, game: Option<&Game>) -> Result<String> {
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
                .any(|l| l.starts_with(&format!("{name}=")))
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
        lines.push(format!(
            "GAME={}",
            shell_quote(game.directory.to_str().unwrap())
        ));
    }
    Ok(lines.join("\n") + "\n")
}
fn read_config_text(path: &Path) -> Result<String> {
    let mut text = String::new();
    fs::File::open(path)
        .map_err(|e| LauncherError::io(path, e))?
        .take(65537)
        .read_to_string(&mut text)
        .map_err(|e| LauncherError::io(path, e))?;
    if text.len() > 65536 {
        return Err(LauncherError::Validation(format!(
            "Arquivo excede 64 KiB: {}",
            path.display()
        )));
    }
    Ok(text)
}
pub fn shell_quote(s: &str) -> String {
    format!("'{}'", s.replace('\'', "'\\''"))
}
pub(crate) fn windows_path(path: &Path) -> Result<String> {
    let s = path
        .to_str()
        .ok_or_else(|| LauncherError::Validation("Caminho deve ser UTF-8".into()))?;
    if s.contains('\\') {
        return Err(LauncherError::Validation(
            "Caminho contém barra incompatível com Wine".into(),
        ));
    }
    Ok(format!("Z:{}", s.replace('/', "\\")))
}
pub fn build_command(
    root: &Path,
    checkout: &Path,
    game: &Game,
    config: &LauncherConfig,
    mode: RunMode,
) -> Result<std::process::Command> {
    let mut c = processes::command("/usr/bin/bash");
    c.arg(checkout.join("run.sh"))
        .arg(mode.name())
        .args(config.graphics.operational_arguments())
        // Respect VICTORY_LOG from the port/settings; otherwise use XMEM's
        // info default instead of a filter inherited from the parent process.
        .env_remove("RUST_LOG")
        .arg(format!(
            "VICTORY_DATA_DIR={}",
            windows_path(
                config
                    .save_data_directory
                    .as_deref()
                    .unwrap_or(&root.join("data"))
            )?
        ))
        .arg(format!(
            "VICTORY_GAME_DIR={}",
            windows_path(&game.directory)?
        ))
        .env("UM_LAUNCHER_PID", std::process::id().to_string())
        .env("PROTON", root.join("runtimes/GE-Proton11-16-x86_64"))
        .env("CARGO_HOME", root.join("toolchains/cargo"))
        .env("RUSTUP_HOME", root.join("toolchains/rustup"))
        .current_dir(checkout);
    if matches!(mode, RunMode::Play) && config.mangohud_total_fps {
        crate::services::mangohud::apply(&mut c);
    }
    Ok(c)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn selected_save_root_reaches_managed_port_as_one_argument() {
        let game = Game {
            directory: "/tmp/game".into(),
            title_id: 0x7952987A,
        };
        let config = LauncherConfig {
            save_data_directory: Some("/tmp/save existente".into()),
            ..LauncherConfig::default()
        };
        let cmd = build_command(
            Path::new("/tmp/launcher"),
            Path::new("/tmp/port"),
            &game,
            &config,
            RunMode::Play,
        )
        .unwrap();
        let args: Vec<_> = cmd
            .get_args()
            .filter(|arg| arg.to_string_lossy().starts_with("VICTORY_DATA_DIR="))
            .collect();
        assert_eq!(args, ["VICTORY_DATA_DIR=Z:\\tmp\\save existente"]);
    }
    #[test]
    fn managed_launch_leaves_graphics_settings_to_the_port() {
        let game = Game {
            directory: "/tmp/game".into(),
            title_id: 0x7952987A,
        };
        let mut config = LauncherConfig::default();
        config
            .graphics
            .overrides
            .insert("VICTORY_OUTPUT".into(), "1920x1080".into());
        config
            .graphics
            .overrides
            .insert("VICTORY_LOG".into(), "warn".into());
        let command = build_command(
            Path::new("/tmp/launcher"),
            Path::new("/tmp/port"),
            &game,
            &config,
            RunMode::Play,
        )
        .unwrap();
        assert_eq!(
            command.get_args().collect::<Vec<_>>(),
            [
                "/tmp/port/run.sh",
                "play",
                "VICTORY_LOG=warn",
                "VICTORY_DATA_DIR=Z:\\tmp\\launcher\\data",
                "VICTORY_GAME_DIR=Z:\\tmp\\game",
            ],
        );
    }

    #[test]
    fn managed_game_does_not_inherit_parent_logging_filter() {
        let game = Game {
            directory: PathBuf::from("/tmp/game"),
            title_id: 0x7952987A,
        };
        let cmd = build_command(
            Path::new("/tmp/launcher"),
            Path::new("/tmp/checkout"),
            &game,
            &LauncherConfig::default(),
            RunMode::Play,
        )
        .unwrap();
        assert!(cmd.get_envs().any(|(k, v)| k == "RUST_LOG" && v.is_none()));
    }
    #[test]
    fn migration_preserves_supported_menu_settings_without_touching_source() {
        let temp = crate::test_support::temporary();
        let from = temp.0.join("old");
        let to = temp.0.join("candidate");
        fs::create_dir(&from).unwrap();
        fs::create_dir(&to).unwrap();
        let original = "GAME='/media/old game'\nKEEP_FREE=4096\n";
        fs::write(from.join("run.conf"), original).unwrap();
        fs::write(to.join("run.conf.default"), "KEEP_FREE=8192\n").unwrap();
        migrate_config(&from, &to).unwrap();
        assert_eq!(
            fs::read_to_string(to.join("run.conf")).unwrap(),
            "KEEP_FREE=4096\n"
        );
        assert_eq!(fs::read_to_string(from.join("run.conf")).unwrap(), original);
        fs::write(to.join("run.conf.default"), "OTHER=1\n").unwrap();
        assert!(migrate_config(&from, &to).is_err());
        assert_eq!(
            fs::read_to_string(to.join("run.conf")).unwrap(),
            "KEEP_FREE=4096\n"
        );
    }
    #[test]
    fn runtime_config_preserves_supported_settings_and_rejects_commands() {
        let root =
            std::env::temp_dir().join(format!("launcher-runtime-config-{}", std::process::id()));
        fs::create_dir(&root).unwrap();
        fs::write(
            root.join("run.conf.default"),
            "KEEP_FREE=8192\nVICTORY_FIDELITYFX_FRAMEGEN=4\n",
        )
        .unwrap();
        let path = root.join("run.conf");
        fs::write(&path, "# settings from F1\nKEEP_FREE=4096\nGAME='/old'\n").unwrap();
        let game = Game {
            directory: "/media/Jogos ' ação $(printf injected)".into(),
            title_id: 1,
        };
        configure(&root, &game).unwrap();
        let saved = fs::read_to_string(&path).unwrap();
        assert!(saved.contains("KEEP_FREE=4096"));
        let output = std::process::Command::new("/usr/bin/bash")
            .args(["-c", "source \"$1\"; printf '%s' \"$GAME\"", "fixture"])
            .arg(&path)
            .output()
            .unwrap();
        assert!(output.status.success());
        assert_eq!(output.stdout, game.directory.to_str().unwrap().as_bytes());
        let unsafe_text = "KEEP_FREE=$(printf unsafe)\n";
        fs::write(&path, unsafe_text).unwrap();
        assert!(configure(&root, &game).is_err());
        assert_eq!(fs::read_to_string(&path).unwrap(), unsafe_text);
        fs::remove_dir_all(root).unwrap();
    }
}
