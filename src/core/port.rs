//! Port executable maintenance; dependency trees and user data are never removed.
use crate::{
    core::{installation::validate_artifacts, versions},
    error::{LauncherError, Result},
    models::{config::LauncherConfig, version::INITIAL_XMEM_COMMIT},
    services::{processes, storage::ConfigStore},
};
use std::{
    fs,
    path::{Path, PathBuf},
};

const EXE: &str = "target/x86_64-pc-windows-msvc/release/victory.exe";

pub fn directory(root: &Path, config: &LauncherConfig) -> Result<PathBuf> {
    if config.use_existing_environment {
        return config
            .existing_port_directory
            .clone()
            .or_else(|| {
                std::env::var_os("HOME")
                    .map(|h| PathBuf::from(h).join(".local/share/LauncherDoRafa/xmem"))
            })
            .ok_or_else(|| LauncherError::Validation("Pasta do port ausente".into()));
    }
    let commit = versions::load(root)
        .map(|s| s.current.commit)
        .unwrap_or_else(|_| INITIAL_XMEM_COMMIT.into());
    Ok(root.join("versions").join(commit))
}

pub fn installed(root: &Path, config: &LauncherConfig) -> bool {
    directory(root, config).is_ok_and(|p| p.join(EXE).is_file())
}

pub fn retained(root: &Path, config: &LauncherConfig) -> bool {
    (config.use_existing_environment || versions::load(root).is_ok())
        && directory(root, config).is_ok_and(|p| p.join("build.sh").is_file())
}

pub fn maintain(root: &Path, reinstall: bool, progress: impl Fn(&str)) -> Result<()> {
    processes::require_regular_user()?;
    let config = ConfigStore::new(root.join("config.toml")).load()?;
    let _lock = processes::exclusive_lock(&root.join("install.lock"))?;
    let active = processes::output(processes::command("/usr/bin/systemctl").args([
        "--user",
        "list-units",
        "--state=active",
        "--no-legend",
        "um-*.scope",
    ]))?;
    if !active.trim().is_empty() {
        return Err(LauncherError::Validation(
            "Encerre o jogo e a preparação antes de gerenciar o port".into(),
        ));
    }
    let path = directory(root, &config)?;
    let path = fs::canonicalize(&path).map_err(|e| LauncherError::io(&path, e))?;
    let commit = if config.use_existing_environment {
        INITIAL_XMEM_COMMIT.into()
    } else {
        versions::load(root)?.current.commit
    };
    let commit = super::port_updates::commit(&path, &commit)?;
    versions::validate_code(&path, &commit)?;
    let exe = path.join(EXE);
    let parent = exe.parent().unwrap();
    if fs::canonicalize(parent).map_err(|e| LauncherError::io(parent, e))? != parent {
        return Err(LauncherError::Validation(
            "Diretório do executável contém link simbólico".into(),
        ));
    }
    if fs::symlink_metadata(&exe).is_ok_and(|m| !m.is_file()) {
        return Err(LauncherError::Validation(
            "Executável do port não é um arquivo regular".into(),
        ));
    }
    if !reinstall {
        progress("Removendo somente o executável do port");
        fs::remove_file(&exe).map_err(|e| LauncherError::io(&exe, e))?;
        return Ok(());
    }
    // Keep the previous executable until rebuilding succeeds. Never call setup.sh,
    // cargo clean, dnf remove or remove_dir_all on this installation.
    let backup = parent.join("victory.exe.launcher-previous");
    if backup.exists() {
        return Err(LauncherError::Validation("Existe uma reinstalação interrompida; preserve victory.exe.launcher-previous e revise o log".into()));
    }
    let had_exe = exe.exists();
    if had_exe {
        fs::rename(&exe, &backup).map_err(|e| LauncherError::io(&exe, e))?;
    }
    let result = (|| {
        progress("Reconstruindo somente o port com as dependências existentes");
        let mut c = processes::command("/usr/bin/bash");
        c.arg(path.join("build.sh"))
            .current_dir(&path)
            .env("CARGO_NET_OFFLINE", "true")
            .env("RUSTUP_AUTO_INSTALL", "0")
            .env("PROFILE", "release")
            .env("PKG", "victory")
            .env_remove("RUSTC")
            .env_remove("RUSTDOC");
        let cargo = if config.use_existing_environment {
            PathBuf::from(
                std::env::var_os("HOME")
                    .ok_or_else(|| LauncherError::Validation("HOME ausente".into()))?,
            )
            .join(".cargo")
        } else {
            root.join("toolchains/cargo")
        };
        c.env(
            "PATH",
            format!("{}:/usr/bin:/bin", cargo.join("bin").display()),
        );
        if !config.use_existing_environment {
            c.env("CARGO_HOME", &cargo)
                .env("RUSTUP_HOME", root.join("toolchains/rustup"));
        }
        fs::create_dir_all(root.join("logs")).map_err(|e| LauncherError::io(root, e))?;
        processes::run(&mut c, &root.join("logs/reinstall-port.log"))?;
        validate_artifacts(&path)
    })();
    if let Err(error) = result {
        if had_exe {
            fs::rename(&backup, &exe).map_err(|e| LauncherError::io(&backup, e))?;
        }
        return Err(error);
    }
    if had_exe {
        fs::remove_file(&backup).map_err(|e| LauncherError::io(&backup, e))?;
    }
    Ok(())
}
