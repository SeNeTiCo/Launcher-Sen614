use crate::{
    error::{LauncherError, Result},
    services::{host, processes},
};
use std::{
    collections::BTreeMap,
    fs,
    path::{Path, PathBuf},
    process::Command,
};

pub const RID_BARE: &str = "z2K8fticzSEZb5PF9YDFk2GHY3V3b";
pub const DELEGATE_NID: &str = "z6MkkqggdCL9gzKmDcrEYVjT4NW5TbB8E6jmkrnW34sj9oih";
const RAD_ID_ROOT: &str = "d46a0e37432b76d7589eca41e84a4f349a6ab68d";
const MAIN_ANCHOR_COMMIT: &str = "bd66bedcb0c35edd55cee7e90a3a0a9e207dce47";
const DELEGATE_PUBLIC_KEY_PEM: &str = "\
-----BEGIN PUBLIC KEY-----\n\
MCowBQYDK2VwAyEAXuTCGhW0llFE1Mc4o1AM+Hi7NG7XFqrWxou2vnM0Z8o=\n\
-----END PUBLIC KEY-----\n";
const MAX_VERIFY_BLOB_BYTES: usize = 512 * 1024;
const HTTPS_SEEDS: [&str; 3] = [
    "iris.radicle.network",
    "seed.radicle.garden",
    "oak.radicle.garden",
];

fn git_env() -> Vec<(&'static str, String)> {
    vec![
        ("GIT_CONFIG_GLOBAL", "/dev/null".into()),
        ("GIT_CONFIG_SYSTEM", "/dev/null".into()),
        ("GIT_TERMINAL_PROMPT", "0".into()),
        ("GIT_ASKPASS", String::new()),
        ("SSH_ASKPASS", String::new()),
        ("SSH_ASKPASS_REQUIRE", "never".into()),
        ("GIT_NO_REPLACE_OBJECTS", "1".into()),
        ("LC_ALL", "C".into()),
    ]
}

fn git_command(timeout_secs: u64, repo: &Path) -> Command {
    let env = git_env();
    let mut cmd = host::env_command("/usr/bin/timeout", &env);
    cmd.args(["-k", "3", &timeout_secs.to_string(), "/usr/bin/git"])
        .args([
            "-c",
            "core.hooksPath=/dev/null",
            "-c",
            "core.fsmonitor=false",
            "-c",
            "core.askPass=",
            "-c",
            "credential.helper=",
            "-c",
            "protocol.ext.allow=never",
            "-c",
            "http.lowSpeedLimit=1024",
            "-c",
            "http.lowSpeedTime=30",
            "--git-dir",
        ])
        .arg(repo);
    cmd
}

fn git_output(timeout_secs: u64, repo: &Path, args: &[&str]) -> Result<Vec<u8>> {
    let mut cmd = git_command(timeout_secs, repo);
    cmd.args(args);
    let out = cmd
        .stdin(std::process::Stdio::null())
        .output()
        .map_err(|e| LauncherError::io("/usr/bin/git", e))?;
    if !out.status.success() {
        let stderr = String::from_utf8_lossy(&out.stderr).trim().to_string();
        return Err(LauncherError::Validation(if stderr.is_empty() {
            format!("git terminou com código {:?}", out.status.code())
        } else {
            format!("git falhou: {stderr}")
        }));
    }
    Ok(out.stdout)
}

fn git_text(timeout_secs: u64, repo: &Path, args: &[&str]) -> Result<String> {
    let bytes = git_output(timeout_secs, repo, args)?;
    String::from_utf8(bytes)
        .map_err(|_| LauncherError::Validation("Saída do git não é UTF-8 válida".into()))
}

fn git_cat_blob(repo: &Path, spec: &str) -> Result<Vec<u8>> {
    let bytes = git_output(20, repo, &["cat-file", "blob", spec])?;
    if bytes.len() > MAX_VERIFY_BLOB_BYTES {
        return Err(LauncherError::Validation(format!(
            "Objeto de verificação excede o limite: {spec}"
        )));
    }
    Ok(bytes)
}

fn git_rev_parse(repo: &Path, spec: &str) -> Result<String> {
    let oid = git_text(15, repo, &["rev-parse", "--verify", spec])?
        .trim()
        .to_string();
    if !valid_oid(&oid) {
        return Err(LauncherError::Validation(format!(
            "Referência git inválida: {spec}"
        )));
    }
    Ok(oid)
}

