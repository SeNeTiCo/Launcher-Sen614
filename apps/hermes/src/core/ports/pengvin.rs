use crate::{
    core::{
        dependencies::{self, log_path},
        ports::{
            DependencyProvider, InstallContext, PortAdapter, PortDependencies, PortInfo, PortStatus,
        },
    },
    error::{LauncherError, Result},
    services::{host, packages::DistroFamily, paths, processes, tools},
};
use std::{
    fs,
    os::unix::fs::PermissionsExt,
    path::{Path, PathBuf},
    time::{Duration, Instant},
};

const RID: &str = "rad:z2K8fticzSEZb5PF9YDFk2GHY3V3b";
const SEED: &str = "z6MkoD4tKh4U8QKLQi5c91QMrAPJNVKsXEmfXEWHnZN5YenP";

pub const PACKAGE_KEYS: &[&str] = &[
    "base",
    "git",
    "curl",
    "archive",
    "build_tools",
    "python",
    "glslang",
    "vulkan",
    "x11_dev",
    "wayland_dev",
    "pipewire_dev",
    "x11_extras",
    "audio_dev",
    "fontconfig_dev",
    "radv_driver",
    "pengvin_extras",
];
pub const TOOL_KEYS: &[&str] = &["radicle", "rustup"];

pub struct PengVin;

fn source_dir() -> PathBuf {
    paths::ports_dir().join("pengvin").join("PengVIn")
}

fn launcher_binary() -> PathBuf {
    paths::host_xdg_data_home()
        .join("PengVIn")
        .join("current")
        .join("pengvin")
}

fn executable(path: &Path) -> bool {
    path.metadata()
        .is_ok_and(|meta| meta.is_file() && meta.permissions().mode() & 0o111 != 0)
}

fn rad_path() -> Result<PathBuf> {
    Ok(tools::radicle_bin_dir()?.join("rad"))
}

fn rad_env() -> Result<Vec<(&'static str, String)>> {
    let mut env = tools::tool_env()?;
    env.push(("RAD_PASSPHRASE", String::new()));
    Ok(env)
}

fn start_node(rad: &Path, env: &[(&str, String)]) -> Result<()> {
    let mut start = host::env_command(rad, env);
    start.args(["node", "start"]);
    processes::run(&mut start, &log_path())
}

fn wait_for_node(rad: &Path, env: &[(&str, String)], timeout: Duration) -> Result<()> {
    let deadline = Instant::now() + timeout;
    loop {
        let mut status = host::env_command(rad, env);
        status.args(["node", "status", "--only", "nid"]);
        if processes::output(&mut status).is_ok() {
            return Ok(());
        }
        if Instant::now() >= deadline {
            return Err(LauncherError::Validation(
                "O nó Radicle não respondeu no tempo esperado".into(),
            ));
        }
        std::thread::sleep(Duration::from_secs(1));
    }
}

fn ensure_radicle_identity(progress: &dyn Fn(&str)) -> Result<()> {
    let env = rad_env()?;
    let rad = rad_path()?;
    let mut check = host::env_command(&rad, &env);
    check.args(["self", "--did"]);
    if processes::output(&mut check).is_err() {
        progress("Inicializando identidade Radicle");
        let mut auth = host::env_command(&rad, &env);
        auth.args(["auth", "--alias", "sen614"]);
        processes::run(&mut auth, &log_path())?;
    }
    // Starting an already-running node is harmless; wait until its control
    // socket answers before issuing network commands.
    let _ = start_node(&rad, &env);
    if wait_for_node(&rad, &env, Duration::from_secs(20)).is_err() {
        let _ = start_node(&rad, &env);
        wait_for_node(&rad, &env, Duration::from_secs(40)).map_err(|_| {
            LauncherError::Validation(format!(
                "O nó Radicle não iniciou; veja {}",
                log_path().display()
            ))
        })?;
    }
    Ok(())
}

fn ensure_seed_policy(rad: &Path, env: &[(&str, String)]) -> Result<()> {
    let mut last_error = None;
    for attempt in 0..5 {
        let mut seed = host::env_command(rad, env);
        seed.args(["seed", "--no-fetch", "--scope", "followed", RID]);
        match processes::run(&mut seed, &log_path()) {
            Ok(()) => return Ok(()),
            Err(error) => last_error = Some(error),
        }
        if attempt < 4 {
            std::thread::sleep(Duration::from_secs(2));
        }
    }
    Err(last_error.unwrap_or_else(|| {
        LauncherError::Validation("Não foi possível registrar o seed do PengVIn".into())
    }))
}

fn storage_dir() -> PathBuf {
    paths::radicle_home()
        .join("storage")
        .join(RID.trim_start_matches("rad:"))
}

