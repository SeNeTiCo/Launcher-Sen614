use std::{
    cmp::Ordering,
    fs,
    os::unix::fs::PermissionsExt,
    path::Path,
};

use sen614_core::{
    error::{LauncherError, Result},
    services::{
        downloads::{self, Digest},
        host, processes,
    },
};
use serde_json::Value;

use super::{
    contract::{
        self, EXE_REL, REPO, Release, ZEN5_EXE_REL, package_root_for_tag, release_path,
        save_state, valid_sha256, valid_tag,
    },
    install::{extract_package, home, logs_dir, sha256_file, temporary_name, validate_package},
};
use crate::ports::larp_xmem as larp;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Asset {
    pub tag: String,
    pub name: String,
    pub url: String,
    pub digest: String,
}

fn valid_asset_name(name: &str) -> bool {
    !name.is_empty()
        && name.len() <= 128
        && name
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-'))
}

fn parse_version_key(tag: &str) -> (Vec<u64>, bool, String) {
    let trimmed = tag.strip_prefix('v').unwrap_or(tag);
    let (core, suffix) = match trimmed.split_once('-') {
        Some((core, suffix)) => (core, suffix),
        None => (trimmed, ""),
    };
    let numbers = core
        .split('.')
        .map(|part| part.parse::<u64>().unwrap_or(0))
        .collect();
    (numbers, suffix.is_empty(), suffix.to_string())
}

pub fn compare_tags(left: &str, right: &str) -> Ordering {
    let (left_nums, left_stable, left_suffix) = parse_version_key(left);
    let (right_nums, right_stable, right_suffix) = parse_version_key(right);
    let len = left_nums.len().max(right_nums.len());
    for index in 0..len {
        let l = left_nums.get(index).copied().unwrap_or(0);
        let r = right_nums.get(index).copied().unwrap_or(0);
        match l.cmp(&r) {
            Ordering::Equal => continue,
            other => return other,
        }
    }
    match left_stable.cmp(&right_stable) {
        Ordering::Equal => left_suffix.cmp(&right_suffix),
        other => other,
    }
}

fn parse_latest_asset(text: &str) -> Result<Option<Asset>> {
    let value: Value = serde_json::from_str(text)?;
    let releases: Vec<&Value> = match &value {
        Value::Array(items) => items.iter().collect(),
        Value::Object(_) => vec![&value],
        _ => {
            return Err(LauncherError::Validation(
                "Resposta de releases do GitHub inválida".into(),
            ));
        }
    };
    let mut best: Option<Asset> = None;
    for release in releases {
        if release
            .get("draft")
            .and_then(Value::as_bool)
            .unwrap_or(false)
            || release
                .get("prerelease")
                .and_then(Value::as_bool)
                .unwrap_or(false)
        {
            continue;
        }
        let Some(tag) = release.get("tag_name").and_then(Value::as_str) else {
            continue;
        };
        if !valid_tag(tag) {
            continue;
        }
        let expected_asset_name = format!("{}.zip", package_root_for_tag(tag));
        let Some(assets) = release.get("assets").and_then(Value::as_array) else {
            continue;
        };
        for asset in assets {
            let Some(name) = asset.get("name").and_then(Value::as_str) else {
                continue;
            };
            if name != expected_asset_name || !valid_asset_name(name) {
                continue;
            }
            let Some(url) = asset.get("browser_download_url").and_then(Value::as_str) else {
                return Err(LauncherError::Validation(
                    "URL do pacote de atualização do larp-more-better ausente".into(),
                ));
            };
            let expected_url = format!("https://github.com/{REPO}/releases/download/{tag}/{name}");
            if url != expected_url {
                return Err(LauncherError::Validation(
                    "Origem do pacote de atualização do larp-more-better divergente".into(),
                ));
            }
            let digest = asset
                .get("digest")
                .and_then(Value::as_str)
                .and_then(|value| value.strip_prefix("sha256:"))
                .filter(|value| valid_sha256(value))
                .ok_or_else(|| {
                    LauncherError::Validation(
                        "Pacote de atualização do larp-more-better sem SHA-256 verificável".into(),
                    )
                })?;
            let candidate = Asset {
                tag: tag.into(),
                name: name.into(),
                url: url.into(),
                digest: digest.into(),
            };
            let replace = best
                .as_ref()
                .is_none_or(|current| compare_tags(&candidate.tag, &current.tag) == Ordering::Greater);
            if replace {
                best = Some(candidate);
            }
        }
    }
    Ok(best)
}

