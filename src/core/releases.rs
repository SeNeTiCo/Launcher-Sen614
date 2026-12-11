use crate::{
    error::{LauncherError, Result},
    models::updates::{hex, require},
    services::{downloads, processes, signatures::Temporary},
};
use std::{fs, path::Path};

#[derive(Debug)]
pub(crate) struct Asset {
    pub tag: String,
    pub name: String,
    pub url: String,
    pub digest: String,
}

pub(crate) fn label(value: &str) -> bool {
    !value.is_empty()
        && value.len() <= 96
        && value.as_bytes()[0].is_ascii_alphanumeric()
        && value
            .bytes()
            .all(|c| c.is_ascii_alphanumeric() || b".-_".contains(&c))
}

pub(crate) fn discover(
    root: &Path,
    repo: &str,
    route: &str,
    suffix: &str,
) -> Result<Option<Asset>> {
    let logs = root.join("logs");
    fs::create_dir_all(&logs).map_err(|e| LauncherError::io(&logs, e))?;
    let scratch = Temporary::new(&logs)?;
    let file = scratch.0.join("release.json");
    downloads::fetch_manifest_part(
        &format!("https://api.github.com/repos/{repo}/releases{route}"),
        &file,
        8 * 1024 * 1024,
        &logs.join("releases.log"),
    )?;
    let output = processes::output(processes::command("/usr/bin/python3").args([
        "-I", "-c",
        r#"
import json, sys
with open(sys.argv[1], encoding="utf-8") as source:
    releases = json.load(source)
if not isinstance(releases, list):
    releases = [releases]
for release in releases:
    if release["draft"]:
        continue
    tag = release["tag_name"]
    for asset in release["assets"]:
        if asset["name"].endswith(sys.argv[2]):
            print(tag, asset["name"], asset["browser_download_url"], asset.get("digest") or "-", sep="\t")
            sys.exit(0)
"#,
    ]).arg(file).arg(suffix))?;
    if output.trim().is_empty() {
        return Ok(None);
    }
    let fields = output.trim_end().split('\t').collect::<Vec<_>>();
    let [tag, name, url, digest] = fields.as_slice() else {
        return Err(LauncherError::Validation(
            "Metadados de release inválidos".into(),
        ));
    };
    require(
        label(tag) && label(name),
        "Nome de release ou pacote inválido",
    )?;
    require(
        *url == format!("https://github.com/{repo}/releases/download/{tag}/{name}"),
        "Origem do pacote de atualização divergente",
    )?;
    let digest = digest
        .strip_prefix("sha256:")
        .filter(|d| hex(d, 64))
        .ok_or_else(|| {
            LauncherError::Validation(
                "O repositório não publicou um SHA-256 verificável para o pacote".into(),
            )
        })?;
    Ok(Some(Asset {
        tag: (*tag).into(),
        name: (*name).into(),
        url: (*url).into(),
        digest: digest.into(),
    }))
}
