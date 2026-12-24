use std::{fs, path::Path};

use sen614_core::{
    error::{LauncherError, Result},
    services::{
        downloads::{self, Digest},
        host, processes,
    },
};
use serde_json::Value;

use super::{
    contract::{self, Release, State, home, release_path, save_state, valid_sha256, valid_tag},
    install::{extract_package, require_idle, sha256_file, temporary_name, validate_package},
    runtime,
};

const REPO: &str = "larpcity/larp";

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

fn parse_asset_json(text: &str) -> Result<Option<Asset>> {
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
    for release in releases {
        if release
            .get("draft")
            .and_then(Value::as_bool)
            .unwrap_or(false)
        {
            continue;
        }
        let Some(tag) = release.get("tag_name").and_then(Value::as_str) else {
            continue;
        };
        let Some(assets) = release.get("assets").and_then(Value::as_array) else {
            continue;
        };
        for asset in assets {
            let Some(name) = asset.get("name").and_then(Value::as_str) else {
                continue;
            };
            if !name.ends_with("-linux-FULL.zip") {
                continue;
            }
            if !valid_tag(tag) || !valid_asset_name(name) {
                return Err(LauncherError::Validation(
                    "Nome de release ou pacote inválido".into(),
                ));
            }
            let Some(url) = asset.get("browser_download_url").and_then(Value::as_str) else {
                return Err(LauncherError::Validation(
                    "URL do pacote de atualização ausente".into(),
                ));
            };
            let expected_url = format!("https://github.com/{REPO}/releases/download/{tag}/{name}");
            if url != expected_url {
                return Err(LauncherError::Validation(
                    "Origem do pacote de atualização divergente".into(),
                ));
            }
            let digest = asset
                .get("digest")
                .and_then(Value::as_str)
                .and_then(|value| value.strip_prefix("sha256:"))
                .filter(|value| valid_sha256(value))
                .ok_or_else(|| {
                    LauncherError::Validation(
                        "O repositório não publicou um SHA-256 verificável para o pacote".into(),
                    )
                })?;
            return Ok(Some(Asset {
                tag: tag.to_string(),
                name: name.to_string(),
                url: url.to_string(),
                digest: digest.to_string(),
            }));
        }
    }
    Ok(None)
}

fn discover_asset(xmem_root: &Path, test_channel: bool) -> Result<Option<Asset>> {
    let logs = home(xmem_root).join("state/logs");
    fs::create_dir_all(&logs).map_err(|error| LauncherError::io(&logs, error))?;
    let file = logs.join(temporary_name("release"));
    let log = logs.join("releases.log");
    let route = if test_channel {
        "?per_page=30"
    } else {
        "/latest"
    };
    let url = format!("https://api.github.com/repos/{REPO}/releases{route}");
    let mut command = host::command("/usr/bin/curl");
    command
        .args([
            "--disable",
            "--fail",
            "--location",
            "--proto",
            "=https",
            "--proto-redir",
            "=https",
            "--retry",
            "2",
            "--connect-timeout",
            "30",
            "--max-time",
            "120",
            "--max-filesize",
            "8388608",
            "--header",
            "Accept: application/vnd.github+json",
            "--output",
        ])
        .arg(&file)
        .arg("--")
        .arg(&url);
    let result = (|| {
        processes::run(&mut command, &log)?;
        let metadata = file
            .metadata()
            .map_err(|error| LauncherError::io(&file, error))?;
        if metadata.len() > 8 * 1024 * 1024 {
            return Err(LauncherError::Validation(
                "Resposta de releases do GitHub excede o limite".into(),
            ));
        }
        let text = fs::read_to_string(&file).map_err(|error| LauncherError::io(&file, error))?;
        parse_asset_json(&text)
    })();
    let _ = fs::remove_file(&file);
    result
}

fn release_order(tag: &str) -> Option<(u32, u32, u32, u32)> {
    let tag = tag.strip_prefix('v')?;
    let (number, candidate) = tag.split_once('-').unwrap_or((tag, ""));
    let mut parts = number.split('.');
    let version = (
        parts.next()?.parse().ok()?,
        parts.next()?.parse().ok()?,
        parts.next()?.parse().ok()?,
        if candidate.is_empty() {
            u32::MAX
        } else {
            candidate.strip_prefix("linux-rc.")?.parse().ok()?
        },
    );
    parts.next().is_none().then_some(version)
}