fn fetch_latest_asset() -> Result<Asset> {
    let url = format!("https://api.github.com/repos/{REPO}/releases?per_page=10");
    let response = processes::output(host::command("/usr/bin/curl").args([
        "-fsSL",
        "--proto",
        "=https",
        "--tlsv1.2",
        "--connect-timeout",
        "20",
        "--max-time",
        "60",
        "-H",
        "Accept: application/vnd.github+json",
        "-H",
        "User-Agent: sen614-fusion",
        &url,
    ]))
    .map_err(|error| {
        LauncherError::Validation(format!(
            "Não foi possível consultar atualizações do larp-more-better: {error}"
        ))
    })?;
    parse_latest_asset(&response)?.ok_or_else(|| {
        LauncherError::Validation(
            "Nenhuma release estável compatível do larp-more-better encontrada no GitHub".into(),
        )
    })
}

pub fn update(progress: &dyn Fn(&str)) -> Result<String> {
    let Some((xmem_root, _source)) = larp::install::xmem_context()? else {
        return Err(LauncherError::Validation(
            "Runtime do Fusion indisponível".into(),
        ));
    };
    larp::install::require_idle()?;
    let home = home();
    let config = contract::load_configuration(&home)?;
    if config.directory.is_some() {
        return Err(LauncherError::Validation(
            "Atualizações automáticas estão disponíveis apenas na instalação gerenciada do larp-more-better"
                .into(),
        ));
    }
    let mut state = contract::load_state(&home)?;
    progress("Verificando atualizações oficiais do larp-more-better");
    let latest = fetch_latest_asset()?;
    if compare_tags(&latest.tag, &state.current.tag) != Ordering::Greater {
        return Ok(format!(
            "larp-more-better já está na versão mais recente ({}).",
            state.current.tag
        ));
    }

    let versions = home.join("versions");
    for directory in [&home, &versions] {
        fs::create_dir_all(directory).map_err(|error| LauncherError::io(directory, error))?;
        fs::set_permissions(directory, fs::Permissions::from_mode(0o700))
            .map_err(|error| LauncherError::io(directory, error))?;
    }
    let _lock = processes::exclusive_lock(&home.join("install.lock"))?;
    let free = rustix::fs::statvfs(&versions).map_err(|error| {
        LauncherError::Validation(format!("Falha ao consultar espaço: {error}"))
    })?;
    if (free.f_bavail as u64).saturating_mul(free.f_frsize as u64) < 2 * 1024 * 1024 * 1024 {
        return Err(LauncherError::Validation(
            "A atualização do larp-more-better requer pelo menos 2 GiB livre".into(),
        ));
    }

    let logs = logs_dir()?;
    let install_log = logs.join("install.log");
    larp::runtime::ensure_runtime(&xmem_root, progress, &install_log)?;

    let downloads = home.join("downloads");
    fs::create_dir_all(&downloads).map_err(|error| LauncherError::io(&downloads, error))?;
    let archive = downloads.join(&latest.name);
    progress(&format!(
        "Baixando o pacote oficial do larp-more-better {}",
        latest.tag
    ));
    downloads::fetch(
        &latest.url,
        &archive,
        &Digest::Sha256(latest.digest.clone()),
        &install_log,
    )?;

    let expected_root = package_root_for_tag(&latest.tag);
    let staging = versions.join(temporary_name(".staging-update"));
    if staging.exists() {
        fs::remove_dir_all(&staging).map_err(|error| LauncherError::io(&staging, error))?;
    }
    fs::create_dir_all(&staging).map_err(|error| LauncherError::io(&staging, error))?;

    let installed_release: Result<Release> = (|| {
        progress(&format!(
            "Extraindo e validando o larp-more-better {}",
            latest.tag
        ));
        extract_package(&archive, &staging, &expected_root, &install_log)?;
        let extracted_root = staging.join(&expected_root);
        let new_release = build_release(&latest.tag, &extracted_root)?;
        validate_package(&extracted_root, &new_release)?;
        let target_version = release_path(&home, &new_release)?;
        if target_version.exists() {
            fs::remove_dir_all(&target_version)
                .map_err(|error| LauncherError::io(&target_version, error))?;
        }
        fs::rename(&staging, &target_version)
            .map_err(|error| LauncherError::io(&target_version, error))?;
        Ok(new_release)
    })();
    if installed_release.is_err() {
        let _ = fs::remove_dir_all(&staging);
    }
    let new_release = installed_release?;

    state.previous = Some(std::mem::replace(&mut state.current, new_release));
    state.validate()?;
    save_state(&home, &state)?;
    progress(&format!(
        "larp-more-better atualizado para {}",
        state.current.tag
    ));
    Ok(format!(
        "larp-more-better atualizado para {}. Seus saves, configurações e ajustes do Fusion foram preservados.",
        state.current.tag
    ))
}

