//! Updates the selected checkout with its own update.sh and retains a local rollback.
use crate::{
    core::{installation::validate_artifacts, port, versions},
    error::{LauncherError, Result},
    models::{
        config::LauncherConfig,
        updates::{hex, require},
        version::INITIAL_XMEM_COMMIT,
    },
    services::{git, processes, signatures, storage::ConfigStore},
};
use serde::{Deserialize, Serialize};
use std::{
    fs,
    path::{Path, PathBuf},
    process::Command,
};

const EXE: &str = "target/x86_64-pc-windows-msvc/release/victory.exe";

#[derive(Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct State {
    current: Option<String>,
    previous: Option<String>,
    pending: Option<String>,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Snapshot {
    commit: String,
    executable_sha256: String,
}

fn folder(path: &Path) -> Result<PathBuf> {
    let git_dir = processes::output(git::git(path).args(["rev-parse", "--absolute-git-dir"]))?;
    Ok(PathBuf::from(git_dir.trim()).join("launcher-port-updates"))
}

fn load(folder: &Path) -> Result<State> {
    let path = folder.join("state.toml");
    match signatures::read_text(&path, 65536) {
        Ok(text) => {
            let state: State = toml::from_str(&text)?;
            for id in [&state.previous, &state.pending].into_iter().flatten() {
                require(
                    !id.is_empty() && id.bytes().all(|b| b.is_ascii_digit() || b == b'-'),
                    "Identificador de backup do port inválido",
                )?;
            }
            if let Some(commit) = &state.current {
                require(hex(commit, 40), "Commit do port inválido")?;
            }
            Ok(state)
        }
        Err(LauncherError::Io { source, .. }) if source.kind() == std::io::ErrorKind::NotFound => {
            Ok(State::default())
        }
        Err(error) => Err(error),
    }
}

fn save(folder: &Path, state: &State) -> Result<()> {
    ConfigStore::new(folder.join("state.toml")).write_text(&toml::to_string_pretty(state)?)
}

/// Used by play, validation and maintenance for both existing and managed ports.
pub(crate) fn commit(path: &Path, fallback: &str) -> Result<String> {
    let state = load(&folder(path)?)?;
    require(
        state.pending.is_none(),
        "Operação do port interrompida. Use Restaurar anterior para recuperar a versão preservada",
    )?;
    Ok(state.current.unwrap_or_else(|| fallback.into()))
}

fn copy_atomic(from: &Path, to: &Path) -> Result<()> {
    let temporary = to.with_extension("launcher-copy");
    fs::copy(from, &temporary).map_err(|e| LauncherError::io(&temporary, e))?;
    fs::File::open(&temporary)
        .and_then(|file| file.sync_all())
        .map_err(|e| LauncherError::io(&temporary, e))?;
    fs::rename(&temporary, to).map_err(|e| LauncherError::io(to, e))?;
    if let Some(parent) = to.parent() {
        fs::File::open(parent)
            .and_then(|file| file.sync_all())
            .map_err(|e| LauncherError::io(parent, e))?;
    }
    Ok(())
}

fn snapshot(path: &Path, folder: &Path) -> Result<String> {
    let id = format!(
        "{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_err(|_| LauncherError::Validation("Relógio inválido".into()))?
            .as_nanos()
    );
    let backup = folder.join(&id);
    fs::create_dir(&backup).map_err(|e| LauncherError::io(&backup, e))?;
    copy_atomic(&path.join(EXE), &backup.join("victory.exe"))?;
    let metadata = Snapshot {
        commit: processes::output(git::git(path).args(["rev-parse", "HEAD"]))?
            .trim()
            .into(),
        executable_sha256: signatures::sha256(&backup.join("victory.exe"))?,
    };
    let log = folder.join("backups.log");
    processes::run(
        git::git(path).args([
            "update-ref",
            &format!("refs/launcher-backups/{id}"),
            &metadata.commit,
        ]),
        &log,
    )?;
    ConfigStore::new(backup.join("snapshot.toml"))
        .write_text(&toml::to_string_pretty(&metadata)?)?;
    Ok(id)
}

fn restore(path: &Path, folder: &Path, id: &str, log: &Path) -> Result<String> {
    let backup = folder.join(id);
    let metadata: Snapshot = toml::from_str(&signatures::read_text(
        &backup.join("snapshot.toml"),
        65536,
    )?)?;
    require(hex(&metadata.commit, 40), "Commit do backup inválido")?;
    require(
        signatures::sha256(&backup.join("victory.exe"))? == metadata.executable_sha256,
        "Executável do backup corrompido",
    )?;
    processes::run(
        git::git(path).args(["reset", "--keep", &metadata.commit]),
        log,
    )?;
    copy_atomic(&backup.join("victory.exe"), &path.join(EXE))?;
    versions::validate_revision(path, &metadata.commit)?;
    Ok(metadata.commit)
}