fn connect_seed(rad: &Path, env: &[(&str, String)]) {
    let mut connect = host::env_command(rad, env);
    connect.args([
        "node",
        "connect",
        "--timeout",
        "10s",
        &format!("{SEED}@hkm0b4ywrts.sn.mynetname.net:8776"),
    ]);
    let _ = processes::run(&mut connect, &log_path());
}

fn storage_ready(storage: &Path) -> bool {
    storage.join("refs/rad/id").is_file()
        && storage.join("refs/heads/main").is_file()
        && fs::read_dir(storage.join("objects/pack"))
            .map(|mut entries| entries.next().is_some())
            .unwrap_or(false)
}

fn sync_repository(rad: &Path, env: &[(&str, String)], progress: &dyn Fn(&str)) -> Result<()> {
    let storage = storage_dir();
    if storage_ready(&storage) {
        return Ok(());
    }
    let deadline = Instant::now() + Duration::from_secs(120);
    let mut attempt = 0u32;
    loop {
        attempt += 1;
        progress(&format!(
            "Sincronizando com a rede Radicle (tentativa {attempt})…"
        ));
        // Bound each attempt so a stuck control socket cannot block forever.
        let mut sync = host::env_command("/usr/bin/timeout", env);
        sync.args(["-k", "3", "60"])
            .arg(rad)
            .args(["sync", "--fetch", "--replicas", "1"]);
        if attempt > 1 {
            sync.args(["--max-replicas", "3"]);
        }
        sync.args([
            "--timeout",
            "10s",
            "--signed-refs-feature-level",
            "parent",
            RID,
        ]);
        let _ = processes::run(&mut sync, &log_path());
        if storage_ready(&storage) {
            return Ok(());
        }
        if Instant::now() >= deadline {
            break;
        }
        std::thread::sleep(Duration::from_secs(3));
    }
    Err(LauncherError::Validation(format!(
        "Não foi possível sincronizar o PengVIn pela rede Radicle; veja {}",
        log_path().display()
    )))
}

fn clean_destination(dest: &Path) -> Result<()> {
    match fs::symlink_metadata(dest) {
        Ok(metadata) if metadata.file_type().is_symlink() => Err(LauncherError::Validation(
            "Destino do PengVIn não pode ser um link simbólico".into(),
        )),
        Ok(metadata) if metadata.is_dir() => {
            fs::remove_dir_all(dest).map_err(|e| LauncherError::io(dest, e))
        }
        Ok(_) => Err(LauncherError::Validation(format!(
            "Destino do PengVIn não é uma pasta: {}",
            dest.display()
        ))),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(error) => Err(LauncherError::io(dest, error)),
    }
}

fn clone_source(
    rad: &Path,
    env: &[(&str, String)],
    dest: &Path,
    progress: &dyn Fn(&str),
) -> Result<()> {
    clean_destination(dest)?;
    progress("Baixando PengVIn pelo Radicle (pode demorar)");
    let mut clone = host::env_command(rad, env);
    clone
        .args([
            "clone",
            "--seed",
            SEED,
            "--scope",
            "followed",
            "--timeout",
            "90s",
            "--signed-refs-feature-level",
            "parent",
            RID,
        ])
        .arg(dest);
    processes::run(&mut clone, &log_path())?;
    if !dest.join("install.sh").is_file() {
        return Err(LauncherError::Validation(
            "Checkout do PengVIn não contém install.sh".into(),
        ));
    }
    Ok(())
}

fn ensure_source(progress: &dyn Fn(&str)) -> Result<PathBuf> {
    let dest = source_dir();
    if dest.join(".git").is_dir() && dest.join("install.sh").is_file() {
        return Ok(dest);
    }
    if dest.exists() {
        clean_destination(&dest)?;
    }
    let parent = dest
        .parent()
        .ok_or_else(|| LauncherError::Validation("Destino do PengVIn inválido".into()))?;
    fs::create_dir_all(parent).map_err(|e| LauncherError::io(parent, e))?;
    let env = rad_env()?;
    let rad = rad_path()?;
    ensure_seed_policy(&rad, &env)?;
    connect_seed(&rad, &env);
    let mut last_error = None;
    for attempt in 1..=3 {
        if attempt > 1 {
            progress(&format!(
                "Tentando baixar o PengVIn novamente ({attempt}/3)…"
            ));
        }
        if let Err(error) = sync_repository(&rad, &env, progress) {
            last_error = Some(error);
            continue;
        }
        match clone_source(&rad, &env, &dest, progress) {
            Ok(()) => return Ok(dest),
            Err(error) => {
                last_error = Some(error);
                std::thread::sleep(Duration::from_secs(3));
            }
        }
    }
    Err(last_error.unwrap_or_else(|| {
        LauncherError::Validation(format!(
            "Não foi possível baixar o PengVIn pelo Radicle; veja {}",
            log_path().display()
        ))
    }))
}

