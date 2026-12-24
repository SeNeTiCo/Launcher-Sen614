use std::{
    fs,
    path::{Component, Path, PathBuf},
};

use sen614_core::{
    error::{LauncherError, Result},
    services::{
        downloads::{self, Digest},
        host, processes, storage,
    },
};

use super::contract::BASE_PROTON;
use crate::tools;

const MARKER: &str = ".verified-extraction";

pub fn runtime_path(root: &Path) -> PathBuf {
    root.join("runtimes").join(BASE_PROTON)
}

pub fn validate(path: &Path) -> Result<()> {
    for relative in [
        "files/bin/wine",
        "files/bin/wineserver",
        "files/lib/wine/x86_64-windows/amdxc64.dll",
    ] {
        let file = path.join(relative);
        let metadata = file
            .symlink_metadata()
            .map_err(|error| LauncherError::io(&file, error))?;
        if !metadata.is_file() {
            return Err(LauncherError::Validation(format!(
                "Componente do GE-Proton ausente: {relative}"
            )));
        }
    }
    Ok(())
}

pub fn ensure(root: &Path, progress: &dyn Fn(&str), log: &Path) -> Result<PathBuf> {
    let spec = tools::proton()?;
    let target = root.join("runtimes").join(&spec.name);
    validate_verified(&target, &spec.sha512)?;
    if target.join(MARKER).is_file()
        && fs::read_to_string(target.join(MARKER)).is_ok_and(|text| text == spec.sha512)
        && validate(&target).is_ok()
    {
        return Ok(target);
    }
    if target.exists() {
        return Err(LauncherError::Validation(format!(
            "Runtime GE-Proton existente não corresponde ao hash fixado; preservado em {}",
            target.display()
        )));
    }
    progress(&format!("Baixando {} verificado", spec.version));
    let downloads_dir = root.join("downloads");
    fs::create_dir_all(&downloads_dir).map_err(|error| LauncherError::io(&downloads_dir, error))?;
    let archive = downloads_dir.join(format!("{}.tar.gz", spec.name));
    downloads::fetch(
        &spec.url,
        &archive,
        &Digest::Sha512(spec.sha512.clone()),
        log,
    )?;
    let listing = processes::output(host::command("/usr/bin/tar").arg("-tzf").arg(&archive))?;
    for entry in listing.lines() {
        let path = Path::new(entry);
        if !path.starts_with(&spec.name)
            || path
                .components()
                .any(|component| matches!(component, Component::ParentDir | Component::RootDir))
        {
            return Err(LauncherError::Validation(
                "Arquivo Proton contém caminho inesperado".into(),
            ));
        }
    }
    let runtimes = root.join("runtimes");
    fs::create_dir_all(&runtimes).map_err(|error| LauncherError::io(&runtimes, error))?;
    let staging = runtimes.join(format!(".staging-proton-{}", std::process::id()));
    if staging.exists() {
        fs::remove_dir_all(&staging).map_err(|error| LauncherError::io(&staging, error))?;
    }
    fs::create_dir_all(&staging).map_err(|error| LauncherError::io(&staging, error))?;
    let result: Result<()> = (|| {
        processes::run(
            host::command("/usr/bin/tar")
                .args(["--no-same-owner", "--no-same-permissions", "-xzf"])
                .arg(&archive)
                .arg("-C")
                .arg(&staging),
            log,
        )?;
        let unpacked = staging.join(&spec.name);
        validate(&unpacked)?;
        storage::write_text(&unpacked.join(MARKER), &spec.sha512)?;
        fs::rename(&unpacked, &target).map_err(|error| LauncherError::io(&target, error))?;
        Ok(())
    })();
    let _ = fs::remove_dir_all(&staging);
    result?;
    Ok(target)
}

fn validate_verified(target: &Path, expected_sha512: &str) -> Result<()> {
    if !target.exists() {
        return Ok(());
    }
    let marker = target.join(MARKER);
    if !marker.is_file()
        || !fs::read_to_string(&marker).is_ok_and(|text| text == expected_sha512)
        || validate(target).is_err()
    {
        return Err(LauncherError::Validation(format!(
            "Runtime GE-Proton existente não corresponde ao hash fixado; preservado em {}",
            target.display()
        )));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn validates_expected_proton_files() {
        let root = std::env::temp_dir().join(format!("sen614-xmem-proton-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        fs::create_dir_all(root.join("files/bin")).unwrap();
        fs::create_dir_all(root.join("files/lib/wine/x86_64-windows")).unwrap();
        for file in [
            "files/bin/wine",
            "files/bin/wineserver",
            "files/lib/wine/x86_64-windows/amdxc64.dll",
        ] {
            fs::write(root.join(file), b"x").unwrap();
        }
        validate(&root).unwrap();
        fs::remove_file(root.join("files/bin/wine")).unwrap();
        assert!(validate(&root).is_err());
        fs::remove_dir_all(&root).unwrap();
    }
}
