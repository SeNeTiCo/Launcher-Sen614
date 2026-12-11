use std::{
    fs,
    path::{Path, PathBuf},
    process::Command,
    sync::{atomic::AtomicBool, mpsc},
    time::Duration,
};
use victory_xmem_launcher::{
    core::execution::{self, RunMode},
    models::config::LauncherConfig,
    services::{
        game,
        session::{self, SessionEvent},
    },
};
struct Directory(PathBuf);
impl Directory {
    fn new(label: &str) -> Self {
        let p =
            std::env::temp_dir().join(format!("launcher-phase3-{label}-{}", std::process::id()));
        fs::create_dir(&p).unwrap();
        Self(p)
    }
    fn game(&self, name: &str) -> PathBuf {
        let dir = self.0.join(name);
        fs::create_dir(&dir).unwrap();
        let mut pe = [0; 70];
        pe[..2].copy_from_slice(b"MZ");
        pe[60..64].copy_from_slice(&64u32.to_le_bytes());
        pe[64..70].copy_from_slice(b"PE\0\0\x64\x86");
        fs::write(dir.join("game_scarlett_master.exe"), pe).unwrap();
        fs::write(dir.join("shaders.rpf"), b"fixture").unwrap();
        fs::write(
            dir.join("MicrosoftGame.Config"),
            "<Game><TitleId>7952987A</TitleId></Game>",
        )
        .unwrap();
        dir
    }
}
impl Drop for Directory {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}
#[test]
fn selecting_game_validates_and_persists_without_touching_assets() {
    let d = Directory::new("selection");
    let path = d.game("Jogos de ação ' $(printf injected)");
    let before = fs::read(path.join("game_scarlett_master.exe")).unwrap();
    let root = d.0.join("installation");
    let selected = execution::select_game(&root, &path).unwrap();
    assert_eq!(selected.title_id, 0x7952987A);
    let config =
        victory_xmem_launcher::services::storage::ConfigStore::new(root.join("config.toml"))
            .load()
            .unwrap();
    assert_eq!(config.game_directory.as_deref(), Some(path.as_path()));
    assert_eq!(
        fs::read(path.join("game_scarlett_master.exe")).unwrap(),
        before
    );
    fs::remove_file(path.join("shaders.rpf")).unwrap();
    assert!(game::validate(&path).is_err());
}
#[test]
fn shell_quoting_and_arguments_preserve_untrusted_text() {
    let text = "Jogos ' $HOME $(printf EXECUTED); & ação";
    let command = format!("printf '%s' {}", execution::shell_quote(text));
    let output = Command::new("/usr/bin/bash")
        .args(["-c", &command])
        .output()
        .unwrap();
    assert!(output.status.success());
    assert_eq!(String::from_utf8(output.stdout).unwrap(), text);
    let game = game::Game {
        directory: PathBuf::from("/media/Jogos ' com espaços"),
        title_id: 1,
    };
    let config = LauncherConfig::default();
    let c = execution::build_command(
        Path::new("/tmp/managed root"),
        Path::new("/tmp/checkout"),
        &game,
        &config,
        RunMode::Play,
    )
    .unwrap();
    let args: Vec<_> = c
        .get_args()
        .map(|x| x.to_string_lossy().to_string())
        .collect();
    assert_eq!(args[1], "play");
    assert!(
        !args
            .iter()
            .any(|arg| arg.starts_with("VICTORY_FIDELITYFX_FRAMEGEN="))
    );
    assert!(args.contains(&"VICTORY_DATA_DIR=Z:\\tmp\\managed root\\data".to_string()));
    assert!(args.contains(&"VICTORY_GAME_DIR=Z:\\media\\Jogos ' com espaços".to_string()));
}
#[test]
fn progress_is_based_on_actual_counts() {
    assert!(matches!(
        session::progress("1000 shaders in the cache, 2 s"),
        Some(SessionEvent::Progress {
            completed: 1000,
            total: None,
            ..
        })
    ));
    assert!(matches!(
        session::progress("42 of 100 pipelines"),
        Some(SessionEvent::Progress {
            completed: 42,
            total: Some(100),
            ..
        })
    ));
    assert!(session::progress("still compiling").is_none());
}
#[test]
fn real_process_streams_bounded_events_rotates_logs_and_preserves_failure() {
    let d = Directory::new("stream");
    let log = d.0.join("run.log");
    // Filled log forces a rotation; readers never need to load it into memory.
    fs::write(&log, vec![b'x'; 8 * 1024 * 1024]).unwrap();
    let (tx, rx) = mpsc::sync_channel(128);
    let result = session::supervise(
        {
            let mut c = Command::new("/usr/bin/printf");
            c.arg("1000 shaders in the cache, 2 s\n");
            c
        },
        "test",
        &log,
        &AtomicBool::new(false),
        &tx,
    )
    .unwrap();
    assert!(result.success);
    assert!(log.with_extension("previous.log").exists());
    assert!(rx.try_iter().any(|e| matches!(
        e,
        SessionEvent::Progress {
            completed: 1000,
            ..
        }
    )));
    let (tx, _) = mpsc::sync_channel(128);
    let failure = session::supervise(
        Command::new("/usr/bin/false"),
        "test",
        &log,
        &AtomicBool::new(false),
        &tx,
    )
    .unwrap();
    assert!(!failure.success);
    assert_eq!(failure.code, Some(1));
}
#[test]
fn cancellation_stops_only_the_owned_process() {
    let d = Directory::new("cancel");
    let log = d.0.join("run.log");
    let task = session::Session::spawn(move |cancel, tx| {
        let mut c = Command::new("/usr/bin/sleep");
        c.arg("30");
        session::supervise(c, "test", &log, &cancel, &tx)
    });
    loop {
        if matches!(
            task.events.recv_timeout(Duration::from_secs(5)).unwrap(),
            SessionEvent::Started { .. }
        ) {
            break;
        }
    }
    task.cancel();
    let outcome = task.wait().unwrap();
    assert!(outcome.cancelled);
    assert!(!outcome.success);
}
#[test]
fn starting_without_completed_installation_fails_without_running_scripts() {
    let d = Directory::new("incomplete");
    let root = d.0.join("installation");
    let path = d.game("game");
    execution::select_game(&root, &path).unwrap();
    assert!(execution::start(root, vec![RunMode::Play]).wait().is_err());
}

#[test]
fn log_failure_stops_the_owned_process_instead_of_blocking_on_full_pipes() {
    let d = Directory::new("log-failure");
    let log = d.0.join("run.log");
    // A directory in the rotation destination forces a real filesystem error.
    fs::create_dir(log.with_extension("previous.log")).unwrap();
    let (tx, _) = mpsc::sync_channel(128);
    let mut c = Command::new("/usr/bin/head");
    c.args(["-c", "9000000", "/dev/zero"]);
    let result = session::supervise(c, "test", &log, &AtomicBool::new(false), &tx);
    assert!(result.is_err());
}
