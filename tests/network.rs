use std::{fs, path::PathBuf};
use victory_xmem_launcher::services::{
    downloads::{self, Digest},
    git,
};
struct Temporary(PathBuf);
impl Drop for Temporary {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}
#[test]
#[ignore = "Requer rede; executado explicitamente durante a validação da Fase 2"]
fn real_https_download_and_upstream_git_use_the_approved_commit() {
    let temp =
        Temporary(std::env::temp_dir().join(format!("launcher-network-{}", std::process::id())));
    fs::create_dir(&temp.0).unwrap();
    let log = temp.0.join("network.log");
    let file = temp.0.join("setup.sh");
    let digest =
        Digest::Sha256("a5514ec5627cc8b3999bfb8dd07a85aa2fc5ad830892643d2e5ca97bbc1fccbe".into());
    downloads::fetch("https://raw.githubusercontent.com/lobomfz/VIctory-xmem/b581f7e0a8086158953a64068ba29305d5450d68/setup.sh",&file,&digest,&log).unwrap();
    assert!(digest.verify(&file).unwrap());
    // A verified cache is reusable even if the next HTTPS host is unavailable.
    downloads::fetch("https://example.invalid/file", &file, &digest, &log).unwrap();
    let checkout = temp.0.join("source");
    git::prepare(&checkout, &log).unwrap();
    assert!(digest.verify(&checkout.join("setup.sh")).unwrap());
    git::prepare(&checkout, &log).unwrap();
}
