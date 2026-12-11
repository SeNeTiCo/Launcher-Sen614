use crate::{
    error::{LauncherError, Result},
    models::version::INITIAL_XMEM_COMMIT,
    services::{
        dnf,
        downloads::{self, Digest},
        git, processes,
        storage::ConfigStore,
        system,
    },
};
use serde::{Deserialize, Serialize};
use std::{
    fs,
    path::{Component, Path, PathBuf},
};

const PROTON_NAME: &str = "GE-Proton11-16-x86_64";
const PROTON_URL: &str = "https://github.com/GloriousEggroll/proton-ge-custom/releases/download/GE-Proton11-16/GE-Proton11-16-x86_64.tar.gz";
const PROTON_HASH: &str = "ea6d7c8b0f9f1bda56d89887674491cdf23f197b23be6c559e932469c47216dd321ca2bc7d12d4f63bc985e2e9b390464749bbb421b7d30026fa4b8fda264822";

#[derive(Debug, Serialize, Deserialize)]
pub struct InstallationRecord {
    pub schema_version: u32,
    pub commit: String,
    pub stage: String,
    pub ready: bool,
}
pub struct Installer {
    root: PathBuf,
}
impl Installer {
    pub fn new(root: PathBuf) -> Result<Self> {
        validate_root(&root)?;
        Ok(Self { root })
    }
    pub fn run(&self, authorize_packages: bool, mut progress: impl FnMut(&str)) -> Result<()> {
        if self.root.join("version-state.toml").exists() {
            let state = crate::core::versions::load(&self.root)?;
            if state.current.commit != INITIAL_XMEM_COMMIT || state.previous.is_some() {
                return Err(LauncherError::Validation(
                    "Instalação já possui histórico de versões; use atualização ou rollback".into(),
                ));
            }
        }
        system::inspect()?;
        let scopes = processes::output(processes::command("/usr/bin/systemctl").args([
            "--user",
            "list-units",
            "--state=active",
            "--no-legend",
            "um-*.scope",
        ]))?;
        if !scopes.trim().is_empty() {
            return Err(LauncherError::Validation(
                "Existe uma sessão xmem ativa; encerre-a antes de instalar".into(),
            ));
        }
        let missing = dnf::missing_packages()?;
        if !missing.is_empty() && !authorize_packages {
            return Err(LauncherError::Validation(format!(
                "Pacotes ausentes: {}. Autorize a instalação para continuar.",
                missing.join(", ")
            )));
        }
        self.claim_root()?;
        fs::create_dir_all(&self.root).map_err(|e| LauncherError::io(&self.root, e))?;
        let _lock = processes::exclusive_lock(&self.root.join("install.lock"))?;
        let logs = self.root.join("logs");
        fs::create_dir_all(&logs).map_err(|e| LauncherError::io(&logs, e))?;
        let log = logs.join("installation.log");
        // Revalidate on every retry; the journal alone never authorizes a skipped step.
        self.record("dependencies", false)?;
        progress("Verificando dependências");
        if !missing.is_empty() {
            processes::run(
                &mut dnf::install_command(&missing, authorize_packages)?,
                &log,
            )?;
            if !dnf::missing_packages()?.is_empty() {
                return Err(LauncherError::Validation(
                    "Ainda existem dependências ausentes".into(),
                ));
            }
        }
        self.record("proton", false)?;
        progress("Preparando GE-Proton verificado");
        let archive = self.root.join("downloads/proton.tar.gz");
        downloads::fetch(
            PROTON_URL,
            &archive,
            &Digest::Sha512(PROTON_HASH.into()),
            &log,
        )?;
        let proton = self.root.join("runtimes").join(PROTON_NAME);
        let proton_marker = proton.join(".verified-extraction");
        if !fs::read_to_string(&proton_marker).is_ok_and(|s| s == PROTON_HASH)
            || [
                "files/bin/wine",
                "files/bin/wineserver",
                "files/lib/wine/x86_64-windows/amdxc64.dll",
            ]
            .iter()
            .any(|p| !proton.join(p).is_file())
        {
            let destination = self.root.join("runtimes");
            fs::create_dir_all(&destination).map_err(|e| LauncherError::io(&destination, e))?;
            let listing = processes::output(
                processes::command("/usr/bin/tar")
                    .args(["-tzf"])
                    .arg(&archive),
            )?;
            for entry in listing.lines() {
                let path = Path::new(entry);
                if !path.starts_with(PROTON_NAME)
                    || path
                        .components()
                        .any(|p| matches!(p, Component::ParentDir | Component::RootDir))
                {
                    return Err(LauncherError::Validation(
                        "Arquivo Proton contém caminho inesperado".into(),
                    ));
                }
            }
            processes::run(
                processes::command("/usr/bin/tar")
                    .args(["--no-same-owner", "--no-same-permissions", "-xzf"])
                    .arg(&archive)
                    .arg("-C")
                    .arg(&destination),
                &log,
            )?;
        }
        for p in [
            "files/bin/wine",
            "files/bin/wineserver",
            "files/lib/wine/x86_64-windows/amdxc64.dll",
        ] {
            require_file(&proton.join(p))?;
        }
        ConfigStore::new(&proton_marker).write_text(PROTON_HASH)?;
        self.record("source", false)?;
        progress("Obtendo commit aprovado");
        let checkout = self.root.join("versions").join(INITIAL_XMEM_COMMIT);
        fs::create_dir_all(checkout.parent().unwrap())
            .map_err(|e| LauncherError::io(&checkout, e))?;
        git::prepare(&checkout, &log)?;
        let rustup = self.root.join("toolchains/rustup");
        let cargo = self.root.join("toolchains/cargo");
        let bin = cargo.join("bin");
        if !bin.join("rustup").is_file() {
            self.record("rust", false)?;
            progress("Preparando Rust 1.98.1");
            processes::run(
                processes::command("/usr/bin/rustup-init")
                    .args([
                        "-y",
                        "--no-modify-path",
                        "--profile",
                        "minimal",
                        "--default-toolchain",
                        "1.98.1",
                    ])
                    .env("CARGO_HOME", &cargo)
                    .env("RUSTUP_HOME", &rustup),
                &log,
            )?;
        }
        for version in ["1.98.1", "1.100.1"] {
            let manifest = rustup.join(format!(
                "toolchains/{version}-x86_64-unknown-linux-gnu/lib/rustlib/components"
            ));
            let needs_windows = version == "1.98.1";
            if !fs::read_to_string(&manifest).is_ok_and(|s|["rustfmt","clippy","rust-docs"].iter().all(|item|s.lines().any(|line|line.starts_with(item)))) || (needs_windows && !rustup.join(format!("toolchains/{version}-x86_64-unknown-linux-gnu/lib/rustlib/x86_64-pc-windows-msvc/lib")).is_dir()) {
                self.record("rust-components",false)?;
                let mut c=processes::command(bin.join("rustup").to_str().ok_or_else(||LauncherError::Validation("Caminho Rust não UTF-8".into()))?);
                c.args(["toolchain","install",version,"--profile","minimal","--component","rustfmt","--component","clippy","--component","rust-docs"])
                    .env("CARGO_HOME",&cargo).env("RUSTUP_HOME",&rustup);
                if needs_windows {c.args(["--target","x86_64-pc-windows-msvc"]);}
                processes::run(&mut c,&log)?;
            }
        }
        prepare_checkout(&self.root, &checkout, &log, |step| {
            self.record(step, false)?;
            progress(&format!("Preparando {step}"));
            Ok(())
        })?;
        self.record("validation", false)?;
        progress("Validando instalação");
        validate_artifacts(&checkout)?;
        self.record("complete", true)?;
        progress("Instalação validada");
        Ok(())
    }
    pub(crate) fn claim_root(&self) -> Result<()> {
        validate_root(&self.root)?;
        let marker = self.root.join(".launcher-managed");
        if self.root.exists() {
            if marker.is_file()
                && fs::read_to_string(&marker).is_ok_and(|s| s == "victory-xmem-launcher:1")
            {
                return Ok(());
            }
            if fs::read_dir(&self.root)
                .map_err(|e| LauncherError::io(&self.root, e))?
                .next()
                .is_some()
            {
                return Err(LauncherError::Validation(
                    "Destino não está vazio e não pertence ao launcher".into(),
                ));
            }
        }
        fs::create_dir_all(&self.root).map_err(|e| LauncherError::io(&self.root, e))?;
        use std::io::Write;
        let mut f = fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&marker)
            .map_err(|e| LauncherError::io(&marker, e))?;
        f.write_all(b"victory-xmem-launcher:1")
            .map_err(|e| LauncherError::io(&marker, e))?;
        f.sync_all().map_err(|e| LauncherError::io(&marker, e))?;
        Ok(())
    }
    fn record(&self, stage: &str, ready: bool) -> Result<()> {
        let record = InstallationRecord {
            schema_version: 1,
            commit: INITIAL_XMEM_COMMIT.into(),
            stage: stage.into(),
            ready,
        };
        ConfigStore::new(self.root.join("installation.toml"))
            .write_text(&toml::to_string_pretty(&record)?)
    }
}
pub(crate) fn prepare_checkout(
    root: &Path,
    checkout: &Path,
    log: &Path,
    mut before: impl FnMut(&str) -> Result<()>,
) -> Result<()> {
    dnf::validate_build_requirements(log)?;
    let proton = root.join("runtimes").join(PROTON_NAME);
    let cargo = root.join("toolchains/cargo");
    let rustup = root.join("toolchains/rustup");
    for path in [
        proton.join("files/bin/wine"),
        proton.join("files/bin/wineserver"),
        cargo.join("bin/cargo"),
        cargo.join("bin/rustup"),
    ] {
        require_file(&path)?;
    }
    let private_path = format!("{}:/usr/bin:/bin", cargo.join("bin").display());
    for step in [
        "sdk", "dlls", "mesa", "vkd3d", "wine", "prefix", "victory", "fsr4",
    ] {
        before(step)?;
        let mut command = processes::command("/usr/bin/bash");
        command
            .arg(checkout.join("setup.sh"))
            .arg(step)
            .current_dir(checkout)
            .env("PROTON", &proton)
            .env("CARGO_HOME", &cargo)
            .env("RUSTUP_HOME", &rustup)
            .env("PATH", &private_path);
        processes::run(&mut command, log)?;
    }

    // The managed prefix needs Windows 11 even on revisions whose setup.sh
    // no longer offers a win11 step.
    before("win11")?;
    let runtime = proton.join("files/bin");
    let prefix = checkout.join("local/prefix");
    let libraries = proton.join("files/lib/x86_64-linux-gnu");
    processes::run(
        processes::command(runtime.join("wine"))
            .args(["winecfg", "-v", "win11"])
            .current_dir(checkout)
            .env("WINEPREFIX", &prefix)
            .env("WINESERVER", runtime.join("wineserver"))
            .env("LD_LIBRARY_PATH", &libraries),
        log,
    )?;
    processes::run(
        processes::command(runtime.join("wineserver"))
            .arg("-w")
            .current_dir(checkout)
            .env("WINEPREFIX", &prefix)
            .env("LD_LIBRARY_PATH", &libraries),
        log,
    )?;
    Ok(())
}
pub fn validate_artifacts(root: &Path) -> Result<()> {
    for rel in [
        "target/x86_64-pc-windows-msvc/release/victory.exe",
        "deps/mesa-inst/share/vulkan/icd.d/radeon_icd.x86_64.json",
        "deps/mesa-inst/lib64/libvulkan_radeon.so",
        "deps/dxc/dxcompiler.dll",
        "deps/dxc/dxil.dll",
        "local/prefix/system.reg",
        "local/prefix/drive_c/windows/system32/d3d12.dll",
        "local/prefix/drive_c/windows/system32/d3d12core.dll",
        "local/prefix/drive_c/windows/system32/dxgi.dll",
        "local/prefix/drive_c/windows/system32/d3dcompiler_47.dll",
        "local/prefix/drive_c/windows/system32/amdxc64.dll",
    ] {
        require_file(&root.join(rel))?;
    }
    for (rel, sum) in [
        (
            "deps/fsr4/amd_fidelityfx_upscaler_dx12.dll",
            "aad4fccccb29084a655f9a4f9f613bd22c8c03fb4a0f8840148cc6543b4ccace",
        ),
        (
            "deps/fsr4/amd_fidelityfx_framegeneration_dx12.dll",
            "e6843252f58b0341a0d80f6a20bc0d840643ee95bc48c22cac08745344577bb6",
        ),
        (
            "local/prefix/drive_c/windows/system32/amdxcffx64.dll",
            "4e7dc37aebea3a90e3d3cc43e24cb2b54176b2535315f20dbe63b3b7cfc56b1e",
        ),
    ] {
        require_file(&root.join(rel))?;
        if !Digest::Sha256(sum.into()).verify(&root.join(rel))? {
            return Err(LauncherError::Validation(format!(
                "Componente divergente: {rel}"
            )));
        }
    }
    let reg = fs::read_to_string(root.join("local/prefix/system.reg"))
        .map_err(|e| LauncherError::io(root, e))?;
    validate_windows_version(&reg)?;
    Ok(())
}
fn validate_windows_version(reg: &str) -> Result<()> {
    let mut in_global = false;
    let mut product = false;
    let mut build = false;
    for line in reg.lines() {
        if line.starts_with('[') {
            in_global = line
                .replace(r"\\", r"\")
                .starts_with(r"[Software\Microsoft\Windows NT\CurrentVersion]");
        }
        if in_global {
            product |= line == "\"ProductName\"=\"Microsoft Windows 11\"";
            if let Some(value) = line
                .strip_prefix("\"CurrentBuildNumber\"=\"")
                .and_then(|v| v.strip_suffix('"'))
            {
                build |= value.parse::<u32>().is_ok_and(|n| n >= 22000);
            }
        }
    }
    if product && build {
        Ok(())
    } else {
        Err(LauncherError::Validation(
            "Prefixo global não confirma Windows 11".into(),
        ))
    }
}

fn require_file(path: &Path) -> Result<()> {
    if !path.is_file()
        || path
            .metadata()
            .map_err(|e| LauncherError::io(path, e))?
            .len()
            == 0
    {
        return Err(LauncherError::Validation(format!(
            "Componente ausente: {}",
            path.display()
        )));
    }
    Ok(())
}
fn validate_root(root: &Path) -> Result<()> {
    if !root.is_absolute()
        || root == Path::new("/")
        || root.components().any(|p| matches!(p, Component::ParentDir))
    {
        return Err(LauncherError::Validation(
            "Diretório de instalação deve ser absoluto e dedicado".into(),
        ));
    }
    let home = std::env::var_os("HOME")
        .map(PathBuf::from)
        .ok_or_else(|| LauncherError::Validation("HOME ausente".into()))?;
    let reference = home.join(".local/share/LauncherDoRafa/xmem");
    if root.starts_with(&reference) || reference.starts_with(root) || root == home {
        return Err(LauncherError::Validation(
            "A instalação funcional deve ser preservada".into(),
        ));
    }
    let mut p = Some(root);
    while let Some(path) = p {
        if path
            .symlink_metadata()
            .is_ok_and(|m| m.file_type().is_symlink())
        {
            return Err(LauncherError::Validation(
                "Diretório gerenciado não pode atravessar links simbólicos".into(),
            ));
        }
        p = path.parent();
    }
    Ok(())
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn reference_installation_and_parent_traversal_are_rejected() {
        let home = PathBuf::from(std::env::var_os("HOME").unwrap());
        assert!(Installer::new(home.join(".local/share/LauncherDoRafa/xmem")).is_err());
        assert!(Installer::new(home.join(".local/share/LauncherDoRafa")).is_err());
        assert!(Installer::new(PathBuf::from("/tmp/a/../b")).is_err());
        assert!(Installer::new(PathBuf::from("relative")).is_err());
    }
    #[test]
    fn existing_unmanaged_directory_is_preserved() {
        let root = std::env::temp_dir().join(format!("launcher-unmanaged-{}", std::process::id()));
        fs::create_dir(&root).unwrap();
        fs::write(root.join("keep"), "original").unwrap();
        let installer = Installer::new(root.clone()).unwrap();
        assert!(installer.claim_root().is_err());
        assert_eq!(fs::read_to_string(root.join("keep")).unwrap(), "original");
        assert!(!root.join(".launcher-managed").exists());
        fs::remove_dir_all(root).unwrap();
    }
    #[test]
    fn application_specific_windows_version_does_not_validate_global_prefix() {
        let valid = "[Software\\Microsoft\\Windows NT\\CurrentVersion] 0\n\"ProductName\"=\"Microsoft Windows 11\"\n\"CurrentBuildNumber\"=\"22000\"";
        assert!(validate_windows_version(valid).is_ok());
        assert!(
            validate_windows_version(
                &valid.replace("Software", r"Software\Wine\AppDefaults\app.exe")
            )
            .is_err()
        );
        assert!(
            validate_windows_version(&valid.replace("Software", "Software\\Wow6432Node")).is_err()
        );
        assert!(validate_windows_version(&valid.replace("22000", "19045")).is_err());
    }
    #[test]
    fn incomplete_installation_never_validates() {
        let root = std::env::temp_dir().join("missing-launcher-artifacts");
        assert!(validate_artifacts(&root).is_err());
    }
}
