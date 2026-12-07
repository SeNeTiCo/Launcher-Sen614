use crate::{
    error::{LauncherError, Result},
    services::processes,
};
use std::{fs, path::Path, process::Command};

pub enum Digest {
    Sha256(String),
    Sha512(String),
}
impl Digest {
    fn parts(&self) -> (&str, &str, usize) {
        match self {
            Self::Sha256(s) => ("/usr/bin/sha256sum", s, 64),
            Self::Sha512(s) => ("/usr/bin/sha512sum", s, 128),
        }
    }
    pub fn verify(&self, path: &Path) -> Result<bool> {
        let (program, expected, len) = self.parts();
        if expected.len() != len || !expected.bytes().all(|x| x.is_ascii_hexdigit()) {
            return Err(LauncherError::Validation("Hash inválido".into()));
        }
        let actual = processes::output(processes::command(program).arg("--").arg(path))?;
        Ok(actual
            .split_whitespace()
            .next()
            .is_some_and(|s| s.eq_ignore_ascii_case(expected)))
    }
}
pub fn fetch(url: &str, target: &Path, digest: &Digest, log: &Path) -> Result<()> {
    validate_url(url)?;
    if target.is_file() && digest.verify(target)? {
        return Ok(());
    }
    let parent = target
        .parent()
        .ok_or_else(|| LauncherError::Validation("Destino de download inválido".into()))?;
    fs::create_dir_all(parent).map_err(|e| LauncherError::io(parent, e))?;
    let partial = target.with_extension("part");
    // An existing partial is not trusted or executed. A verified file replaces it.
    if partial
        .symlink_metadata()
        .is_ok_and(|m| m.file_type().is_symlink())
    {
        return Err(LauncherError::Validation(
            "Download parcial não pode ser um link simbólico".into(),
        ));
    }
    let mut c: Command = processes::command("/usr/bin/curl");
    c.arg("--disable")
        .args([
            "--fail",
            "--location",
            "--proto",
            "=https",
            "--proto-redir",
            "=https",
            "--retry",
            "3",
            "--connect-timeout",
            "30",
            "--max-time",
            "3600",
            "--max-filesize",
            "2147483648",
            "--output",
        ])
        .arg(&partial)
        .arg("--")
        .arg(url);
    processes::run(&mut c, log)?;
    if !digest.verify(&partial)? {
        return Err(LauncherError::Validation(
            "Download recusado: hash divergente".into(),
        ));
    }
    fs::rename(&partial, target).map_err(|e| LauncherError::io(target, e))?;
    Ok(())
}
fn validate_url(url: &str) -> Result<()> {
    let Some(rest) = url.strip_prefix("https://") else {
        return Err(LauncherError::Validation("Download requer HTTPS".into()));
    };
    let host = rest.split('/').next().unwrap_or("");
    if host.is_empty()
        || host.contains('@')
        || url.chars().any(|c| c.is_control() || c.is_whitespace())
    {
        return Err(LauncherError::Validation(
            "Endereço de download inválido".into(),
        ));
    }
    Ok(())
}
pub(crate) fn fetch_manifest_part(
    url: &str,
    target: &Path,
    max_size: usize,
    log: &Path,
) -> Result<()> {
    validate_url(url)?;
    // Only called with a fresh private directory. Authentication happens before parsing.
    let mut command = processes::command("/usr/bin/curl");
    command
        .arg("--disable")
        .args([
            "--fail",
            "--silent",
            "--show-error",
            "--location",
            "--max-redirs",
            "5",
            "--proto",
            "=https",
            "--proto-redir",
            "=https",
            "--connect-timeout",
            "10",
            "--max-time",
            "45",
            "--max-filesize",
        ])
        .arg(max_size.to_string())
        .arg("--output")
        .arg(target)
        .arg("--")
        .arg(url);
    processes::run(&mut command, log)?;
    crate::models::updates::require(
        target
            .metadata()
            .map_err(|e| LauncherError::io(target, e))?
            .len()
            <= max_size as u64,
        "Resposta de atualização excede limite",
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    #[ignore = "Requer rede; valida o transporte HTTPS limitado da Fase 4"]
    fn real_https_transport_respects_size_limits() {
        let temp = crate::test_support::temporary();
        let target = temp.0.join("data");
        let log = temp.0.join("https.log");
        let url = "https://raw.githubusercontent.com/lobomfz/VIctory-xmem/b581f7e0a8086158953a64068ba29305d5450d68/setup.sh";
        fetch_manifest_part(url, &target, crate::models::updates::MANIFEST_LIMIT, &log).unwrap();
        assert!(
            Digest::Sha256(
                "a5514ec5627cc8b3999bfb8dd07a85aa2fc5ad830892643d2e5ca97bbc1fccbe".into()
            )
            .verify(&target)
            .unwrap()
        );
        let rejected = temp.0.join("too-large");
        assert!(fetch_manifest_part(url, &rejected, 64, &log).is_err());
        assert!(rejected.metadata().is_err() || rejected.metadata().unwrap().len() <= 64);
    }
    #[test]
    fn failed_connection_does_not_promote_untrusted_downloads() {
        let temp = crate::test_support::temporary();
        let target = temp.0.join("manifest.toml");
        assert!(
            fetch_manifest_part(
                "https://127.0.0.1:1/manifest.toml",
                &target,
                1024,
                &temp.0.join("network.log")
            )
            .is_err()
        );
        assert!(!target.exists());
    }
    #[test]
    fn real_hash_detects_corruption_and_rejects_unsafe_urls() {
        let path = std::env::temp_dir().join(format!("launcher-hash-{}", std::process::id()));
        fs::write(&path, "abc").unwrap();
        let d = Digest::Sha256(
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad".into(),
        );
        assert!(d.verify(&path).unwrap());
        fs::write(&path, "changed").unwrap();
        assert!(!d.verify(&path).unwrap());
        assert!(validate_url("http://example.com").is_err());
        assert!(validate_url("https://user:password@example.com/file").is_err());
        assert!(validate_url("https://example.com/\n--insecure").is_err());
        fs::remove_file(path).unwrap();
    }
}
