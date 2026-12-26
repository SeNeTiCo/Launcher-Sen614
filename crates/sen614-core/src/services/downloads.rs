use crate::{
    error::{LauncherError, Result},
    services::{host, processes},
};
use std::{fs, path::Path, process::Command};

pub enum Digest {
    Sha256(String),
    Sha512(String),
}
impl Digest {
    fn parts(&self) -> (&'static str, &str, usize) {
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
        let actual = processes::output(host::command(program).arg("--").arg(path))?;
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
    let mut c: Command = host::command("/usr/bin/curl");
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
    if let Err(error) = processes::run(&mut c, log) {
        if matches!(
            error,
            LauncherError::External { code: Some(22), .. }
        ) {
            return Err(LauncherError::Validation(
                "O arquivo deste port não está mais disponível no servidor de origem.".into(),
            ));
        }
        return Err(error);
    }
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

#[cfg(test)]
mod tests {
    use super::*;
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