pub fn is_bare_repo(repo: &Path) -> bool {
    repo.is_dir()
        && git_text(10, repo, &["rev-parse", "--is-bare-repository"])
            .map(|text| text.trim() == "true")
            .unwrap_or(false)
}

fn init_bare_repo(repo: &Path, log: &Path) -> Result<()> {
    fs::create_dir_all(repo).map_err(|e| LauncherError::io(repo, e))?;
    if is_bare_repo(repo) {
        return Ok(());
    }
    let env = git_env();
    let mut cmd = host::env_command("/usr/bin/git", &env);
    cmd.args(["init", "--bare", "--quiet", "--initial-branch=main"])
        .arg(repo);
    processes::run_capture(&mut cmd, log)?;
    Ok(())
}

fn valid_oid(oid: &str) -> bool {
    oid.len() == 40 && oid.bytes().all(|b| b.is_ascii_hexdigit())
}

pub fn parse_signed_refs(text: &str) -> Result<BTreeMap<String, String>> {
    let mut map = BTreeMap::new();
    for raw in text.lines() {
        let line = raw.trim();
        if line.is_empty() {
            continue;
        }
        let Some((oid, name)) = line.split_once(' ') else {
            return Err(LauncherError::Validation(
                "Lista de refs assinadas inválida".into(),
            ));
        };
        if !valid_oid(oid) || name.is_empty() || name.contains('\0') {
            return Err(LauncherError::Validation(
                "Lista de refs assinadas inválida".into(),
            ));
        }
        if name == "rad/sigrefs" || name == "refs/rad/sigrefs" {
            continue;
        }
        let normalized = name.strip_prefix("refs/").unwrap_or(name).to_string();
        map.insert(normalized, oid.to_ascii_lowercase());
    }
    if !map.contains_key("heads/main") || !map.contains_key("rad/id") {
        return Err(LauncherError::Validation(
            "Refs assinadas do PengVIn incompletas".into(),
        ));
    }
    Ok(map)
}

pub fn parse_actual_refs(text: &str) -> Result<BTreeMap<String, String>> {
    let mut map = BTreeMap::new();
    for raw in text.lines() {
        let line = raw.trim();
        if line.is_empty() {
            continue;
        }
        let Some((oid, name)) = line.split_once(' ') else {
            return Err(LauncherError::Validation(
                "Lista de refs baixadas inválida".into(),
            ));
        };
        if !valid_oid(oid) || name.is_empty() {
            return Err(LauncherError::Validation(
                "Lista de refs baixadas inválida".into(),
            ));
        }
        let normalized = name.strip_prefix("refs/").unwrap_or(name).to_string();
        if normalized == "rad/sigrefs" || normalized == "rad/sigrefs-parent" {
            continue;
        }
        map.insert(normalized, oid.to_ascii_lowercase());
    }
    Ok(map)
}

pub fn verify_ref_lists(
    signed: &BTreeMap<String, String>,
    actual: &BTreeMap<String, String>,
) -> Result<()> {
    for (name, actual_oid) in actual {
        let Some(expected_oid) = signed.get(name) else {
            return Err(LauncherError::Validation(
                "As refs baixadas não correspondem às refs assinadas pelo PengVIn".into(),
            ));
        };
        if expected_oid != actual_oid {
            return Err(LauncherError::Validation(
                "As refs baixadas não correspondem às refs assinadas pelo PengVIn".into(),
            ));
        }
    }
    for required in ["heads/main", "rad/id"] {
        let (Some(expected), Some(found)) = (signed.get(required), actual.get(required)) else {
            return Err(LauncherError::Validation(
                "Refs assinadas do PengVIn incompletas".into(),
            ));
        };
        if expected != found {
            return Err(LauncherError::Validation(
                "As refs baixadas não correspondem às refs assinadas pelo PengVIn".into(),
            ));
        }
    }
    Ok(())
}

