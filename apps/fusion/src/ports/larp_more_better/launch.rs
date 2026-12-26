use std::{
    fs::{self, OpenOptions},
    io::{BufRead, BufReader, BufWriter, Write},
    os::unix::{fs::OpenOptionsExt, process::CommandExt},
    path::{Path, PathBuf},
    process::Stdio,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
    time::Duration,
};

use sen614_core::{
    error::{LauncherError, Result},
    services::{host, processes},
};

use super::{
    contract::{self, Configuration, WINE_PREFIX, engine_invocation},
    install::{self, check_save_separate, check_separate, installed_package},
};
use crate::{
    paths,
    ports::{
        ConsoleProfile, larp_xmem as larp,
        xmem::{self, contract::LaunchSpec, install::LaunchOutcome},
    },
};

pub const SCRIPT: &str = include_str!("config/larp_more_better-launch.sh");

pub struct LaunchParams<'a> {
    pub port_home: &'a Path,
    pub package: &'a Path,
    pub state_dir: &'a Path,
    pub game_dir: &'a Path,
    pub compiler: &'a Path,
    pub proton_dir: &'a Path,
    pub mesa: &'a Path,
    pub prefix: &'a str,
    pub save_dir: &'a Path,
    pub console: ConsoleProfile,
    pub skip_intro: bool,
}

pub fn build_launch_spec(params: LaunchParams<'_>) -> LaunchSpec {
    let args = vec![
        "--what=sleep:idle".into(),
        "--mode=block".into(),
        "--who=larp-more-better".into(),
        "--why=Jogo em execução".into(),
        "/usr/bin/bash".into(),
        "-c".into(),
        SCRIPT.into(),
        "sen614-lmb".into(),
        params.package.as_os_str().to_os_string(),
        params.state_dir.as_os_str().to_os_string(),
        params.game_dir.as_os_str().to_os_string(),
        params.compiler.as_os_str().to_os_string(),
        params.proton_dir.as_os_str().to_os_string(),
        params.mesa.as_os_str().to_os_string(),
        params.prefix.into(),
        params.save_dir.as_os_str().to_os_string(),
        params.console.as_arg().into(),
        if params.skip_intro { "1" } else { "0" }.into(),
    ];
    LaunchSpec {
        program: "/usr/bin/systemd-inhibit".into(),
        args,
        env: Vec::new(),
        env_remove: Vec::new(),
        cwd: params.port_home.to_path_buf(),
    }
}

fn open_log(path: &Path) -> Result<fs::File> {
    let parent = path
        .parent()
        .ok_or_else(|| LauncherError::Validation("Caminho de log inválido".into()))?;
    fs::create_dir_all(parent).map_err(|error| LauncherError::io(parent, error))?;
    OpenOptions::new()
        .create(true)
        .append(true)
        .mode(0o600)
        .open(path)
        .map_err(|error| LauncherError::io(path, error))
}

fn resolve_save_root(
    home: &Path,
    config: &Configuration,
    game: &xmem::contract::Game,
) -> Result<PathBuf> {
    if let Some(selected) = &config.save_directory {
        let save = xmem::saves::validate(selected, game.title_id)?;
        check_save_separate(&save, &game.directory)?;
        Ok(save)
    } else {
        Ok(home.join("state/data"))
    }
}

