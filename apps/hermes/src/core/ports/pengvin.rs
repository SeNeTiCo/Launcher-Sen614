use crate::{
    core::{
        dependencies::{self, log_path},
        ports::{
            DependencyProvider, InstallContext, PortAdapter, PortDependencies, PortInfo,
            PortStatus, pengvin_fallback,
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
const DIRECT_SEEDS: [&str; 1] = ["hkm0b4ywrts.sn.mynetname.net:8776"];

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
    env.push(("GIT_TERMINAL_PROMPT", "0".into()));
    env.push(("GIT_ASKPASS", String::new()));
    env.push(("SSH_ASKPASS", String::new()));
    env.push(("SSH_ASKPASS_REQUIRE", "never".into()));
    Ok(env)
}

fn start_node(rad: &Path, env: &[(&str, String)]) -> Result<()> {
    let mut start = host::env_command("/usr/bin/setsid", env);
    start
        .args(["--wait", "/usr/bin/timeout", "-k", "3", "30"])
        .arg(rad)
        .args(["node", "start"]);
    processes::run_capture(&mut start, &log_path())?;
    Ok(())
}

fn node_ready(rad: &Path, env: &[(&str, String)]) -> bool {
    let mut status = host::env_command("/usr/bin/timeout", env);
    status
        .args(["-k", "3", "8"])
        .arg(rad)
        .args(["node", "status", "--only", "nid"]);
    processes::output(&mut status).is_ok()
}

fn wait_for_node(rad: &Path, env: &[(&str, String)], timeout: Duration) -> Result<()> {
    let deadline = Instant::now() + timeout;
    loop {
        if node_ready(rad, env) {
            return Ok(());
        }
        if Instant::now() >= deadline {
            return Err(LauncherError::Validation(format!(
                "O nó Radicle não ficou pronto em {}s (pode estar sincronizando com a rede). Veja {}",
                timeout.as_secs(),
                paths::radicle_home().join("node/node.log").display()
            )));
        }
        std::thread::sleep(Duration::from_secs(1));
    }
}

fn ensure_radicle_profile(progress: &dyn Fn(&str)) -> Result<()> {
    let env = rad_env()?;
    let rad = rad_path()?;
    let mut check = host::env_command(&rad, &env);
    check.args(["self", "--did"]);
    if processes::output(&mut check).is_err() {
        progress("Inicializando identidade Radicle");
        let mut auth = host::env_command(&rad, &env);
        auth.args(["auth", "--alias", "sen614"]);
        processes::run_capture(&mut auth, &log_path())?;
    }
    Ok(())
}

fn ensure_radicle_node(progress: &dyn Fn(&str)) -> Result<()> {
    let env = rad_env()?;
    let rad = rad_path()?;
    if node_ready(&rad, &env) {
        return Ok(());
    }
    progress("Iniciando o nó Radicle…");
    if let Err(error) = start_node(&rad, &env) {
        progress(&format!("Aviso ao iniciar o nó Radicle: {error}"));
    }
    progress("Aguardando o nó Radicle ficar pronto (sincronizando com a rede)…");
    if wait_for_node(&rad, &env, Duration::from_secs(20)).is_err() {
        progress("Tentando iniciar o nó Radicle novamente…");
        if let Err(error) = start_node(&rad, &env) {
            progress(&format!("Aviso ao reiniciar o nó Radicle: {error}"));
        }
        wait_for_node(&rad, &env, Duration::from_secs(30))?;
    }
    Ok(())
}

fn ensure_seed_policy(rad: &Path, env: &[(&str, String)]) -> Result<()> {
    let mut last_error = None;
    for attempt in 0..5 {
        let mut seed = host::env_command(rad, env);
        seed.args(["seed", "--no-fetch", "--scope", "followed", RID]);
        match processes::run_capture(&mut seed, &log_path()) {
            Ok(_) => return Ok(()),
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

fn connect_seeds(rad: &Path, env: &[(&str, String)], progress: &dyn Fn(&str)) -> bool {
    progress("Conectando ao seed Radicle…");
    for endpoint in DIRECT_SEEDS {
        let mut connect = host::env_command("/usr/bin/timeout", env);
        connect
            .args(["-k", "3", "8"])
            .arg(rad)
            .args([
                "node",
                "connect",
                "--timeout",
                "5s",
                &format!("{SEED}@{endpoint}"),
            ]);
        if processes::run_capture(&mut connect, &log_path()).is_ok() {
            return true;
        }
    }
    progress("Seed direto indisponível; usando a descoberta da rede Radicle…");
    false
}

fn sync_args(attempt: u32, use_direct_seed: bool) -> Vec<&'static str> {
    let mut args = vec!["sync", "--fetch", "--replicas", "1"];
    if attempt == 1 && use_direct_seed {
        args.extend(["--seed", SEED]);
    } else {
        args.extend(["--max-replicas", "3"]);
    }
    args.extend([
        "--timeout",
        "10s",
        "--signed-refs-feature-level",
        "parent",
        RID,
    ]);
    args
}

fn sync_deadline(connected_direct_seed: bool) -> Duration {
    if connected_direct_seed {
        Duration::from_secs(45)
    } else {
        Duration::from_secs(20)
    }
}

fn storage_ready(storage: &Path) -> bool {
    storage.join("refs/rad/id").is_file()
        && storage.join("refs/heads/main").is_file()
        && fs::read_dir(storage.join("objects/pack"))
            .map(|mut entries| entries.next().is_some())
            .unwrap_or(false)
}

fn signed_refs_ready(rad: &Path, env: &[(&str, String)]) -> bool {
    let mut inspect = host::env_command("/usr/bin/timeout", env);
    inspect
        .args(["-k", "3", "10"])
        .arg(rad)
        .args(["inspect", "--sigrefs", RID]);
    processes::output(&mut inspect)
        .map(|text| text.contains(pengvin_fallback::DELEGATE_NID))
        .unwrap_or(false)
}

fn sync_repository(
    rad: &Path,
    env: &[(&str, String)],
    connected_direct_seed: bool,
    progress: &dyn Fn(&str),
) -> Result<()> {
    let storage = storage_dir();
    if storage_ready(&storage) || signed_refs_ready(rad, env) {
        return Ok(());
    }
    let deadline = Instant::now() + sync_deadline(connected_direct_seed);
    let mut attempt = 0u32;
    loop {
        attempt += 1;
        progress(&format!(
            "Sincronizando o PengVIn pela rede Radicle (tentativa {attempt})…"
        ));
        let mut sync = host::env_command("/usr/bin/timeout", env);
        sync.args(["-k", "3", "30"])
            .arg(rad)
            .args(sync_args(attempt, connected_direct_seed));
        let _ = processes::run_capture(&mut sync, &log_path());
        if storage_ready(&storage) || signed_refs_ready(rad, env) {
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

fn clone_from_verified_storage(
    storage: &Path,
    dest: &Path,
    progress: &dyn Fn(&str),
) -> Result<()> {
    clean_destination(dest)?;
    progress("Preparando o código-fonte do PengVIn a partir do repositório verificado…");
    let env = vec![
        ("GIT_CONFIG_GLOBAL", "/dev/null".into()),
        ("GIT_CONFIG_SYSTEM", "/dev/null".into()),
        ("GIT_TERMINAL_PROMPT", "0".into()),
        ("GIT_ASKPASS", String::new()),
        ("SSH_ASKPASS", String::new()),
        ("SSH_ASKPASS_REQUIRE", "never".into()),
    ];
    let mut clone = host::env_command("/usr/bin/timeout", &env);
    clone
        .args(["-k", "3", "120", "/usr/bin/git", "clone", "--"])
        .arg(storage)
        .arg(dest);
    processes::run_capture(&mut clone, &log_path())
        .map_err(|error| LauncherError::Validation(format!("Clone local falhou: {error}")))?;
    if !dest.join("install.sh").is_file() {
        return Err(LauncherError::Validation(
            "Checkout do PengVIn não contém install.sh".into(),
        ));
    }
    Ok(())
}

fn clone_via_radicle(
    rad: &Path,
    env: &[(&str, String)],
    dest: &Path,
    progress: &dyn Fn(&str),
) -> Result<()> {
    clean_destination(dest)?;
    progress("Baixando PengVIn pelo Radicle (pode demorar)");
    let mut clone = host::env_command("/usr/bin/timeout", env);
    clone
        .args(["-k", "3", "180"])
        .arg(rad)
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
    processes::run_capture(&mut clone, &log_path())?;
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

    let storage = storage_dir();
    let env = rad_env()?;
    let rad = rad_path()?;

    // Try P2P Radicle first if node comes up cleanly.
    let radicle_error = match ensure_radicle_node(progress) {
        Ok(()) => {
            if let Err(error) = ensure_seed_policy(&rad, &env) {
                Some(error)
            } else {
                let connected_direct = connect_seeds(&rad, &env, progress);
                match sync_repository(&rad, &env, connected_direct, progress) {
                    Ok(()) => match clone_via_radicle(&rad, &env, &dest, progress) {
                        Ok(()) => return Ok(dest),
                        Err(error) => {
                            if storage_ready(&storage)
                                && clone_from_verified_storage(&storage, &dest, progress).is_ok()
                            {
                                return Ok(dest);
                            }
                            Some(error)
                        }
                    },
                    Err(error) => Some(error),
                }
            }
        }
        Err(error) => Some(error),
    };

    // Automatic verified HTTPS fallback (Ed25519 + anchor commit verification).
    progress("Sincronização P2P não concluiu; tentando fonte assinada via HTTPS…");
    match pengvin_fallback::fetch_verified_storage(&storage, &log_path(), progress) {
        Ok(verified_storage) => {
            if !storage_ready(&verified_storage) {
                return Err(LauncherError::Validation(
                    "O fallback HTTPS baixou dados, mas o armazenamento verificado do PengVIn ficou incompleto".into(),
                ));
            }
            clone_from_verified_storage(&verified_storage, &dest, progress)?;
            Ok(dest)
        }
        Err(https_error) => {
            let p2p_detail = radicle_error
                .map(|e| e.to_string())
                .unwrap_or_else(|| "indisponível".into());
            Err(LauncherError::Validation(format!(
                "Não foi possível obter o PengVIn pelo Radicle ({p2p_detail}); o fallback HTTPS verificado também falhou: {https_error}"
            )))
        }
    }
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
        ensure_radicle_profile(progress)?;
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

    #[test]
    fn direct_seeds_excludes_dead_pengvin_hostname() {
        assert!(!super::DIRECT_SEEDS.is_empty());
        assert!(
            !super::DIRECT_SEEDS
                .iter()
                .any(|seed| seed.contains("seed.pengvin.dev"))
        );
    }

    #[test]
    fn sync_args_passes_direct_seed_on_first_attempt_and_falls_back_to_network() {
        let first_direct = super::sync_args(1, true);
        assert!(first_direct.windows(2).any(|w| w == ["--seed", super::SEED]));
        assert!(first_direct.windows(2).any(|w| w == ["--timeout", "10s"]));
        assert!(
            first_direct
                .windows(2)
                .any(|w| w == ["--signed-refs-feature-level", "parent"])
        );
        assert!(!first_direct.contains(&"--max-replicas"));

        let retry_network = super::sync_args(2, true);
        assert!(!retry_network.contains(&"--seed"));
        assert!(
            retry_network
                .windows(2)
                .any(|w| w == ["--max-replicas", "3"])
        );

        let no_direct = super::sync_args(1, false);
        assert!(!no_direct.contains(&"--seed"));
        assert!(no_direct.windows(2).any(|w| w == ["--max-replicas", "3"]));
    }

    #[test]
    fn sync_deadline_is_shorter_when_direct_seed_is_unreachable() {
        assert!(super::sync_deadline(false) < super::sync_deadline(true));
    }
}
