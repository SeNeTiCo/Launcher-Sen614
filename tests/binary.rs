use std::process::Command;

#[test]
fn version_reports_the_approved_commit_without_installing_anything() {
    let output = Command::new(env!("CARGO_BIN_EXE_victory-xmem-launcher"))
        .arg("--version")
        .output()
        .unwrap();
    assert!(output.status.success());
    let stdout = String::from_utf8(output.stdout).unwrap();
    assert!(stdout.contains(victory_xmem_launcher::models::version::INITIAL_XMEM_COMMIT));
}

#[test]
fn unsupported_action_is_rejected() {
    let output = Command::new(env!("CARGO_BIN_EXE_victory-xmem-launcher"))
        .arg("--install")
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(2));
}