fn verify_ed25519(refs_bytes: &[u8], sig_bytes: &[u8]) -> Result<()> {
    let dir = host::HostTempDir::new("pengvin-verify")?;
    let pem_path = dir.path().join("delegate.pem");
    let refs_path = dir.path().join("refs");
    let sig_path = dir.path().join("signature.bin");
    fs::write(&pem_path, DELEGATE_PUBLIC_KEY_PEM).map_err(|e| LauncherError::io(&pem_path, e))?;
    fs::write(&refs_path, refs_bytes).map_err(|e| LauncherError::io(&refs_path, e))?;
    fs::write(&sig_path, sig_bytes).map_err(|e| LauncherError::io(&sig_path, e))?;
    let mut cmd = host::command("/usr/bin/openssl");
    cmd.args(["pkeyutl", "-verify", "-pubin", "-rawin", "-inkey"])
        .arg(&pem_path)
        .arg("-in")
        .arg(&refs_path)
        .arg("-sigfile")
        .arg(&sig_path);
    let out = cmd
        .stdin(std::process::Stdio::null())
        .output()
        .map_err(|e| {
            LauncherError::Validation(format!(
                "Assinatura HTTPS do PengVIn inválida ou openssl indisponível: {e}"
            ))
        })?;
    if !out.status.success() {
        let detail = String::from_utf8_lossy(&out.stderr).trim().to_string();
        return Err(LauncherError::Validation(format!(
            "Assinatura HTTPS do PengVIn inválida ou openssl indisponível: {detail}"
        )));
    }
    Ok(())
}

fn verify_fetched_repo(repo: &Path) -> Result<(String, String, String)> {
    let ns_prefix = format!("refs/namespaces/{DELEGATE_NID}/refs");
    let sigrefs_commit = git_rev_parse(repo, &format!("{ns_prefix}/rad/sigrefs^{{commit}}"))?;
    let main_commit = git_rev_parse(repo, &format!("{ns_prefix}/heads/main^{{commit}}"))?;
    let rad_id_commit = git_rev_parse(repo, &format!("{ns_prefix}/rad/id^{{commit}}"))?;

    let refs_bytes = git_cat_blob(repo, &format!("{sigrefs_commit}:refs"))?;
    let sig_bytes = git_cat_blob(repo, &format!("{sigrefs_commit}:signature"))?;
    verify_ed25519(&refs_bytes, &sig_bytes)?;

    let refs_text = String::from_utf8(refs_bytes)
        .map_err(|_| LauncherError::Validation("Refs assinadas não são UTF-8".into()))?;
    let signed = parse_signed_refs(&refs_text)?;

    let actual_text = git_text(
        20,
        repo,
        &[
            "for-each-ref",
            "--format=%(objectname) %(refname:strip=3)",
            &ns_prefix,
        ],
    )?;
    let actual = parse_actual_refs(&actual_text)?;
    verify_ref_lists(&signed, &actual)?;

    // Verify signed rad/id lineage and main anchor commit.
    let rad_id_ok = git_output(
        15,
        repo,
        &["merge-base", "--is-ancestor", RAD_ID_ROOT, &rad_id_commit],
    )
    .is_ok();
    if !rad_id_ok {
        return Err(LauncherError::Validation(
            "Raiz assinada do PengVIn divergente".into(),
        ));
    }
    let main_ok = git_output(
        15,
        repo,
        &[
            "merge-base",
            "--is-ancestor",
            MAIN_ANCHOR_COMMIT,
            &main_commit,
        ],
    )
    .is_ok();
    if !main_ok {
        return Err(LauncherError::Validation(
            "A release baixada não descende do histórico oficial do PengVIn".into(),
        ));
    }

    Ok((main_commit, rad_id_commit, sigrefs_commit))
}

fn fallback_refspecs() -> Vec<String> {
    let ns = format!("refs/namespaces/{DELEGATE_NID}/refs");
    vec![
        format!("+{ns}/heads/*:{ns}/heads/*"),
        format!("+{ns}/rad/*:{ns}/rad/*"),
        format!("+{ns}/cobs/xyz.radicle.id/*:{ns}/cobs/xyz.radicle.id/*"),
    ]
}

