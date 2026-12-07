use crate::{
    error::{LauncherError, Result},
    models::version::{INITIAL_XMEM_COMMIT, UPSTREAM_ORIGIN},
    services::processes,
};
use std::{fs, path::Path, process::Command};
pub(crate) fn git(dir: &Path) -> Command {
    let mut c = processes::command("/usr/bin/git");
    c.env("GIT_CONFIG_GLOBAL", "/dev/null")
        .env("GIT_CONFIG_SYSTEM", "/dev/null")
        .env("GIT_TERMINAL_PROMPT", "0");
    c.args([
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
    c
}
fn synchronize(dir: &Path, origin: &str, commit: &str, log: &Path) -> Result<()> {
    if commit.len() != 40 || !commit.bytes().all(|x| x.is_ascii_hexdigit()) {
        return Err(LauncherError::Validation(
            "Commit deve conter 40 dígitos hexadecimais".into(),
        ));
    }
    if !dir.join(".git").exists() {
        if dir.exists()
            && fs::read_dir(dir)
                .map_err(|e| LauncherError::io(dir, e))?
                .next()
                .is_some()
        {
            return Err(LauncherError::Validation(
                "Destino Git não está vazio".into(),
            ));
        }
        fs::create_dir_all(dir).map_err(|e| LauncherError::io(dir, e))?;
        processes::run(git(dir).args(["init", "--quiet"]), log)?;
        processes::run(git(dir).args(["remote", "add", "origin", origin]), log)?;
    }
    let remote = git(dir)
        .args(["remote", "get-url", "origin"])
        .output()
        .map_err(|e| LauncherError::io(dir, e))?;
    if !remote.status.success() {
        let status = processes::output(git(dir).args(["status", "--porcelain=v1"]))?;
        let head = git(dir)
            .args(["rev-parse", "--verify", "HEAD"])
            .output()
            .map_err(|e| LauncherError::io(dir, e))?;
        if head.status.success() || !status.trim().is_empty() {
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
    let head = git(dir)
        .args(["rev-parse", "--verify", "HEAD"])
        .output()
        .map_err(|e| LauncherError::io(dir, e))?;
    if head.status.success() {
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
        if String::from_utf8_lossy(&head.stdout).trim() == commit {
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
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn real_git_pins_commit_rejects_wrong_origin_and_preserves_edits() {
        let root = std::env::temp_dir().join(format!("launcher-git-{}", std::process::id()));
        fs::create_dir(&root).unwrap();
        let source = root.join("source");
        fs::create_dir(&source).unwrap();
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
        fs::create_dir(&target).unwrap();
        processes::run(git(&target).args(["init", "--quiet"]), &log).unwrap();
        synchronize(&target, source.to_str().unwrap(), sha.trim(), &log).unwrap();
        synchronize(&target, source.to_str().unwrap(), sha.trim(), &log).unwrap();
        assert!(synchronize(&target, "https://example.invalid/repo", sha.trim(), &log).is_err());
        fs::write(target.join("file"), "keep").unwrap();
        assert!(synchronize(&target, source.to_str().unwrap(), sha.trim(), &log).is_err());
        assert_eq!(fs::read_to_string(target.join("file")).unwrap(), "keep");
        fs::remove_dir_all(root).unwrap();
    }
}

pub(crate) fn prepare_incremental(
    root: &Path,
    commit: &str,
    seed: &Path,
    log: &Path,
) -> Result<std::path::PathBuf> {
    let target = root.join("versions").join(commit);
    incremental(
        &root.join("source.git"),
        &target,
        UPSTREAM_ORIGIN,
        commit,
        Some(seed),
        log,
    )?;
    Ok(target)
}
fn incremental(
    cache: &Path,
    target: &Path,
    origin: &str,
    commit: &str,
    seed: Option<&Path>,
    log: &Path,
) -> Result<()> {
    use crate::models::updates::{hex, require};
    require(hex(commit, 40), "Commit incremental inválido")?;
    if !cache.exists() {
        fs::create_dir(cache).map_err(|e| LauncherError::io(cache, e))?;
        processes::run(git(cache).args(["init", "--bare", "--quiet"]), log)?;
    }
    require(
        processes::output(git(cache).args(["rev-parse", "--is-bare-repository"]))?.trim() == "true",
        "Cache Git inválido",
    )?;
    let remote = git(cache)
        .args(["remote", "get-url", "origin"])
        .output()
        .map_err(|e| LauncherError::io(cache, e))?;
    if !remote.status.success() {
        require(
            processes::output(git(cache).args(["for-each-ref", "--format=%(refname)"]))?
                .trim()
                .is_empty(),
            "Cache Git sem origem contém referências; preservado",
        )?;
        processes::run(git(cache).args(["remote", "add", "origin", origin]), log)?;
    }
    require(
        processes::output(git(cache).args(["remote", "get-url", "origin"]))?.trim() == origin,
        "Origem do cache Git divergente",
    )?;
    if let Some(seed) = seed {
        let head = processes::output(git(seed).args(["rev-parse", "HEAD"]))?;
        let head = head.trim();
        require(hex(head, 40), "Checkout de origem local inválido")?;
        if !has_commit(cache, head)? {
            processes::run(
                git(cache)
                    .args(["fetch", "--no-tags", "--depth=1"])
                    .arg(seed)
                    .arg(head),
                log,
            )?;
            processes::run(
                git(cache).args(["update-ref", &format!("refs/launcher/{head}"), head]),
                log,
            )?;
        }
    }
    if !has_commit(cache, commit)? {
        processes::run(
            git(cache).args(["fetch", "--no-tags", "--depth=1", "origin", commit]),
            log,
        )?;
    }
    processes::run(
        git(cache).args(["update-ref", &format!("refs/launcher/{commit}"), commit]),
        log,
    )?;
    if target.exists() {
        require(
            processes::output(git(target).args(["rev-parse", "HEAD"]))?.trim() == commit
                && processes::output(git(target).args([
                    "status",
                    "--porcelain=v1",
                    "--untracked-files=no",
                ]))?
                .trim()
                .is_empty(),
            "Candidato existente contém alterações; preservado",
        )?;
    } else {
        if let Some(parent) = target.parent() {
            fs::create_dir_all(parent).map_err(|e| LauncherError::io(parent, e))?;
        }
        processes::run(
            git(cache)
                .args(["worktree", "add", "--detach"])
                .arg(target)
                .arg(commit),
            log,
        )?;
    }
    require(
        processes::output(git(target).args(["remote", "get-url", "origin"]))?.trim() == origin,
        "Origem do candidato divergente",
    )
}
fn has_commit(repo: &Path, commit: &str) -> Result<bool> {
    let output = git(repo)
        .args(["cat-file", "-e", &format!("{commit}^{{commit}}")])
        .output()
        .map_err(|e| LauncherError::io(repo, e))?;
    Ok(output.status.success())
}
#[cfg(test)]
mod incremental_tests {
    use super::*;
    #[test]
    fn real_shared_git_keeps_old_worktree_and_reuses_objects() {
        let dir =
            std::env::temp_dir().join(format!("launcher-git-incremental-{}", std::process::id()));
        fs::create_dir(&dir).unwrap();
        let source = dir.join("origin");
        fs::create_dir(&source).unwrap();
        let log = dir.join("git.log");
        processes::run(git(&source).args(["init", "--quiet"]), &log).unwrap();
        let mut commits = Vec::new();
        for text in ["first", "second"] {
            fs::write(source.join("file"), text).unwrap();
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
                    text,
                ]),
                &log,
            )
            .unwrap();
            commits.push(
                processes::output(git(&source).args(["rev-parse", "HEAD"]))
                    .unwrap()
                    .trim()
                    .to_string(),
            );
        }
        let cache = dir.join("cache.git");
        let first = dir.join("first");
        let second = dir.join("second");
        incremental(
            &cache,
            &first,
            source.to_str().unwrap(),
            &commits[0],
            None,
            &log,
        )
        .unwrap();
        incremental(
            &cache,
            &second,
            source.to_str().unwrap(),
            &commits[1],
            Some(&first),
            &log,
        )
        .unwrap();
        assert_eq!(fs::read_to_string(first.join("file")).unwrap(), "first");
        assert_eq!(fs::read_to_string(second.join("file")).unwrap(), "second");
        assert!(has_commit(&cache, &commits[0]).unwrap());
        assert!(has_commit(&cache, &commits[1]).unwrap());
        assert!(first.join(".git").is_file() && second.join(".git").is_file());
        fs::write(second.join("file"), "keep changes").unwrap();
        assert!(
            incremental(
                &cache,
                &second,
                source.to_str().unwrap(),
                &commits[1],
                None,
                &log
            )
            .is_err()
        );
        assert_eq!(
            fs::read_to_string(second.join("file")).unwrap(),
            "keep changes"
        );
        assert!(
            incremental(
                &cache,
                &dir.join("third"),
                "https://example.invalid/wrong",
                &commits[1],
                None,
                &log
            )
            .is_err()
        );
        fs::remove_dir_all(dir).unwrap();
    }
}
