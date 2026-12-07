use crate::{
    error::{LauncherError, Result},
    models::updates::{MANIFEST_LIMIT, UpdateSource, require},
    services::{processes, storage::ConfigStore},
};
use std::{
    fs,
    io::Read,
    os::unix::fs::DirBuilderExt,
    path::{Path, PathBuf},
    sync::atomic::{AtomicU64, Ordering},
};
static NEXT: AtomicU64 = AtomicU64::new(0);
pub(crate) struct Temporary(pub PathBuf);
impl Temporary {
    pub fn new(parent: &Path) -> Result<Self> {
        for _ in 0..32 {
            let path = parent.join(format!(
                ".update-{}-{}",
                std::process::id(),
                NEXT.fetch_add(1, Ordering::Relaxed)
            ));
            match fs::DirBuilder::new().mode(0o700).create(&path) {
                Ok(()) => return Ok(Self(path)),
                Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => continue,
                Err(e) => return Err(LauncherError::io(&path, e)),
            }
        }
        Err(LauncherError::Validation(
            "Não foi possível criar diretório temporário privado".into(),
        ))
    }
}
impl Drop for Temporary {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}
pub(crate) fn read(path: &Path, limit: usize) -> Result<Vec<u8>> {
    let mut bytes = Vec::new();
    fs::File::open(path)
        .map_err(|e| LauncherError::io(path, e))?
        .take((limit + 1) as u64)
        .read_to_end(&mut bytes)
        .map_err(|e| LauncherError::io(path, e))?;
    require(bytes.len() <= limit, "Arquivo excede limite permitido")?;
    Ok(bytes)
}
pub(crate) fn read_text(path: &Path, limit: usize) -> Result<String> {
    String::from_utf8(read(path, limit)?)
        .map_err(|_| LauncherError::Validation("Arquivo deve ser UTF-8".into()))
}
pub(crate) fn sha256(path: &Path) -> Result<String> {
    let output = processes::output(processes::command("/usr/bin/sha256sum").arg("--").arg(path))?;
    let value = output.split_whitespace().next().unwrap_or("");
    require(
        crate::models::updates::hex(value, 64),
        "SHA-256 indisponível",
    )?;
    Ok(value.into())
}
pub(crate) fn verify(
    source: &UpdateSource,
    manifest: &Path,
    signature: &Path,
    work: &Path,
) -> Result<()> {
    source.validate()?;
    require(
        !read(manifest, MANIFEST_LIMIT)?.is_empty(),
        "Manifesto vazio",
    )?;
    require(
        read(signature, 64)?.len() == 64,
        "Assinatura Ed25519 deve ter 64 bytes",
    )?;
    // RFC 8410 SubjectPublicKeyInfo prefix, followed by exactly 32 raw key bytes.
    let mut der = vec![
        0x30, 0x2a, 0x30, 0x05, 0x06, 0x03, 0x2b, 0x65, 0x70, 0x03, 0x21, 0x00,
    ];
    for pair in source.public_key_hex.as_bytes().as_chunks::<2>().0 {
        let part = std::str::from_utf8(pair).expect("validated hexadecimal");
        der.push(u8::from_str_radix(part, 16).expect("validated hexadecimal"));
    }
    let key = work.join("public.der");
    ConfigStore::new(&key).write_bytes(&der)?;
    let mut command = processes::command("/usr/bin/openssl");
    command
        .env("OPENSSL_CONF", "/dev/null")
        .env_remove("OPENSSL_MODULES");
    command
        .args([
            "pkeyutl", "-verify", "-rawin", "-pubin", "-keyform", "DER", "-inkey",
        ])
        .arg(&key)
        .arg("-in")
        .arg(manifest)
        .arg("-sigfile")
        .arg(signature);
    let result = command
        .output()
        .map_err(|e| LauncherError::io("/usr/bin/openssl", e))?;
    require(
        result.status.success(),
        "Manifesto recusado: assinatura inválida ou OpenSSL sem suporte Ed25519",
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support as fixture;
    #[test]
    fn real_ed25519_rejects_tampering_wrong_keys_and_oversized_files() {
        let temp = fixture::temporary();
        let source = fixture::keypair(&temp.0);
        let manifest = temp.0.join("manifest.toml");
        let signature = temp.0.join("signature");
        fs::write(&manifest, fixture::manifest(1, 1)).unwrap();
        fixture::sign(&temp.0, &manifest, &signature);
        verify(&source, &manifest, &signature, &temp.0).unwrap();
        let other = fixture::temporary();
        let wrong = fixture::keypair(&other.0);
        assert!(verify(&wrong, &manifest, &signature, &temp.0).is_err());
        fs::write(&manifest, fixture::manifest(2, 1)).unwrap();
        assert!(verify(&source, &manifest, &signature, &temp.0).is_err());
        fs::write(&manifest, fixture::manifest(1, 1)).unwrap();
        let mut bytes = fs::read(&signature).unwrap();
        bytes[0] ^= 1;
        fs::write(&signature, &bytes).unwrap();
        assert!(verify(&source, &manifest, &signature, &temp.0).is_err());
        fs::write(&signature, [0; 63]).unwrap();
        assert!(verify(&source, &manifest, &signature, &temp.0).is_err());
        fs::write(&manifest, vec![b'x'; MANIFEST_LIMIT + 1]).unwrap();
        assert!(verify(&source, &manifest, &signature, &temp.0).is_err());
    }
}
