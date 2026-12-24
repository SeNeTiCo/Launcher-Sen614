use std::{fs, path::Path, process::Command};

use sen614_core::{
    error::{LauncherError, Result},
    services::{host, processes},
};

use super::contract::{INITIAL_XMEM_COMMIT, UPSTREAM_ORIGIN};

fn git_env() -> Vec<(&'static str, String)> {
    vec![
        ("GIT_CONFIG_GLOBAL", "/dev/null".into()),
        ("GIT_CONFIG_SYSTEM", "/dev/null".into()),
        ("GIT_TERMINAL_PROMPT", "0".into()),
    ]
}

fn git(dir: &Path) -> Command {
    let mut command = host::env_command("/usr/bin/git", &git_env());
    command
        .args([
            "-c",
            "core.hooksPath=/dev/null",
            "-c",
            "core.fsmonitor=false",
            "-c",
            "protocol.ext.allow=never",
            "-c",
            "http.lowSpeedLimit=1024",
            "-c",
            "http.lowSpeedTime=30",
            "-C",
        ])
        .arg(dir);
    command
}

fn valid_commit(commit: &str) -> bool {
    commit.len() == 40 && commit.bytes().all(|byte| byte.is_ascii_hexdigit())
}

fn synchronize(dir: &Path, origin: &str, commit: &str, log: &Path) -> Result<()> {
    if !valid_commit(commit) {
        return Err(LauncherError::Validation(
            "Commit deve conter 40 dígitos hexadecimais".into(),
        ));
    }
    if !dir.join(".git").exists() {
        if dir.exists()
            && fs::create_dir_all(dir).is_ok()
            && fs::read_dir(dir)
                .map_err(|error| LauncherError::io(dir, error))?
                .next()
                .is_some()
        {
            return Err(LauncherError::Validation(
                "Destino Git não está vazio".into(),
            ));
        }
        fs::create_dir_all(dir).map_err(|error| LauncherError::io(dir, error))?;
        processes::run(git(dir).args(["init", "--quiet"]), log)?;
        processes::run(git(dir).args(["remote", "add", "origin", origin]), log)?;
    }
    let remote = git(dir).args(["remote", "get-url", "origin"]).output();
    let remote_ok = remote.as_ref().is_ok_and(|output| output.status.success());
    if !remote_ok {
        let status = processes::output(git(dir).args(["status", "--porcelain=v1"]))?;
        let head_ok = git(dir)
            .args(["rev-parse", "--verify", "HEAD"])
            .output()
            .is_ok_and(|output| output.status.success());
        if head_ok || !status.trim().is_empty() {
            return Err(LauncherError::Validation(
                "Repositório existente sem origem: preservado".into(),
            ));
        }
        processes::run(git(dir).args(["remote", "add", "origin", origin]), log)?;
    }
    let actual = processes::output(git(dir).args(["remote", "get-url", "origin"]))?;
    if actual.trim() != origin {
        return Err(LauncherError::Validation("Origem Git divergente".into()));
    }
    let head = git(dir).args(["rev-parse", "--verify", "HEAD"]).output();
    let head_exists = head.as_ref().is_ok_and(|output| output.status.success());
    if head_exists {
        let status = processes::output(git(dir).args([
            "status",
            "--porcelain=v1",
            "--untracked-files=normal",
        ]))?;
        if !status.trim().is_empty() {
            return Err(LauncherError::Validation(
                "Checkout com alterações locais; preservado".into(),
            ));
        }
        if String::from_utf8_lossy(&head.unwrap().stdout).trim() == commit {
            return Ok(());
        }
    }
    processes::run(git(dir).args(["fetch", "--depth=1", "origin", commit]), log)?;
    processes::run(git(dir).args(["checkout", "--detach", commit]), log)?;
    let actual = processes::output(git(dir).args(["rev-parse", "HEAD"]))?;
    if actual.trim() != commit {
        return Err(LauncherError::Validation("Commit obtido divergente".into()));
    }
    Ok(())
}