fn backup_saves(
    port: &Path,
    current_tag: &str,
    next_tag: &str,
    data: &Path,
    log: &Path,
) -> Result<()> {
    if !data.is_dir() {
        return Ok(());
    }
    let backups = port.join("save-backups");
    fs::create_dir_all(&backups).map_err(|error| LauncherError::io(&backups, error))?;
    let backup = backups.join(format!("{current_tag}-before-{next_tag}"));
    if backup.exists() {
        return Ok(());
    }
    let staged = backups.join(temporary_name(".save-backup"));
    let result = (|| {
        processes::run(
            host::command("/usr/bin/cp")
                .args(["-a", "--reflink=auto", "--"])
                .arg(data)
                .arg(&staged),
            log,
        )?;
        fs::rename(&staged, &backup).map_err(|error| LauncherError::io(&backup, error))
    })();
    if result.is_err() {
        let _ = fs::remove_dir_all(&staged);
    }
    result
}

const PORT_ABANDONED: bool = true;

pub fn update(test_channel: bool, progress: &dyn Fn(&str)) -> Result<String> {
    if PORT_ABANDONED {
        return Err(LauncherError::Validation(
            "O larp-xmem foi abandonado e não recebe mais atualizações.".into(),
        ));
    }
    let Some((xmem_root, _)) = crate::ports::larp_xmem::install::xmem_context()? else {
        return Err(LauncherError::Validation(
            "Instale ou adote o Xmem antes de atualizar o larp-xmem".into(),
        ));
    };
    require_idle()?;
    let _lock = processes::exclusive_lock(&xmem_root.join("install.lock"))?;
    if contract::load_configuration(&xmem_root)?
        .directory
        .is_some()
    {
        return Err(LauncherError::Validation(
            "A instalação manual do larp-xmem é atualizada na pasta escolhida; use uma instalação gerenciada."
                .into(),
        ));
    }
    let state = contract::load_state(&xmem_root)?;
    let current_dir = release_path(&xmem_root, &state.current)?;
    validate_package(&current_dir, &state.current.executable_sha256)?;
    runtime::validate_runtime(&xmem_root)?;
    progress("Consultando releases Linux do larp-xmem");
    let Some(asset) = discover_asset(&xmem_root, test_channel)? else {
        return Ok("Nenhum pacote Linux FULL no canal selecionado".into());
    };
    if state.current.tag == asset.tag {
        return Ok("O larp-xmem já está na versão mais recente do canal".into());
    }
    if !asset.tag.starts_with("v1.3.") || !asset.name.starts_with(&format!("larp-{}-", asset.tag)) {
        return Err(LauncherError::Validation(
            "A versão do larp-xmem está fora da família de runtime validada".into(),
        ));
    }
    let candidate_order = release_order(&asset.tag).ok_or_else(|| {
        LauncherError::Validation(
            "A versão Linux oferecida tem um identificador desconhecido".into(),
        )
    })?;
    if release_order(&state.current.tag).is_some_and(|current| candidate_order <= current) {
        return Ok("O canal selecionado não oferece uma versão Linux mais nova".into());
    }

    let port = home(&xmem_root);
    let versions = port.join("versions");
    fs::create_dir_all(&versions).map_err(|error| LauncherError::io(&versions, error))?;
    let free = rustix::fs::statvfs(&versions).map_err(|error| {
        LauncherError::Validation(format!("Falha ao consultar espaço: {error}"))
    })?;
    if (free.f_bavail as u64).saturating_mul(free.f_frsize as u64) < 1024 * 1024 * 1024 {
        return Err(LauncherError::Validation(
            "A atualização do larp-xmem requer pelo menos 1 GiB livre".into(),
        ));
    }
    let logs = port.join("state/logs");
    fs::create_dir_all(&logs).map_err(|error| LauncherError::io(&logs, error))?;
    let log = logs.join("update.log");
    let downloads = port.join("downloads");
    fs::create_dir_all(&downloads).map_err(|error| LauncherError::io(&downloads, error))?;
    let archive = downloads.join(&asset.name);
    progress("Baixando o novo pacote do larp-xmem");
    downloads::fetch(
        &asset.url,
        &archive,
        &Digest::Sha256(asset.digest.clone()),
        &log,
    )?;
    let staging = versions.join(temporary_name(".staging"));
    fs::create_dir_all(&staging).map_err(|error| LauncherError::io(&staging, error))?;
    let target = versions.join(&asset.tag);
    let result: Result<()> = (|| {
        extract_package(&archive, &staging, &log)?;
        let digest = sha256_file(&staging.join("Larp/bin/larp.exe"))?;
        validate_package(&staging, &digest)?;
        if target.exists() {
            validate_package(&target, &digest)?;
        } else {
            fs::rename(&staging, &target).map_err(|error| LauncherError::io(&target, error))?;
        }
        let data = contract::selected_save(&xmem_root)?;
        backup_saves(&port, &state.current.tag, &asset.tag, &data, &log)?;
        let next = Release {
            tag: asset.tag.clone(),
            executable_sha256: digest,
        };
        let mut next_state: State = contract::load_state(&xmem_root)?;
        next_state.previous = Some(std::mem::replace(&mut next_state.current, next));
        save_state(&xmem_root, &next_state)?;
        Ok(())
    })();
    if staging.exists() {
        let _ = fs::remove_dir_all(&staging);
    }
    result?;
    Ok("larp-xmem atualizado; versão anterior preservada para restauração.".into())
}

