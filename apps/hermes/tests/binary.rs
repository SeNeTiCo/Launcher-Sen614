use std::process::Command;

#[test]
fn version_reports_the_launcher_version_without_installing_anything() {
    let output = Command::new(env!("CARGO_BIN_EXE_victory-xmem-launcher"))
        .arg("--version")
        .output()
        .unwrap();
    assert!(output.status.success());
    let stdout = String::from_utf8(output.stdout).unwrap();
    assert_eq!(
        stdout.trim(),
        format!("Sen614 {} \"Hermes\"", env!("CARGO_PKG_VERSION"))
    );
}

#[test]
fn unsupported_action_is_rejected() {
    let output = Command::new(env!("CARGO_BIN_EXE_victory-xmem-launcher"))
        .arg("--install")
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(2));
}