fn context(root: &Path) -> Result<(LauncherConfig, PathBuf, PathBuf)> {
    let config = ConfigStore::new(root.join("config.toml")).load()?;
    let path = port::directory(root, &config)?;
    let path = fs::canonicalize(&path).map_err(|e| LauncherError::io(&path, e))?;
    let folder = folder(&path)?;
    fs::create_dir_all(&folder).map_err(|e| LauncherError::io(&folder, e))?;
    Ok((config, path, folder))
}

fn idle(root: &Path) -> Result<()> {
    require(
        processes::output(processes::command("/usr/bin/id").arg("-u"))?.trim() != "0",
        "Execute o launcher como usuário comum",
    )?;
    let scopes = processes::output(processes::command("/usr/bin/systemctl").args([
        "--user",
        "list-units",
        "--state=active",
        "--no-legend",
        "um-*.scope",
    ]))?;
    require(
        scopes.trim().is_empty(),
        "Encerre o jogo e a preparação antes de atualizar ou restaurar",
    )?;
    fs::create_dir_all(root.join("logs")).map_err(|e| LauncherError::io(root, e))
}

fn script(root: &Path, path: &Path, config: &LauncherConfig) -> Command {
    let mut cmd = processes::command("/usr/bin/bash");
    cmd.arg(path.join("update.sh"))
        .current_dir(path)
        .env("UPSTREAM", "origin")
        .env("BRANCH", "main")
        .env("PROFILE", "release")
        .env("PKG", "victory")
        .env("CARGO_TARGET_DIR", path.join("target"))
        .env_remove("CARGO_NET_OFFLINE")
        .env_remove("RUSTC")
        .env_remove("RUSTDOC")
        .env("GIT_CONFIG_GLOBAL", "/dev/null")
        .env("GIT_CONFIG_SYSTEM", "/dev/null")
        .env("GIT_TERMINAL_PROMPT", "0")
        .env("GIT_CONFIG_COUNT", "2")
        .env("GIT_CONFIG_KEY_0", "core.hooksPath")
        .env("GIT_CONFIG_VALUE_0", "/dev/null")
        .env("GIT_CONFIG_KEY_1", "core.fsmonitor")
        .env("GIT_CONFIG_VALUE_1", "false");
    if !config.use_existing_environment {
        cmd.env("CARGO_HOME", root.join("toolchains/cargo"))
            .env("RUSTUP_HOME", root.join("toolchains/rustup"))
            .env(
                "PATH",
                format!(
                    "{}:/usr/bin:/bin",
                    root.join("toolchains/cargo/bin").display()
                ),
            );
    }
    cmd
}

fn validate_ready(path: &Path, commit: &str) -> Result<()> {
    versions::validate_code(path, commit)?;
    validate_artifacts(path)
}

pub fn update(root: &Path, progress: impl Fn(&str)) -> Result<String> {
    let _root_lock = processes::exclusive_lock(&root.join("install.lock"))?;
    idle(root)?;
    let (config, path, folder) = context(root)?;
    let _port_lock = processes::exclusive_lock(&folder.join("operation.lock"))?;
    update_checkout(root, &config, &path, &folder, &progress, validate_ready)
}