#[cfg(test)]
mod tests {
    use super::*;

    const DIGEST: &str = "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef";

    #[test]
    fn update_is_blocked_because_larp_xmem_is_abandoned() {
        let error = update(false, &|_| {}).unwrap_err().to_string();
        assert!(error.contains("abandonado"), "{error}");
    }

    #[test]
    fn parses_latest_release_with_verified_asset() {
        let json = format!(
            r#"{{
                "draft": false,
                "tag_name": "v1.3.2-linux-rc.1",
                "assets": [
                    {{"name": "notes.txt", "browser_download_url": "https://example.invalid"}},
                    {{
                        "name": "larp-v1.3.2-linux-rc.1-linux-FULL.zip",
                        "browser_download_url": "https://github.com/larpcity/larp/releases/download/v1.3.2-linux-rc.1/larp-v1.3.2-linux-rc.1-linux-FULL.zip",
                        "digest": "sha256:{DIGEST}"
                    }}
                ]
            }}"#
        );
        let asset = parse_asset_json(&json).unwrap().unwrap();
        assert_eq!(asset.tag, "v1.3.2-linux-rc.1");
        assert_eq!(asset.name, "larp-v1.3.2-linux-rc.1-linux-FULL.zip");
        assert_eq!(asset.digest, DIGEST);
    }

    #[test]
    fn rejects_unverifiable_or_foreign_assets() {
        let base = r#"{
            "draft": false,
            "tag_name": "v1.3.2-linux-rc.1",
            "assets": [{
                "name": "larp-v1.3.2-linux-rc.1-linux-FULL.zip",
                "browser_download_url": "https://github.com/larpcity/larp/releases/download/v1.3.2-linux-rc.1/larp-v1.3.2-linux-rc.1-linux-FULL.zip",
                "digest": null
            }]
        }"#;
        assert!(parse_asset_json(base).is_err());
        let foreign = base.replace(
            "https://github.com/larpcity/larp/releases/download/v1.3.2-linux-rc.1/larp-v1.3.2-linux-rc.1-linux-FULL.zip",
            "https://evil.example/payload.zip",
        ).replace("\"digest\": null", &format!("\"digest\": \"sha256:{DIGEST}\""));
        assert!(parse_asset_json(&foreign).is_err());
    }

    #[test]
    fn release_order_compares_versions_and_rc_numbers() {
        assert!(release_order("v1.3.1-linux-rc.4") > release_order("v1.3.0"));
        assert!(release_order("v1.3.2-linux-rc.1") > release_order("v1.3.1-linux-rc.4"));
        assert!(release_order("v1.3.1") > release_order("v1.3.1-linux-rc.4"));
        assert!(release_order("v1.2.4-linux-rc.1").is_some());
        assert!(release_order("1.3.1").is_none());
    }
}