impl DependencyProvider for PengVin {
    fn dependencies(&self) -> PortDependencies {
        PortDependencies {
            packages: PACKAGE_KEYS,
            tools: TOOL_KEYS,
        }
    }

    fn package_extras(&self, family: DistroFamily) -> Option<&'static str> {
        Some(match family {
            DistroFamily::Fedora => include_str!("../../../config/packages/fedora.toml"),
            DistroFamily::Debian => include_str!("../../../config/packages/debian.toml"),
            DistroFamily::Arch => include_str!("../../../config/packages/arch.toml"),
            DistroFamily::OpenSuse => include_str!("../../../config/packages/opensuse.toml"),
        })
    }
}

impl PortAdapter for PengVin {
    fn info(&self) -> PortInfo {
        PortInfo {
            id: "pengvin",
            name: "PengVIn",
            version: "canal oficial",
            description: "Port nativo Linux para AMD RDNA 2/3/4. O instalador e o launcher oficiais cuidam de build, atualizações, saves e execução.",
            link: "https://radicle.network/nodes/oak.radicle.garden/rad%3Az2K8fticzSEZb5PF9YDFk2GHY3V3b",
        }
    }

    fn status(&self) -> Result<PortStatus> {
        let launcher = launcher_binary();
        if executable(&launcher) {
            Ok(PortStatus::Installed { launcher })
        } else {
            Ok(PortStatus::NotInstalled)
        }
    }

    fn install(&self, ctx: &InstallContext, progress: &dyn Fn(&str)) -> Result<String> {
        if self.status()?.is_installed() {
            return Ok("PengVIn já está instalado".into());
        }
        dependencies::ensure(self, ctx.authorized, progress)?;
        ensure_radicle_identity(progress)?;
        let source = ensure_source(progress)?;
        progress("Executando o instalador oficial do PengVIn (pode demorar bastante)");
        let mut env = tools::tool_env()?;
        // Avoid auto-opening the PengVIn GUI during installation.
        env.push(("DISPLAY", String::new()));
        env.push(("WAYLAND_DISPLAY", String::new()));
        env.push(("RAD_PASSPHRASE", String::new()));
        let mut install = host::env_command_in("/usr/bin/bash", &env, &source);
        install.arg("install.sh");
        processes::run(&mut install, &log_path())?;
        if !self.status()?.is_installed() {
            return Err(LauncherError::Validation(
                "O instalador do PengVIn terminou, mas o executável não foi encontrado".into(),
            ));
        }
        Ok("PengVIn instalado. Use Abrir PengVIn para iniciar.".into())
    }

    fn open(&self) -> Result<()> {
        let PortStatus::Installed { launcher } = self.status()? else {
            return Err(LauncherError::Validation(
                "Instale o PengVIn antes de abrir".into(),
            ));
        };
        let env = tools::tool_env()?;
        let mut command = host::env_command_in(&launcher, &env, &paths::home());
        command
            .arg("gui")
            .stdin(std::process::Stdio::null())
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null());
        command
            .spawn()
            .map_err(|e| LauncherError::io(&launcher, e))?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::PengVin;
    use crate::core::ports::DependencyProvider;
    use crate::services::packages::{self, DistroFamily};

    #[test]
    fn every_catalog_covers_the_pengvin_logical_dependencies() {
        for family in [
            DistroFamily::Fedora,
            DistroFamily::Debian,
            DistroFamily::Arch,
            DistroFamily::OpenSuse,
        ] {
            let catalog =
                packages::catalog_with_extra(family, PengVin.package_extras(family)).unwrap();
            let expanded = catalog.expand(super::PACKAGE_KEYS).unwrap();
            assert!(!expanded.is_empty());
            assert!(
                expanded
                    .iter()
                    .all(|name| catalog.allowlist().contains(name))
            );
        }
    }

    #[test]
    fn every_catalog_has_the_optional_pengvin_tools() {
        for family in [
            DistroFamily::Fedora,
            DistroFamily::Debian,
            DistroFamily::Arch,
            DistroFamily::OpenSuse,
        ] {
            let catalog =
                packages::catalog_with_extra(family, PengVin.package_extras(family)).unwrap();
            let packages = catalog.expand(&["pengvin_extras"]).unwrap();
            assert!(
                packages.iter().any(|name| name == "spirv-tools"),
                "{family:?}"
            );
            assert!(
                packages
                    .iter()
                    .any(|name| name == "patch" || name == "base-devel"),
                "{family:?}"
            );
        }
    }
}
