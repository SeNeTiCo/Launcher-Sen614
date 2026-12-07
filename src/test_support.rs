use crate::{
    models::updates::{Manifest, UpdateSource},
    services::{processes, signatures::Temporary},
};
use std::{fs, path::Path};
pub(crate) fn manifest(revision: u64, sequence: u64) -> String {
    format!(
        r#"schema_version = 1
revision = {revision}
issued_at = 1000
expires_at = 2000
upstream = "https://github.com/lobomfz/VIctory-xmem"
[[releases]]
commit = "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa"
sequence = {sequence}
profile = "fedora45-v1"
setup_sha256 = "{}"
run_sha256 = "{}"
required_packages = ["git"]
"#,
        "b".repeat(64),
        "c".repeat(64)
    )
}
pub(crate) fn parsed(revision: u64, sequence: u64) -> Manifest {
    Manifest::parse(&manifest(revision, sequence), Some(1500)).unwrap()
}
pub(crate) fn keypair(dir: &Path) -> UpdateSource {
    let private = dir.join("test-private.pem");
    let public = dir.join("test-public.der");
    processes::output(
        processes::command("/usr/bin/openssl")
            .args(["genpkey", "-algorithm", "ED25519", "-out"])
            .arg(&private),
    )
    .unwrap();
    processes::output(
        processes::command("/usr/bin/openssl")
            .args(["pkey", "-in"])
            .arg(&private)
            .args(["-pubout", "-outform", "DER", "-out"])
            .arg(&public),
    )
    .unwrap();
    let der = fs::read(public).unwrap();
    assert_eq!(der.len(), 44);
    let hex = der[12..].iter().map(|b| format!("{b:02x}")).collect();
    UpdateSource {
        schema_version: 1,
        manifest_url: "https://raw.githubusercontent.com/example/launcher/main/manifest.toml"
            .into(),
        public_key_hex: hex,
    }
}
pub(crate) fn sign(dir: &Path, manifest: &Path, signature: &Path) {
    processes::output(
        processes::command("/usr/bin/openssl")
            .args(["pkeyutl", "-sign", "-rawin", "-inkey"])
            .arg(dir.join("test-private.pem"))
            .arg("-in")
            .arg(manifest)
            .arg("-out")
            .arg(signature),
    )
    .unwrap();
}
pub(crate) fn temporary() -> Temporary {
    Temporary::new(&std::env::temp_dir()).unwrap()
}