fn build_release(tag: &str, extracted_root: &Path) -> Result<Release> {
    let exe = extracted_root.join(EXE_REL);
    let executable_sha256 = sha256_file(&exe)?;
    let zen5 = extracted_root.join(ZEN5_EXE_REL);
    let znver5_sha256 = if zen5.is_file() {
        Some(sha256_file(&zen5)?)
    } else {
        None
    };
    let release = Release {
        tag: tag.into(),
        executable_sha256,
        znver5_sha256,
    };
    release.validate()?;
    Ok(release)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn compares_semver_and_prerelease_tags() {
        assert_eq!(compare_tags("v0.8.2", "v0.8.1"), Ordering::Greater);
        assert_eq!(compare_tags("v0.10.0", "v0.8.9"), Ordering::Greater);
        assert_eq!(compare_tags("v0.8.1", "v0.8.1"), Ordering::Equal);
        assert_eq!(compare_tags("v0.8.1", "v0.8.1-hotfix1"), Ordering::Greater);
        assert_eq!(compare_tags("v0.8.0", "v0.8.1"), Ordering::Less);
    }

    #[test]
    fn parses_latest_stable_full_zip_ignoring_dropin_and_checksums() {
        let digest = "a".repeat(64);
        let payload = format!(
            r#"[
                {{
                    "tag_name": "v0.9.0-rc1",
                    "draft": false,
                    "prerelease": true,
                    "assets": [{{
                        "name": "LarpMoreBetter-0.9.0-rc1.zip",
                        "browser_download_url": "https://github.com/{REPO}/releases/download/v0.9.0-rc1/LarpMoreBetter-0.9.0-rc1.zip",
                        "digest": "sha256:{digest}"
                    }}]
                }},
                {{
                    "tag_name": "v0.8.2",
                    "draft": false,
                    "prerelease": false,
                    "assets": [
                        {{
                            "name": "LarpMoreBetter-0.8.2-dropin-from-0.8.1.zip",
                            "browser_download_url": "https://github.com/{REPO}/releases/download/v0.8.2/LarpMoreBetter-0.8.2-dropin-from-0.8.1.zip",
                            "digest": "sha256:{digest}"
                        }},
                        {{
                            "name": "LarpMoreBetter-0.8.2.SHA256SUMS.txt",
                            "browser_download_url": "https://github.com/{REPO}/releases/download/v0.8.2/LarpMoreBetter-0.8.2.SHA256SUMS.txt",
                            "digest": "sha256:{digest}"
                        }},
                        {{
                            "name": "LarpMoreBetter-0.8.2.zip",
                            "browser_download_url": "https://github.com/{REPO}/releases/download/v0.8.2/LarpMoreBetter-0.8.2.zip",
                            "digest": "sha256:{digest}"
                        }}
                    ]
                }}
            ]"#
        );
        let asset = parse_latest_asset(&payload).unwrap().unwrap();
        assert_eq!(asset.tag, "v0.8.2");
        assert_eq!(asset.name, "LarpMoreBetter-0.8.2.zip");
        assert_eq!(asset.digest, digest);
    }

    #[test]
    fn rejects_foreign_url_and_missing_digest() {
        let digest = "b".repeat(64);
        let foreign = format!(
            r#"[{{"tag_name":"v0.8.2","draft":false,"prerelease":false,"assets":[{{"name":"LarpMoreBetter-0.8.2.zip","browser_download_url":"https://evil.example/LarpMoreBetter-0.8.2.zip","digest":"sha256:{digest}"}}]}}]"#
        );
        assert!(parse_latest_asset(&foreign).is_err());

        let no_digest = format!(
            r#"[{{"tag_name":"v0.8.2","draft":false,"prerelease":false,"assets":[{{"name":"LarpMoreBetter-0.8.2.zip","browser_download_url":"https://github.com/{REPO}/releases/download/v0.8.2/LarpMoreBetter-0.8.2.zip"}}]}}]"#
        );
        assert!(parse_latest_asset(&no_digest).is_err());
    }
}
