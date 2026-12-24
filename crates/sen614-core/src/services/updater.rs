use crate::{
    error::{LauncherError, Result},
    services::{
        downloads::{self, Digest},
        host, paths, processes,
    },
};
use serde::{Deserialize, Serialize};
use std::{
    fs,
    os::unix::fs::PermissionsExt,
    path::{Path, PathBuf},
    time::{SystemTime, UNIX_EPOCH},
};

pub const APP_ID: &str = "io.github.senetico.Sen614";
pub const LATEST_URL: &str =
    "https://github.com/SeNeTiCo/launcher-Sen614/releases/latest/download/latest.json";
const RELEASES_BASE: &str = "https://github.com/SeNeTiCo/launcher-Sen614/releases/download";
const MAX_LATEST_BYTES: usize = 64 * 1024;
const MAX_BUNDLE_BYTES: u64 = 1024 * 1024 * 1024;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct UpdateInfo {
    pub version: String,
    pub tag: String,
    pub asset: String,
    pub sha256: String,
    pub size: Option<u64>,
}

pub fn current_version() -> &'static str {
    env!("CARGO_PKG_VERSION")
}

pub fn now_epoch() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs()
}

fn parse_version(value: &str) -> Option<Vec<u64>> {
    let value = value.trim().trim_start_matches('v');
    let numeric = value.split(['-', '+']).next()?;
    if numeric.is_empty() {
        return None;
    }
    let parts: Option<Vec<u64>> = numeric.split('.').map(|part| part.parse().ok()).collect();
    let parts = parts?;
    (!parts.is_empty()).then_some(parts)
}

pub fn is_newer(current: &str, candidate: &str) -> bool {
    let (Some(current), Some(candidate)) = (parse_version(current), parse_version(candidate))
    else {
        return false;
    };
    let length = current.len().max(candidate.len());
    for index in 0..length {
        let left = current.get(index).copied().unwrap_or(0);
        let right = candidate.get(index).copied().unwrap_or(0);
        if right != left {
            return right > left;
        }
    }
    false
}

fn validate_info(info: &UpdateInfo) -> Result<()> {
    if parse_version(&info.version).is_none() {
        return Err(LauncherError::Validation(
            "latest.json contém uma versão inválida".into(),
        ));
    }
    if info.tag.is_empty()
        || !info
            .tag
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-'))
    {
        return Err(LauncherError::Validation(
            "latest.json contém uma tag inválida".into(),
        ));
    }
    if info.asset != "Sen614.flatpak" {
        return Err(LauncherError::Validation(
            "latest.json aponta para um asset não permitido".into(),
        ));
    }
    if info.sha256.len() != 64 || !info.sha256.bytes().all(|byte| byte.is_ascii_hexdigit()) {
        return Err(LauncherError::Validation(
            "latest.json contém um SHA-256 inválido".into(),
        ));
    }
    if info
        .size
        .is_some_and(|size| size == 0 || size > MAX_BUNDLE_BYTES)
    {
        return Err(LauncherError::Validation(
            "latest.json contém um tamanho inválido".into(),
        ));
    }
    Ok(())
}

pub fn parse_latest(text: &str, current: &str) -> Result<Option<UpdateInfo>> {
    let info: UpdateInfo = serde_json::from_str(text)?;
    validate_info(&info)?;
    if is_newer(current, &info.version) {
        Ok(Some(info))
    } else {
        Ok(None)
    }
}

fn validate_https_url(url: &str) -> Result<()> {
    let Some(rest) = url.strip_prefix("https://") else {
        return Err(LauncherError::Validation(
            "Endereço de atualização requer HTTPS".into(),
        ));
    };
    let host = rest.split('/').next().unwrap_or("");
    if host != "github.com" || url.chars().any(|c| c.is_control() || c.is_whitespace()) {
        return Err(LauncherError::Validation(
            "Endereço de atualização inválido".into(),
        ));
    }
    Ok(())
}

pub fn check_from_url(url: &str, current: &str) -> Result<Option<UpdateInfo>> {
    validate_https_url(url)?;
    let mut command = host::command("/usr/bin/curl");
    command
        .arg("--disable")
        .args([
            "--fail",
            "--location",
            "--proto",
            "=https",
            "--proto-redir",
            "=https",
            "--connect-timeout",
            "10",
            "--max-time",
            "30",
            "--max-filesize",
        ])
        .arg(MAX_LATEST_BYTES.to_string())
        .arg("--silent")
        .arg("--show-error")
        .arg("--")
        .arg(url);
    let body = processes::output(&mut command)?;
    if body.len() > MAX_LATEST_BYTES {
        return Err(LauncherError::Validation(
            "Resposta de atualização excede o limite".into(),
        ));
    }
    parse_latest(&body, current)
}