fn update_checkout(
    root: &Path,
    config: &LauncherConfig,
    path: &Path,
    folder: &Path,
    progress: &impl Fn(&str),
    validate: fn(&Path, &str) -> Result<()>,
) -> Result<String> {
    let mut state = load(folder)?;
    require(
        state.pending.is_none(),
        "Há uma operação interrompida. Use Restaurar anterior antes de atualizar",
    )?;
    let fallback = if config.use_existing_environment {
        INITIAL_XMEM_COMMIT.into()
    } else {
        versions::load(root)?.current.commit
    };
    let before = commit(path, &fallback)?;
    validate(path, &before)?;
    require(
        path.join("update.sh").is_file(),
        "O port selecionado não possui update.sh",
    )?;
    let log = root.join("logs/update-port.log");
    progress("Verificando atualizações do port selecionado");
    processes::run(
        git::git(path).args(["fetch", "--no-tags", "origin", "main"]),
        &log,
    )?;
    let count =
        processes::output(git::git(path).args(["rev-list", "--count", "HEAD..FETCH_HEAD"]))?;
    if count.trim() == "0" {
        return Ok("O port selecionado já está na versão mais recente.".into());
    }
    let id = snapshot(path, folder)?;
    state.pending = Some(id.clone());
    save(folder, &state)?;
    let result: Result<String> = (|| {
        // Managed installations begin detached; update.sh requires a branch.
        let branch = processes::output(git::git(path).args(["branch", "--show-current"]))?;
        if branch.trim().is_empty() {
            processes::run(
                git::git(path).args(["switch", "-c", &format!("launcher-update-{id}")]),
                &log,
            )?;
        }
        progress("Atualizando e compilando o port selecionado com update.sh");
        processes::run(&mut script(root, path, config), &log)?;
        let after = processes::output(git::git(path).args(["rev-parse", "HEAD"]))?
            .trim()
            .to_string();
        validate(path, &after)?;
        Ok(after)
    })();
    match result {
        Ok(after) => {
            state.current = Some(after.clone());
            // A remote force-push between checks may leave HEAD unchanged.
            if after != before {
                state.previous = Some(id);
            }
            state.pending = None;
            save(folder, &state)?;
            Ok(if after == before {
                "O port selecionado já está na versão mais recente.".into()
            } else {
                "Port selecionado atualizado. A versão anterior está disponível para restauração."
                    .into()
            })
        }
        Err(error) => match restore(path, folder, &id, &log) {
            Ok(restored) => {
                state.current = Some(restored);
                state.pending = None;
                save(folder, &state)?;
                Err(LauncherError::Validation(format!(
                    "A atualização falhou e a versão anterior foi recuperada. {error}"
                )))
            }
            Err(recovery) => Err(LauncherError::Validation(format!(
                "A atualização falhou: {error}. O backup foi preservado, mas a recuperação falhou: {recovery}"
            ))),
        },
    }
}

