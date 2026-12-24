use std::{fs, process::Command};
use victory_xmem_launcher::{error::LauncherError, services::processes};
#[test]
fn linked_process_log_is_rejected_before_the_command_runs() {
    use std::os::unix::fs::symlink;
    let temp = std::env::temp_dir().join(format!("launcher-linked-log-{}", std::process::id()));
    fs::create_dir(&temp).unwrap();
    let document = temp.join("document.txt");
    fs::write(&document, "preserved").unwrap();
    let log = temp.join("installation.log");
    symlink(&document, &log).unwrap();
    let marker = temp.join("command-ran");
    assert!(processes::run(Command::new("/usr/bin/touch").arg(&marker), &log).is_err());
    assert!(!marker.exists());
    assert_eq!(fs::read_to_string(&document).unwrap(), "preserved");
    fs::remove_dir_all(temp).unwrap();
}

#[test]
fn operating_system_lock_prevents_concurrent_installers_and_releases_after_drop() {
    let dir = std::env::temp_dir().join(format!("launcher-lock-{}", std::process::id()));
    fs::create_dir(&dir).unwrap();
    let path = dir.join("install.lock");
    let first = processes::exclusive_lock(&path).unwrap();
    assert!(processes::exclusive_lock(&path).is_err());
    drop(first);
    let second = processes::exclusive_lock(&path).unwrap();
    drop(second);
    fs::remove_dir_all(dir).unwrap();
}
#[test]
fn real_process_preserves_arguments_and_reports_nonzero_exit() {
    let dir = std::env::temp_dir().join(format!("launcher-process-{}", std::process::id()));
    fs::create_dir(&dir).unwrap();
    let log = dir.join("process.log");
    let literal = "$HOME; $(printf injected) & characters";
    processes::run(Command::new("/usr/bin/printf").args(["%s", literal]), &log).unwrap();
    assert_eq!(fs::read_to_string(&log).unwrap(), literal);
    assert!(matches!(
        processes::run(&mut Command::new("/usr/bin/false"), &log),
        Err(LauncherError::External { code: Some(1), .. })
    ));
    use std::os::unix::fs::PermissionsExt;
    assert_eq!(
        fs::metadata(log).unwrap().permissions().mode() & 0o777,
        0o600
    );
    fs::remove_dir_all(dir).unwrap();
}
