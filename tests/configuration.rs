use std::{
    fs,
    path::PathBuf,
    sync::atomic::{AtomicU64, Ordering},
};

use victory_xmem_launcher::{
    error::LauncherError,
    models::config::{LauncherConfig, MAX_CONFIG_BYTES},
    services::storage::ConfigStore,
};

static NEXT_TEST: AtomicU64 = AtomicU64::new(0);

struct TestDirectory(PathBuf);

impl TestDirectory {
    fn new() -> Self {
        let path = std::env::temp_dir().join(format!(
            "victory-launcher-test-{}-{}",
            std::process::id(),
            NEXT_TEST.fetch_add(1, Ordering::Relaxed)
        ));
        fs::create_dir(&path).unwrap();
        Self(path)
    }
}

impl Drop for TestDirectory {
    fn drop(&mut self) {
        fs::remove_dir_all(&self.0).unwrap();
    }
}

#[test]
fn loading_missing_config_does_not_create_directories() {
    let directory = TestDirectory::new();
    let path = directory.0.join("missing/config.toml");
    assert_eq!(
        ConfigStore::new(&path).load().unwrap(),
        LauncherConfig::default()
    );
    assert!(!path.parent().unwrap().exists());
}

#[test]
fn configuration_round_trip_preserves_language() {
    let directory = TestDirectory::new();
    let store = ConfigStore::new(directory.0.join("settings/config.toml"));
    let config = LauncherConfig {
        language: victory_xmem_launcher::i18n::Language::English,
        ..LauncherConfig::default()
    };
    store.save(&config).unwrap();
    assert_eq!(store.load().unwrap(), config);
    assert_eq!(
        fs::read_dir(directory.0.join("settings")).unwrap().count(),
        1
    );
}

#[test]
fn invalid_replacement_preserves_the_previous_config() {
    let directory = TestDirectory::new();
    let path = directory.0.join("config.toml");
    let store = ConfigStore::new(&path);
    store.save(&LauncherConfig::default()).unwrap();
    let previous = fs::read(&path).unwrap();
    let invalid = LauncherConfig {
        schema_version: 2,
        ..LauncherConfig::default()
    };
    assert!(matches!(
        store.save(&invalid),
        Err(LauncherError::UnsupportedSchema { .. })
    ));
    assert_eq!(fs::read(&path).unwrap(), previous);
}

#[test]
fn malformed_unknown_and_future_configuration_is_rejected() {
    assert!(LauncherConfig::from_toml("schema_version = [").is_err());
    assert!(LauncherConfig::from_toml("execute_command = 'arbitrary'").is_err());
    assert!(matches!(
        LauncherConfig::from_toml("schema_version = 2"),
        Err(LauncherError::UnsupportedSchema { .. })
    ));
}

#[test]
fn oversized_file_is_rejected() {
    let directory = TestDirectory::new();
    let path = directory.0.join("large.toml");
    fs::write(&path, " ".repeat(MAX_CONFIG_BYTES + 1)).unwrap();
    assert!(matches!(
        ConfigStore::new(path).load(),
        Err(LauncherError::ConfigTooLarge(_))
    ));
}

#[cfg(unix)]
#[test]
fn update_preferences_default_to_enabled_and_round_trip() {
    let config = LauncherConfig::from_toml("schema_version = 1").unwrap();
    assert!(config.auto_update);
    assert!(config.last_update_check.is_none());
    let config = LauncherConfig {
        auto_update: false,
        last_update_check: Some(1234),
        ..LauncherConfig::default()
    };
    let parsed = LauncherConfig::from_toml(&config.to_toml().unwrap()).unwrap();
    assert!(!parsed.auto_update);
    assert_eq!(parsed.last_update_check, Some(1234));
}

#[test]
fn configuration_file_is_private() {
    use std::os::unix::fs::PermissionsExt;
    let directory = TestDirectory::new();
    let path = directory.0.join("config.toml");
    ConfigStore::new(&path)
        .save(&LauncherConfig::default())
        .unwrap();
    assert_eq!(
        fs::metadata(path).unwrap().permissions().mode() & 0o777,
        0o600
    );
}