/// Fetches the PengVIn Radicle repository over HTTPS from public Radicle seeds,
/// verifies the delegate Ed25519 signature over `rad/sigrefs` and commit
/// ancestry, and populates `storage` as a valid bare repository.
pub fn fetch_verified_storage(
    storage: &Path,
    log: &Path,
    progress: &dyn Fn(&str),
) -> Result<PathBuf> {
    let parent = storage
        .parent()
        .ok_or_else(|| LauncherError::Validation("Destino do PengVIn inválido".into()))?;
    fs::create_dir_all(parent).map_err(|e| LauncherError::io(parent, e))?;

    let staging = parent.join(format!(".pengvin-https-{}", std::process::id()));
    let _ = fs::remove_dir_all(&staging);
    init_bare_repo(&staging, log)?;

    let refspecs = fallback_refspecs();

    let mut last_error = None;
    let mut verified = None;
    for host_name in HTTPS_SEEDS {
        let url = format!("https://{host_name}/{RID_BARE}.git");
        progress(&format!(
            "Baixando fonte assinada do PengVIn via HTTPS ({host_name})…"
        ));
        let mut fetch = git_command(180, &staging);
        fetch.args([
            "fetch",
            "--quiet",
            "--no-tags",
            "--no-write-fetch-head",
            "--no-recurse-submodules",
            "--no-auto-maintenance",
            &url,
        ]);
        for spec in &refspecs {
            fetch.arg(spec);
        }
        match processes::run_capture(&mut fetch, log) {
            Ok(_) => match verify_fetched_repo(&staging) {
                Ok(commits) => {
                    verified = Some(commits);
                    break;
                }
                Err(error) => {
                    last_error = Some(error);
                }
            },
            Err(error) => {
                last_error = Some(error);
            }
        }
    }

    let Some((main_commit, rad_id_commit, sigrefs_commit)) = verified else {
        let _ = fs::remove_dir_all(&staging);
        return Err(last_error.unwrap_or_else(|| {
            LauncherError::Validation(
                "Não foi possível baixar a fonte assinada do PengVIn via HTTPS".into(),
            )
        }));
    };

    for (ref_name, oid) in [
        ("refs/heads/main", &main_commit),
        ("refs/rad/id", &rad_id_commit),
        ("refs/rad/sigrefs", &sigrefs_commit),
    ] {
        git_output(15, &staging, &["update-ref", ref_name, oid])?;
    }
    git_output(15, &staging, &["symbolic-ref", "HEAD", "refs/heads/main"])?;

    if storage.exists() {
        fs::remove_dir_all(storage).map_err(|e| LauncherError::io(storage, e))?;
    }
    fs::rename(&staging, storage).map_err(|e| LauncherError::io(storage, e))?;
    progress("Fonte assinada do PengVIn obtida via HTTPS e verificada.");
    Ok(storage.to_path_buf())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn signed_refs_parsing_and_verification_rejects_mismatches() {
        let main = "a".repeat(40);
        let rad_id = "b".repeat(40);
        let text = format!("{main} heads/main\n{rad_id} rad/id\n");
        let signed = parse_signed_refs(&text).unwrap();
        let actual = parse_actual_refs(&format!(
            "{main} refs/heads/main\n{rad_id} refs/rad/id\n"
        ))
        .unwrap();
        verify_ref_lists(&signed, &actual).unwrap();

        let tampered = parse_actual_refs(&format!(
            "{} refs/heads/main\n{rad_id} refs/rad/id\n",
            "c".repeat(40)
        ))
        .unwrap();
        assert!(verify_ref_lists(&signed, &tampered).is_err());
    }

    #[test]
    fn https_git_env_blocks_askpass_and_prompts() {
        let env = git_env();
        assert!(env.contains(&("GIT_TERMINAL_PROMPT", "0".into())));
        assert!(env.contains(&("GIT_ASKPASS", String::new())));
        assert!(env.contains(&("SSH_ASKPASS", String::new())));
        assert!(env.contains(&("SSH_ASKPASS_REQUIRE", "never".into())));
    }

    #[test]
    fn verify_ed25519_reads_key_from_host_shared_temp_dir() {
        let err = verify_ed25519(b"payload", &[0u8; 64]).unwrap_err().to_string();
        assert!(
            !err.contains("No such file or directory"),
            "openssl failed to open delegate.pem across sandbox boundary: {err}"
        );
    }

    #[test]
    fn fallback_refspecs_include_radicle_identity_cob_and_rad_refs() {
        let specs = fallback_refspecs();
        assert!(specs.iter().any(|s| s.contains("/heads/*:")));
        assert!(specs.iter().any(|s| s.contains("/rad/*:")));
        assert!(specs.iter().any(|s| s.contains("/cobs/xyz.radicle.id/*:")));
    }
}