pub fn check() -> Result<Option<UpdateInfo>> {
    check_from_url(LATEST_URL, current_version())
}

pub fn asset_url(info: &UpdateInfo) -> Result<String> {
    validate_info(info)?;
    Ok(format!("{RELEASES_BASE}/{}/{}", info.tag, info.asset))
}

fn updates_dir() -> PathBuf {
    paths::data_root().join("updates")
}

fn log_path() -> PathBuf {
    paths::logs_dir().join("update.log")
}

fn ensure_logs() -> Result<()> {
    let logs = paths::logs_dir();
    fs::create_dir_all(&logs).map_err(|e| LauncherError::io(&logs, e))?;
    Ok(())
}

pub fn install(info: &UpdateInfo, progress: &dyn Fn(&str)) -> Result<()> {
    validate_info(info)?;
    if !host::inside_flatpak() {
        return Err(LauncherError::Validation(
            "A atualização automática está disponível apenas na versão Flatpak. Baixe o novo arquivo no GitHub Releases.".into(),
        ));
    }
    ensure_logs()?;
    let dir = updates_dir();
    fs::create_dir_all(&dir).map_err(|e| LauncherError::io(&dir, e))?;
    if let Ok(metadata) = fs::symlink_metadata(&dir) {
        if metadata.file_type().is_symlink() {
            return Err(LauncherError::Validation(
                "Diretório de atualizações não pode ser um link simbólico".into(),
            ));
        }
        let mut permissions = metadata.permissions();
        permissions.set_mode(0o700);
        let _ = fs::set_permissions(&dir, permissions);
    }
    let target = dir.join(&info.asset);
    let url = asset_url(info)?;
    let log = log_path();
    progress(&format!("Baixando atualização {}…", info.version));
    downloads::fetch(&url, &target, &Digest::Sha256(info.sha256.clone()), &log)?;
    let metadata = fs::symlink_metadata(&target).map_err(|e| LauncherError::io(&target, e))?;
    if !metadata.is_file() || metadata.file_type().is_symlink() {
        return Err(LauncherError::Validation(
            "Atualização baixada não é um arquivo regular".into(),
        ));
    }
    if metadata.len() > MAX_BUNDLE_BYTES || info.size.is_some_and(|size| metadata.len() != size) {
        let _ = fs::remove_file(&target);
        return Err(LauncherError::Validation(
            "Tamanho da atualização diverge do informado".into(),
        ));
    }
    progress("Instalando atualização via Flatpak…");
    let mut command = host::command("/usr/bin/flatpak");
    command
        .args([
            "install",
            "--user",
            "--reinstall",
            "--noninteractive",
            "--assumeyes",
            "--from",
        ])
        .arg(&target);
    if let Err(error) = processes::run(&mut command, &log) {
        return Err(LauncherError::Validation(format!(
            "Falha ao instalar a atualização: {error}; veja {}",
            log.display()
        )));
    }
    Ok(())
}

pub fn restart() -> Result<()> {
    let mut command = host::command("/usr/bin/flatpak");
    command
        .args(["run", APP_ID])
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null());
    command
        .spawn()
        .map_err(|e| LauncherError::io(Path::new("/usr/bin/flatpak"), e))?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn version_comparison_handles_newer_equal_and_older() {
        assert!(is_newer("0.5.0", "0.6.0"));
        assert!(is_newer("v0.5.0", "v0.5.1"));
        assert!(is_newer("0.5.0", "0.5.0.1"));
        assert!(!is_newer("0.5.0", "0.5.0"));
        assert!(!is_newer("0.6.0", "0.5.9"));
        assert!(!is_newer("0.5.0", "invalid"));
    }

    #[test]
    fn latest_json_requires_safe_fields_and_rejects_tampering() {
        let body = r#"{
            "version": "0.6.0",
            "tag": "v0.6.0",
            "asset": "Sen614.flatpak",
            "sha256": "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa",
            "size": 1234
        }"#;
        let info = parse_latest(body, "0.5.0").unwrap().unwrap();
        assert_eq!(info.version, "0.6.0");
        assert_eq!(
            asset_url(&info).unwrap(),
            "https://github.com/SeNeTiCo/launcher-Sen614/releases/download/v0.6.0/Sen614.flatpak"
        );
        assert!(parse_latest(body, "0.6.0").unwrap().is_none());
        assert!(parse_latest(&body.replace("Sen614.flatpak", "evil.sh"), "0.5.0").is_err());
        assert!(parse_latest(&body.replace("v0.6.0", "../evil"), "0.5.0").is_err());
        assert!(parse_latest(&body.replace("aaaa", "zzzz"), "0.5.0").is_err());
        assert!(validate_https_url("https://evil.example/Sen614.flatpak").is_err());
        assert!(validate_https_url("http://github.com/file").is_err());
    }
}