pub fn dry_run_lines() -> Result<Vec<String>> {
    let Some((xmem_root, _source)) = larp::install::xmem_context()? else {
        return Err(LauncherError::Validation(
            "Instale ou adote o Xmem antes de jogar o larp-more-better".into(),
        ));
    };
    larp::runtime::validate_runtime(&xmem_root)?;
    let home = contract::home(&paths::data_root());
    let status = install::status()?;
    if !status.installed {
        return Err(LauncherError::Validation(
            "Instale o larp-more-better antes de jogar".into(),
        ));
    }
    let (package, version) = installed_package(&home)?;
    let game_dir = crate::settings::game_directory()?.ok_or_else(|| {
        LauncherError::Validation(
            "Configure a pasta do jogo em Configurações antes de jogar.".into(),
        )
    })?;
    let game = xmem::game::validate(&game_dir)?;
    check_separate(&package, &game.directory)?;
    let config = contract::load_configuration(&home)?;
    let save_root = resolve_save_root(&home, &config, &game)?;
    let (proton, mesa, _prefix) = larp::runtime::larp_runtime(&xmem_root)?;
    let compiler = larp::runtime::compiler(&xmem_root)?;
    let state_dir = home.join("state");
    let spec = build_launch_spec(LaunchParams {
        port_home: &home,
        package: &package,
        state_dir: &state_dir,
        game_dir: &game.directory,
        compiler: &compiler,
        proton_dir: &proton,
        mesa: &mesa,
        prefix: WINE_PREFIX,
        save_dir: &save_root,
        console: config.console,
        skip_intro: config.skip_intro,
    });
    let invocation = engine_invocation(config.console, contract::CpuVariant::X86_64V3);
    let mut lines = vec![
        format!("package: {}", package.display()),
        format!("version: {version}"),
        format!("game: {}", game.directory.display()),
        format!("title_id: {:08X}", game.title_id),
        format!("save_root: {}", save_root.display()),
        format!("config: {}", home.join("state/lmb.toml").display()),
        format!(
            "progress: {}",
            home.join("state/logs/prewarm-progress.json").display()
        ),
        format!("host_proton: {}", proton.display()),
        format!("host_mesa: {}", mesa.display()),
        format!("host_compiler: {}", compiler.display()),
        format!("wine_prefix: {WINE_PREFIX}"),
        format!("engine_cwd: {}", invocation.cwd),
        format!("engine_program_rel: {}", invocation.relative_exe),
    ];
    for arg in &invocation.args {
        lines.push(format!("engine_arg: {arg}"));
    }
    for (key, value) in &invocation.env {
        lines.push(format!("engine_env: {key}={value}"));
    }
    lines.push("cpu_variant: automático via bin/larp.exe cpu-variant".into());
    lines.push(format!("program: {}", spec.program.to_string_lossy()));
    lines.push(format!("cwd: {}", spec.cwd.display()));
    for arg in &spec.args {
        let text = arg.to_string_lossy();
        if text.len() > 200 {
            lines.push(format!("arg: <script bash de {} bytes>", text.len()));
        } else {
            lines.push(format!("arg: {text}"));
        }
    }
    Ok(lines)
}

pub fn launch(progress: &dyn Fn(&str)) -> Result<LaunchOutcome> {
    launch_streaming(Arc::new(AtomicBool::new(false)), progress)
}