pub fn rollback(root: &Path, progress: impl Fn(&str)) -> Result<String> {
    let _root_lock = processes::exclusive_lock(&root.join("install.lock"))?;
    idle(root)?;
    let config: LauncherConfig = ConfigStore::new(root.join("config.toml")).load()?;
    if !config.use_existing_environment && versions::load(root)?.previous.is_some() {
        super::updates::rollback_locked(root)?;
        return Ok(
            "Port selecionado restaurado para a versão anterior à última atualização.".into(),
        );
    }
    let (_, path, folder) = context(root)?;
    let _port_lock = processes::exclusive_lock(&folder.join("operation.lock"))?;
    let mut state = load(&folder)?;
    let log = root.join("logs/update-port.log");
    if let Some(id) = state.pending.clone() {
        progress("Recuperando a versão preservada antes da operação interrompida");
        state.current = Some(restore(&path, &folder, &id, &log)?);
        state.pending = None;
        save(&folder, &state)?;
        return Ok("Operação interrompida recuperada. Port restaurado.".into());
    }
    let id = state.previous.clone().ok_or_else(|| {
        LauncherError::Validation("Nenhuma versão anterior disponível para este port".into())
    })?;
    let current = state
        .current
        .as_deref()
        .ok_or_else(|| LauncherError::Validation("Estado do port incompleto".into()))?;
    versions::validate_code(&path, current)?;
    // Preserve the current executable too, so interruption cannot strand the port.
    state.pending = Some(snapshot(&path, &folder)?);
    save(&folder, &state)?;
    progress("Restaurando código e executável anteriores à última atualização");
    state.current = Some(restore(&path, &folder, &id, &log)?);
    state.previous = None;
    state.pending = None;
    save(&folder, &state)?;
    Ok("Port selecionado restaurado para a versão anterior à última atualização.".into())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{models::version::UPSTREAM_ORIGIN, test_support};

    fn run_git(path: &Path, args: &[&str], log: &Path) {
        processes::run(git::git(path).args(args), log).unwrap();
    }

    fn commit_fixture(path: &Path, log: &Path) -> String {
        run_git(path, &["add", "."], log);
        run_git(
            path,
            &[
                "-c",
                "user.name=Test",
                "-c",
                "user.email=test@example.invalid",
                "commit",
                "-qm",
                "fixture",
            ],
            log,
        );
        processes::output(git::git(path).args(["rev-parse", "HEAD"]))
            .unwrap()
            .trim()
            .into()
    }

    fn executable(path: &Path, commit: &str) -> Result<()> {
        versions::validate_revision(path, commit)?;
        require(path.join(EXE).is_file(), "Executável ausente")
    }

    #[test]
    fn selected_port_updates_once_and_restores_exact_previous_code_and_executable() {
        let temp = test_support::temporary();
        let upstream = temp.0.join("upstream");
        fs::create_dir(&upstream).unwrap();
        let log = temp.0.join("fixture.log");
        run_git(&upstream, &["init", "-qb", "main"], &log);
        fs::write(upstream.join(".gitignore"), "target/\nlocal/\n").unwrap();
        fs::write(upstream.join("version"), "old").unwrap();
        fs::write(upstream.join("update.sh"),
            "set -eu\ngit fetch origin main\ngit merge --ff-only FETCH_HEAD\nif [ -f fail ]; then echo broken > target/x86_64-pc-windows-msvc/release/victory.exe; exit 1; fi\ncp version target/x86_64-pc-windows-msvc/release/victory.exe\n").unwrap();
        let old = commit_fixture(&upstream, &log);
        let selected = temp.0.join("selected");
        processes::run(
            git::git(&temp.0)
                .args(["clone", "--quiet"])
                .arg(&upstream)
                .arg(&selected),
            &log,
        )
        .unwrap();
        run_git(
            &selected,
            &["remote", "set-url", "origin", UPSTREAM_ORIGIN],
            &log,
        );
        // Route the public URL to this local fixture without any network access.
        run_git(
            &selected,
            &[
                "config",
                &format!("url.{}.insteadOf", upstream.display()),
                UPSTREAM_ORIGIN,
            ],
            &log,
        );
        fs::create_dir_all(selected.join(EXE).parent().unwrap()).unwrap();
        fs::write(selected.join(EXE), "old-binary").unwrap();
        fs::create_dir(selected.join("local")).unwrap();
        fs::write(selected.join("local/save"), "save").unwrap();
        let other = temp.0.join("other-port");
        fs::create_dir(&other).unwrap();
        fs::write(other.join("version"), "untouched").unwrap();
        let folder = folder(&selected).unwrap();
        fs::create_dir(&folder).unwrap();
        save(
            &folder,
            &State {
                current: Some(old.clone()),
                ..State::default()
            },
        )
        .unwrap();
        fs::create_dir(temp.0.join("logs")).unwrap();
        fs::write(upstream.join("version"), "new").unwrap();
        let new = commit_fixture(&upstream, &log);
        let config = LauncherConfig {
            use_existing_environment: true,
            ..LauncherConfig::default()
        };
        let result =
            update_checkout(&temp.0, &config, &selected, &folder, &|_| {}, executable).unwrap();
        assert!(result.contains("atualizado"));
        assert_eq!(commit(&selected, &old).unwrap(), new);
        assert_eq!(fs::read_to_string(selected.join(EXE)).unwrap(), "new");
        let previous = load(&folder).unwrap().previous.unwrap();
        let result =
            update_checkout(&temp.0, &config, &selected, &folder, &|_| {}, executable).unwrap();
        assert!(result.contains("mais recente"));
        assert_eq!(
            load(&folder).unwrap().previous.as_deref(),
            Some(previous.as_str())
        );
        fs::write(upstream.join("fail"), "simulate build failure").unwrap();
        commit_fixture(&upstream, &log);
        assert!(
            update_checkout(&temp.0, &config, &selected, &folder, &|_| {}, executable).is_err()
        );
        assert_eq!(commit(&selected, &old).unwrap(), new);
        assert_eq!(fs::read_to_string(selected.join(EXE)).unwrap(), "new");
        assert_eq!(
            load(&folder).unwrap().previous.as_deref(),
            Some(previous.as_str())
        );
        assert_eq!(restore(&selected, &folder, &previous, &log).unwrap(), old);
        assert_eq!(fs::read_to_string(selected.join("version")).unwrap(), "old");
        assert_eq!(
            fs::read_to_string(selected.join(EXE)).unwrap(),
            "old-binary"
        );
        assert_eq!(
            fs::read_to_string(selected.join("local/save")).unwrap(),
            "save"
        );
        assert_eq!(
            fs::read_to_string(other.join("version")).unwrap(),
            "untouched"
        );
    }

    #[test]
    fn corrupt_backup_and_interrupted_operation_are_rejected() {
        let temp = test_support::temporary();
        let log = temp.0.join("test.log");
        run_git(&temp.0, &["init", "-q"], &log);
        fs::write(temp.0.join(".gitignore"), "target/").unwrap();
        fs::write(temp.0.join("source"), "original").unwrap();
        let old = commit_fixture(&temp.0, &log);
        fs::create_dir_all(temp.0.join(EXE).parent().unwrap()).unwrap();
        fs::write(temp.0.join(EXE), "binary").unwrap();
        let folder = folder(&temp.0).unwrap();
        fs::create_dir(&folder).unwrap();
        let id = snapshot(&temp.0, &folder).unwrap();
        save(
            &folder,
            &State {
                current: Some(old.clone()),
                pending: Some(id.clone()),
                previous: None,
            },
        )
        .unwrap();
        assert!(commit(&temp.0, &old).is_err());
        fs::write(folder.join(&id).join("victory.exe"), "corrupted").unwrap();
        assert!(restore(&temp.0, &folder, &id, &log).is_err());
        assert_eq!(fs::read_to_string(temp.0.join(EXE)).unwrap(), "binary");
    }
}
