use victory_xmem_launcher::services::{paths, tools};

#[test]
#[ignore = "Requer rede; baixa Radicle e rustup-init pinados para um HOME temporário"]
fn downloads_pinned_tools_and_initializes_rustup() {
    let progress = |message: &str| println!("{message}");
    let logs = paths::logs_dir();
    std::fs::create_dir_all(&logs).unwrap();
    let log = logs.join("network-test.log");
    let radicle = tools::ensure_radicle(&progress, &log).unwrap();
    assert!(radicle.join("rad").is_file());
    assert!(radicle.join("git-remote-rad").is_file());
    let cargo = tools::ensure_rustup(&progress, &log).unwrap();
    assert!(cargo.join("rustup").is_file());
    assert!(cargo.join("cargo").is_file());
}