pub fn launch_streaming(
    cancel: Arc<AtomicBool>,
    progress: &dyn Fn(&str),
) -> Result<LaunchOutcome> {
    let Some((xmem_root, _source)) = larp::install::xmem_context()? else {
        return Err(LauncherError::Validation(
            "Runtime do Fusion indisponível".into(),
        ));
    };
    larp::install::require_idle()?;
    let home = contract::home(&paths::data_root());
    fs::create_dir_all(&home).map_err(|error| LauncherError::io(&home, error))?;
    let _lock = processes::exclusive_lock(&home.join("install.lock"))?;
    let logs = install::logs_dir()?;
    larp::runtime::ensure_runtime(&xmem_root, progress, &logs.join("install.log"))?;
    let (package, _version) = installed_package(&home)?;
    let game_dir = crate::settings::game_directory()?.ok_or_else(|| {
        LauncherError::Validation(
            "Configure a pasta do jogo em Configurações antes de jogar.".into(),
        )
    })?;
    let game = xmem::game::validate(&game_dir)?;
    check_separate(&package, &game.directory)?;
    let config = contract::load_configuration(&home)?;
    let save_root = resolve_save_root(&home, &config, &game)?;
    if !host::command("/usr/bin/test")
        .args(["-e", "/lib/ld-linux.so.2"])
        .status()
        .is_ok_and(|s| s.success())
        && !host::command("/usr/bin/test")
            .args(["-e", "/usr/lib/ld-linux.so.2"])
            .status()
            .is_ok_and(|s| s.success())
    {
        return Err(LauncherError::Validation(
            "Biblioteca 32-bit ausente (/lib/ld-linux.so.2, exigida pelo GE-Proton). Instale no terminal: sudo dnf install glibc.i686".into(),
        ));
    }
    let log_path = logs.join("play.full.log");
    crate::diagnostics::spawn_background_archive(&log_path);
    let mut writer = BufWriter::with_capacity(64 * 1024, open_log(&log_path)?);
    let (proton, mesa, _prefix) = larp::runtime::larp_runtime(&xmem_root)?;
    let compiler = larp::runtime::compiler(&xmem_root)?;
    let diag = crate::diagnostics::LaunchDiagnostics {
        port_name: contract::DISPLAY_NAME,
        port_version: &_version,
        package: &package,
        game_dir: &game.directory,
        title_id: game.title_id,
        save_root: &save_root,
        proton_dir: &proton,
        mesa: &mesa,
        compiler: &compiler,
        console: config.console,
        skip_intro: config.skip_intro,
    };
    let header = crate::diagnostics::format_launch_header(&diag);
    writer
        .write_all(header.as_bytes())
        .map_err(|error| LauncherError::io(&log_path, error))?;
    let _ = writer.flush();
    for line in header.lines() {
        progress(line);
    }
    let state_dir = home.join("state");
    let spec = build_launch_spec(LaunchParams {
        port_home: &home,
        package: &package,
        state_dir: &state_dir,
        game_dir: &game.directory,
        compiler: &compiler,
        proton_dir: &proton,
        mesa: &mesa,
        prefix: WINE_PREFIX,
        save_dir: &save_root,
        console: config.console,
        skip_intro: config.skip_intro,
    });
    progress("Iniciando larp-more-better…");
    let (read_fd, write_fd) = rustix::pipe::pipe().map_err(|error| {
        LauncherError::Validation(format!("Falha ao criar pipe de log: {error}"))
    })?;
    let write_fd_err = rustix::io::dup(&write_fd).map_err(|error| {
        LauncherError::Validation(format!("Falha ao duplicar pipe de log: {error}"))
    })?;
    let mut command = spec.to_command(host::inside_flatpak());
    command
        .process_group(0)
        .stdin(Stdio::null())
        .stdout(Stdio::from(write_fd))
        .stderr(Stdio::from(write_fd_err));
    let mut child = command.spawn().map_err(|error| {
        LauncherError::Validation(format!(
            "Falha ao iniciar o larp-more-better: {error} (log: {})",
            log_path.display()
        ))
    })?;
    drop(command);
    let child_pid = child.id();
    let done_flag = Arc::new(AtomicBool::new(false));
    let done_watcher = Arc::clone(&done_flag);
    let cancel_watcher = Arc::clone(&cancel);
    std::thread::spawn(move || {
        while !done_watcher.load(Ordering::Relaxed) {
            if cancel_watcher.load(Ordering::Relaxed) {
                if let Some(pid) = rustix::process::Pid::from_raw(child_pid as i32) {
                    let _ = rustix::process::kill_process_group(pid, rustix::process::Signal::TERM);
                    std::thread::sleep(Duration::from_secs(3));
                    if !done_watcher.load(Ordering::Relaxed) {
                        let _ =
                            rustix::process::kill_process_group(pid, rustix::process::Signal::KILL);
                    }
                }
                break;
            }
            std::thread::sleep(Duration::from_millis(120));
        }
    });

    let mut reader = BufReader::new(fs::File::from(read_fd));
    let mut raw_line = Vec::new();
    while reader.read_until(b'\n', &mut raw_line).unwrap_or(0) > 0 {
        let _ = writer.write_all(&raw_line);
        let text = String::from_utf8_lossy(&raw_line);
        let clean = crate::diagnostics::strip_ansi(&text);
        let trimmed = clean.trim_end_matches('\n');
        if !trimmed.is_empty() {
            progress(trimmed);
        }
        raw_line.clear();
    }

    let status = child.wait().map_err(|error| {
        LauncherError::Validation(format!(
            "Falha ao aguardar encerramento do larp-more-better: {error}"
        ))
    })?;
    done_flag.store(true, Ordering::Relaxed);
    let cancelled = cancel.load(Ordering::Relaxed);
    let finish = format!(
        "[sen614-fusion] larp-more-better finish success={} cancelled={} code={:?}\n",
        status.success(),
        cancelled,
        status.code()
    );
    let _ = writer.write_all(finish.as_bytes());
    let _ = writer.flush();
    drop(writer);
    crate::diagnostics::archive_now(&log_path);
    Ok(LaunchOutcome {
        log: log_path,
        success: status.success() || cancelled,
        code: status.code(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{ffi::OsString, path::Path};

    #[test]
    fn launch_spec_matches_script_and_argument_contract() {
        let spec = build_launch_spec(LaunchParams {
            port_home: Path::new("/root/fusion/ports/larp_more_better"),
            package: Path::new(
                "/root/fusion/ports/larp_more_better/versions/v0.8.1/LarpMoreBetter-0.8.1",
            ),
            state_dir: Path::new("/root/fusion/ports/larp_more_better/state"),
            game_dir: Path::new("/games/gta vi"),
            compiler: Path::new("/root/xmem/d3dcompiler_47.dll"),
            proton_dir: Path::new("/root/xmem/runtimes/GE-Proton11-16-x86_64"),
            mesa: Path::new("/root/xmem/versions/base/deps/mesa-inst"),
            prefix: WINE_PREFIX,
            save_dir: Path::new("/root/fusion/ports/larp_more_better/state/data"),
            console: ConsoleProfile::SeriesS,
            skip_intro: false,
        });
        assert_eq!(spec.program, OsString::from("/usr/bin/systemd-inhibit"));
        assert_eq!(spec.cwd, Path::new("/root/fusion/ports/larp_more_better"));
        assert!(spec.env.is_empty());
        assert!(spec.env_remove.is_empty());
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
                "--who=larp-more-better",
                "--why=Jogo em execução",
                "/usr/bin/bash",
                "-c",
                SCRIPT,
                "sen614-lmb",
            ]
        );
        assert_eq!(
            &args[8..],
            [
                "/root/fusion/ports/larp_more_better/versions/v0.8.1/LarpMoreBetter-0.8.1",
                "/root/fusion/ports/larp_more_better/state",
                "/games/gta vi",
                "/root/xmem/d3dcompiler_47.dll",
                "/root/xmem/runtimes/GE-Proton11-16-x86_64",
                "/root/xmem/versions/base/deps/mesa-inst",
                "prefix-larp-more-better",
                "/root/fusion/ports/larp_more_better/state/data",
                "series-s",
                "0",
            ]
        );
    }

    #[test]
    fn script_preserves_upstream_engine_invocation_and_minimal_env() {
        assert!(!SCRIPT.contains('\r'));
        assert!(SCRIPT.contains("exec bwrap --unshare-all --die-with-parent --clearenv"));
        assert!(SCRIPT.contains("--ro-bind \"$package\" /port"));
        assert!(SCRIPT.contains("--ro-bind \"$game\" /game"));
        assert!(SCRIPT.contains("--bind \"$state\" /state"));
        assert!(SCRIPT.contains("--bind \"$saves\" /saves"));
        assert!(SCRIPT.contains(
            "--setenv LARP_DATA_DIR 'Z:\\saves' --setenv LARP_CACHE_DIR 'Z:\\state\\cache'"
        ));
        assert!(SCRIPT.contains("--setenv VKD3D_CONFIG pipeline_library_app_cache"));
        assert!(
            SCRIPT.contains("export WINEDLLOVERRIDES=\"dxgi,d3d12,d3d12core,d3dcompiler_47=n,b\"")
        );
        assert!(SCRIPT.contains("cpu-variant"));
        assert!(SCRIPT.contains(
            r#"exec /proton/bin/wine "$variant_exe" run "Z:\game\game_scarlett_master.exe" --execute --console "$console" --config "Z:\state\lmb.toml" --progress-file "Z:\state\logs\prewarm-progress.json" --"#
        ));
        assert_eq!(SCRIPT.matches("LARP_").count(), 3);
        assert_eq!(SCRIPT.matches("LARP_CACHE_DIR").count(), 1);
        assert_eq!(SCRIPT.matches("LARP_DATA_DIR").count(), 1);
        assert_eq!(SCRIPT.matches("LARP_SKIP_INTRO").count(), 1);
        assert!(!SCRIPT.contains("LARP_AMD_GLASS_PREPASS"));
        assert!(!SCRIPT.contains("LARP_CONSOLE"));
        assert!(!SCRIPT.contains("LARP_DSTORAGE"));
        assert!(!SCRIPT.contains("larpcity-launch"));
        assert!(!SCRIPT.contains("run.sh"));
    }

    #[test]
    fn series_x_invocation_keeps_console_argument() {
        let spec = build_launch_spec(LaunchParams {
            port_home: Path::new("/home/a"),
            package: Path::new("/p"),
            state_dir: Path::new("/s"),
            game_dir: Path::new("/g"),
            compiler: Path::new("/c"),
            proton_dir: Path::new("/r"),
            mesa: Path::new("/m"),
            prefix: WINE_PREFIX,
            save_dir: Path::new("/d"),
            console: ConsoleProfile::SeriesX,
            skip_intro: true,
        });
        assert_eq!(spec.args[spec.args.len() - 2], OsString::from("series-x"));
        assert_eq!(spec.args.last().unwrap(), &OsString::from("1"));
    }
}
