use std::process::Command;

#[test]
fn version_identifies_the_fusion_binary() {
    let output = Command::new(env!("CARGO_BIN_EXE_sen614-fusion"))
        .arg("--version")
        .output()
        .unwrap();
    assert!(output.status.success());
    let stdout = String::from_utf8(output.stdout).unwrap();
    assert_eq!(
        stdout.trim(),
        format!("Sen614 {} \"Super Saiyajin 2\"", env!("CARGO_PKG_VERSION"))
    );
}

#[test]
fn fusion_reports_lmb_status_without_installing_anything() {
    let output = Command::new(env!("CARGO_BIN_EXE_sen614-fusion"))
        .arg("--lmb-status")
        .output()
        .unwrap();
    assert!(output.status.success());
    let stdout = String::from_utf8(output.stdout).unwrap();
    assert!(stdout.contains("larp-more-better"));
}

#[test]
fn fusion_reports_its_own_data_directory() {
    let output = Command::new(env!("CARGO_BIN_EXE_sen614-fusion"))
        .arg("--data-dir")
        .output()
        .unwrap();
    assert!(output.status.success());
    let stdout = String::from_utf8(output.stdout).unwrap();
    assert!(stdout.trim_end().ends_with(".local/share/sen614-fusion"));
}