pub fn prepare(dir: &Path, log: &Path) -> Result<()> {
    synchronize(dir, UPSTREAM_ORIGIN, INITIAL_XMEM_COMMIT, log)
}

pub fn prepare_commit(dir: &Path, commit: &str, log: &Path) -> Result<()> {
    synchronize(dir, UPSTREAM_ORIGIN, commit, log)
}

pub fn ls_remote_main() -> Result<String> {
    let mut command = host::env_command("/usr/bin/git", &git_env());
    command.args([
        "ls-remote",
        "--exit-code",
        UPSTREAM_ORIGIN,
        "refs/heads/main",
    ]);
    let output = processes::output(&mut command)?;
    let (commit, reference) = output.trim().split_once('\t').ok_or_else(|| {
        LauncherError::Validation("Resposta inválida ao consultar a branch main".into())
    })?;
    if !valid_commit(commit) || reference != "refs/heads/main" {
        return Err(LauncherError::Validation(
            "Resposta inválida ao consultar a branch main".into(),
        ));
    }
    Ok(commit.to_string())
}

pub fn validate_revision(path: &Path, commit: &str) -> Result<()> {
    if !valid_commit(commit) {
        return Err(LauncherError::Validation(
            "Commit de versão local inválido".into(),
        ));
    }
    let head = processes::output(git(path).args(["rev-parse", "HEAD"]))?;
    if head.trim() != commit {
        return Err(LauncherError::Validation(
            "Commit instalado divergente".into(),
        ));
    }
    let status =
        processes::output(git(path).args(["status", "--porcelain=v1", "--untracked-files=no"]))?;
    if !status.trim().is_empty() {
        return Err(LauncherError::Validation(
            "Código do xmem contém alterações locais".into(),
        ));
    }
    Ok(())
}

pub fn validate_code(path: &Path, commit: &str) -> Result<()> {
    let origin = processes::output(git(path).args(["remote", "get-url", "origin"]))?;
    if origin.trim() != UPSTREAM_ORIGIN {
        return Err(LauncherError::Validation(
            "Origem do checkout divergente".into(),
        ));
    }
    validate_revision(path, commit)
}

pub fn is_clean_checkout(path: &Path, commit: &str) -> bool {
    validate_revision(path, commit).is_ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn real_git_pins_commit_rejects_wrong_origin_and_preserves_edits() {
        let root = std::env::temp_dir().join(format!("sen614-xmem-git-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        fs::create_dir_all(&root).unwrap();
        let source = root.join("source");
        fs::create_dir_all(&source).unwrap();
        let log = root.join("git.log");
        processes::run(git(&source).args(["init", "--quiet"]), &log).unwrap();
        fs::write(source.join("file"), "original").unwrap();
        processes::run(git(&source).args(["add", "file"]), &log).unwrap();
        processes::run(
            git(&source).args([
                "-c",
                "user.name=Test",
                "-c",
                "user.email=test@example.invalid",
                "commit",
                "--quiet",
                "-m",
                "fixture",
            ]),
            &log,
        )
        .unwrap();
        let sha = processes::output(git(&source).args(["rev-parse", "HEAD"])).unwrap();
        let target = root.join("target");
        synchronize(&target, source.to_str().unwrap(), sha.trim(), &log).unwrap();
        synchronize(&target, source.to_str().unwrap(), sha.trim(), &log).unwrap();
        assert!(synchronize(&target, "https://example.invalid/repo", sha.trim(), &log).is_err());
        fs::write(target.join("file"), "keep").unwrap();
        assert!(synchronize(&target, source.to_str().unwrap(), sha.trim(), &log).is_err());
        assert_eq!(fs::read_to_string(target.join("file")).unwrap(), "keep");
        fs::remove_dir_all(&root).unwrap();
    }
}
