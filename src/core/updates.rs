use crate::{
    core::{
        execution,
        installation::{self, Installer},
        versions::{self, InstalledVersion, Preparation, VersionState},
    },
    error::{LauncherError, Result},
    models::{
        config::LauncherConfig,
        updates::{MANIFEST_LIMIT, Manifest, Release, UpdateSource, hex, require},
        version::UPSTREAM_ORIGIN,
    },
    services::{
        dnf, downloads, git, processes,
        signatures::{self, Temporary},
        storage::ConfigStore,
        system,
    },
};
use std::{
    fs,
    io::Write,
    path::Path,
    time::{SystemTime, UNIX_EPOCH},
};
#[derive(Debug)]
pub struct UpdateOffer {
    pub release: Release,
    pub manifest_digest: String,
    pub revision: u64,
    pub available: bool,
}
pub fn configure(root: &Path, url: &str, public_key_hex: &str) -> Result<()> {
    let source = UpdateSource {
        schema_version: 1,
        manifest_url: url.into(),
        public_key_hex: public_key_hex.into(),
    };
    source.validate()?;
    require(
        crate::services::processes::output(
            crate::services::processes::command("/usr/bin/id").arg("-u"),
        )?
        .trim()
            != "0",
        "Execute o launcher como usuário comum, sem sudo",
    )?;
    Installer::new(root.into())?.claim_root()?;
    let _lock = crate::services::processes::exclusive_lock(&root.join("install.lock"))?;
    let path = root.join("update-source.toml");
    if path.exists() {
        require(
            versions::source(root)? == source,
            "Fonte já configurada; substituição de chave/URL exige procedimento explícito de rotação",
        )?;
        return Ok(());
    }
    require(
        !root.join("version-state.toml").exists(),
        "Não é permitido criar outra confiança após registrar versões",
    )?;
    ConfigStore::new(&path).write_text(&toml::to_string_pretty(&source)?)
}
pub fn check(root: &Path) -> Result<UpdateOffer> {
    let _lock = versions::lock(root)?;
    let (_, offer) = check_locked(root)?;
    Ok(offer)
}
fn check_locked(root: &Path) -> Result<(VersionState, UpdateOffer)> {
    let source = versions::source(root)?;
    versions::load(root)?;
    let folder = root.join("updates");
    fs::create_dir_all(folder.join("manifests")).map_err(|e| LauncherError::io(&folder, e))?;
    let logs = root.join("logs");
    fs::create_dir_all(&logs).map_err(|e| LauncherError::io(&logs, e))?;
    let temp = Temporary::new(&folder)?;
    let file = temp.0.join("manifest.toml");
    let sig = temp.0.join("manifest.sig");
    let log = logs.join("updates.log");
    downloads::fetch_manifest_part(&source.manifest_url, &file, MANIFEST_LIMIT, &log)?;
    downloads::fetch_manifest_part(&format!("{}.sig", source.manifest_url), &sig, 64, &log)?;
    let result = accept_downloaded(root, &file, &sig, &temp.0);
    if let Err(error) = &result {
        event(root, &format!("manifest rejected: {error}"))?;
    }
    result
}
fn accept_downloaded(
    root: &Path,
    file: &Path,
    sig: &Path,
    work: &Path,
) -> Result<(VersionState, UpdateOffer)> {
    let source = versions::source(root)?;
    let mut state = versions::load(root)?;
    let folder = root.join("updates");
    signatures::verify(&source, file, sig, work)?;
    let manifest = Manifest::parse(&signatures::read_text(file, MANIFEST_LIMIT)?, Some(now()?))?;
    let digest = signatures::sha256(file)?;
    state.accept(&manifest, &digest)?;
    // Both immutable approval files are durable before state references their digest.
    ConfigStore::new(folder.join("manifests").join(format!("{digest}.toml")))
        .write_bytes(&signatures::read(file, MANIFEST_LIMIT)?)?;
    ConfigStore::new(folder.join("manifests").join(format!("{digest}.sig")))
        .write_bytes(&signatures::read(sig, 64)?)?;
    versions::save(root, &state)?;
    event(
        root,
        &format!(
            "manifest accepted revision={} digest={digest}",
            manifest.revision
        ),
    )?;
    let release = manifest.latest().clone();
    let available =
        release.commit != state.current.commit && release.sequence > state.current.sequence;
    Ok((
        state,
        UpdateOffer {
            release,
            manifest_digest: digest,
            revision: manifest.revision,
            available,
        },
    ))
}
pub fn apply(root: &Path, authorize_packages: bool, mut progress: impl FnMut(&str)) -> Result<()> {
    let _lock = versions::lock(root)?;
    system::inspect()?;
    let current = versions::load(root)?;
    let active = versions::validate(root, &current.current)?;
    progress("Consultando manifesto assinado");
    let (mut state, offer) = check_locked(root)?;
    event(
        root,
        &format!(
            "update requested current={} candidate={}",
            state.current.commit, offer.release.commit
        ),
    )?;
    if !offer.available {
        progress("A versão aprovada já está instalada");
        return Ok(());
    }
    let log = root.join("logs/updates.log");
    let missing = dnf::missing_packages()?;
    if !missing.is_empty() {
        require(
            authorize_packages,
            "Há dependências ausentes; autorize somente a instalação de pacotes do perfil local",
        )?;
        crate::services::processes::run(&mut dnf::install_command(&missing, true)?, &log)?;
        require(
            dnf::missing_packages()?.is_empty(),
            "Ainda existem dependências ausentes",
        )?;
    }
    let candidate = offer.release.commit.clone();
    if let Some(previous) = &state.previous
        && previous.commit == candidate
    {
        let path = versions::validate(root, previous)?;
        versions::validate_scripts(&path, &offer.release)?;
        let reusable = previous.clone();
        state.activate(reusable)?;
        versions::save(root, &state)?;
        activated_log(root, &state, "update")?;
        progress("Versão anterior já preparada ativada");
        return Ok(());
    }
    progress("Obtendo apenas o commit aprovado e reutilizando objetos Git");
    let checkout = git::prepare_incremental(root, &candidate, &active, &log)?;
    versions::validate_code(&checkout, &candidate)?;
    versions::validate_scripts(&checkout, &offer.release)?;
    let version = InstalledVersion {
        commit: candidate,
        sequence: offer.release.sequence,
        manifest_digest: Some(offer.manifest_digest),
    };
    let preparation = checkout.join(".launcher-preparation.toml");
    if preparation.exists() {
        let previous: Preparation = toml::from_str(&signatures::read_text(&preparation, 65536)?)?;
        if previous.ready {
            require(
                previous.version.commit == version.commit
                    && previous.version.sequence <= version.sequence,
                "Candidato já preparado tem identidade incompatível",
            )?;
            versions::validate(root, &previous.version)?;
            state.activate(previous.version)?;
            versions::save(root, &state)?;
            activated_log(root, &state, "update")?;
            progress("Versão preparada anteriormente ativada");
            return Ok(());
        }
    }
    record(&preparation, &version, "configuration", false)?;
    execution::migrate_config(&active, &checkout)?;
    installation::prepare_checkout(root, &checkout, &log, |step| {
        versions::validate_code(&checkout, &version.commit)?;
        record(&preparation, &version, step, false)?;
        event(
            root,
            &format!("prepare commit={} step={step}", version.commit),
        )?;
        progress(&format!("Preparando atualização: {step}"));
        Ok(())
    })?;
    record(&preparation, &version, "validation", false)?;
    versions::validate_code(&checkout, &version.commit)?;
    versions::validate_scripts(&checkout, &offer.release)?;
    installation::validate_artifacts(&checkout)?;
    record(&preparation, &version, "complete", true)?;
    versions::validate(root, &version)?;
    state.activate(version)?;
    versions::save(root, &state)?;
    activated_log(root, &state, "update")?;
    progress("Atualização validada e ativada; versão anterior preservada");
    Ok(())
}
pub fn apply_main(
    root: &Path,
    mut progress: impl FnMut(&str),
    confirm: impl FnOnce(&str, &str) -> Result<bool>,
) -> Result<String> {
    let _lock = versions::lock(root)?;
    let config: LauncherConfig = ConfigStore::new(root.join("config.toml")).load()?;
    require(
        !config.use_existing_environment,
        "A atualização pela main requer uma instalação gerenciada pelo launcher",
    )?;
    let mut state = versions::load(root)?;
    let active = versions::validate(root, &state.current)?;
    let current = processes::output(git::git(&active).args(["rev-parse", "HEAD"]))?;
    let current = current.trim();
    progress("Consultando a branch main");
    let remote = processes::output(git::git(root).args([
        "ls-remote",
        "--exit-code",
        UPSTREAM_ORIGIN,
        "refs/heads/main",
    ]))?;
    let (candidate, reference) = remote.trim().split_once('\t').ok_or_else(|| {
        LauncherError::Validation("Resposta inválida ao consultar a branch main".into())
    })?;
    require(
        hex(candidate, 40) && reference == "refs/heads/main",
        "Resposta inválida ao consultar a branch main",
    )?;
    if current == candidate {
        return Ok("O port selecionado já está na versão mais recente.".into());
    }
    require(
        candidate != state.current.commit,
        "O SHA da main coincide com a pasta da instalação ativa; use Restaurar anterior",
    )?;
    if !confirm(current, candidate)? {
        return Ok("Atualização cancelada".into());
    }

    if let Some(previous) = state.previous.clone().filter(|v| v.commit == candidate)
        && versions::validate(root, &previous).is_ok_and(|p| {
            processes::output(git::git(&p).args(["rev-parse", "HEAD"]))
                .is_ok_and(|head| head.trim() == candidate)
        })
    {
        state.activate(previous)?;
    } else {
        let log = root.join("logs/update-port.log");
        progress("Obtendo o commit selecionado");
        let checkout = git::prepare_incremental(root, candidate, &active, &log)?;
        let version = InstalledVersion {
            commit: candidate.into(),
            sequence: 0,
            manifest_digest: None,
        };
        let preparation = checkout.join(".launcher-preparation.toml");
        record(&preparation, &version, "configuration", false)?;
        execution::migrate_config(&active, &checkout)?;
        installation::prepare_checkout(root, &checkout, &log, |step| {
            versions::validate_code(&checkout, candidate)?;
            record(&preparation, &version, step, false)?;
            progress(&format!("Preparando atualização: {step}"));
            Ok(())
        })?;
        versions::validate_code(&checkout, candidate)?;
        installation::validate_artifacts(&checkout)?;
        record(&preparation, &version, "complete", true)?;
        versions::validate(root, &version)?;
        state.activate(version)?;
    }
    versions::save(root, &state)?;
    Ok("Atualização validada e ativada; versão anterior preservada".into())
}

pub fn rollback(root: &Path) -> Result<VersionState> {
    let _lock = versions::lock(root)?;
    rollback_locked(root)
}

pub(crate) fn rollback_locked(root: &Path) -> Result<VersionState> {
    let mut state = versions::load(root)?;
    let previous = state
        .previous
        .as_ref()
        .ok_or_else(|| LauncherError::Validation("Nenhuma versão anterior disponível".into()))?;
    versions::validate(root, previous)?;
    // Each version retains its own F1 settings. Shared launcher TOML and saves stay untouched.
    event(
        root,
        &format!(
            "rollback requested from={} to={}",
            state.current.commit, previous.commit
        ),
    )?;
    state.rollback()?;
    versions::save(root, &state)?;
    activated_log(root, &state, "rollback")?;
    Ok(state)
}
fn activated_log(root: &Path, state: &VersionState, operation: &str) -> Result<()> {
    event(
        root,
        &format!("{operation} activated commit={}", state.current.commit),
    )
    .map_err(|error| {
        LauncherError::Validation(format!(
            "A versão {} está ativa, mas o registro no log falhou: {error}",
            state.current.commit
        ))
    })
}
fn event(root: &Path, message: &str) -> Result<()> {
    let path = root.join("logs/updates.log");
    fs::create_dir_all(root.join("logs")).map_err(|e| LauncherError::io(&path, e))?;
    let text = format!("[launcher unix_utc={}] {message}\n", now()?);
    let mut file =
        crate::services::logs::open(&path, false).map_err(|e| LauncherError::io(&path, e))?;
    if file
        .metadata()
        .map_err(|e| LauncherError::io(&path, e))?
        .len()
        + text.len() as u64
        > 8 * 1024 * 1024
    {
        drop(file);
        fs::rename(&path, path.with_extension("previous.log"))
            .map_err(|e| LauncherError::io(&path, e))?;
        file =
            crate::services::logs::open(&path, false).map_err(|e| LauncherError::io(&path, e))?;
    }
    file.write_all(text.as_bytes())
        .map_err(|e| LauncherError::io(&path, e))
}
fn record(path: &Path, version: &InstalledVersion, stage: &str, ready: bool) -> Result<()> {
    ConfigStore::new(path).write_text(&toml::to_string_pretty(&Preparation {
        version: version.clone(),
        stage: stage.into(),
        ready,
    })?)
}
pub(crate) fn now() -> Result<u64> {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|v| v.as_secs())
        .map_err(|_| LauncherError::Validation("Relógio do sistema anterior a 1970".into()))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn update_events_reject_a_linked_log_before_writing() {
        use std::os::unix::fs::symlink;
        let temp = crate::test_support::temporary();
        fs::create_dir(temp.0.join("logs")).unwrap();
        let document = temp.0.join("document.txt");
        fs::write(&document, "preserved").unwrap();
        symlink(&document, temp.0.join("logs/updates.log")).unwrap();
        assert!(event(&temp.0, "test update").is_err());
        assert_eq!(fs::read_to_string(document).unwrap(), "preserved");
    }

    use crate::{
        core::installation::InstallationRecord, models::version::INITIAL_XMEM_COMMIT,
        test_support as fixture,
    };
    fn root(temp: &Path) -> std::path::PathBuf {
        let root = temp.join("installation");
        Installer::new(root.clone()).unwrap().claim_root().unwrap();
        let record = InstallationRecord {
            schema_version: 1,
            commit: INITIAL_XMEM_COMMIT.into(),
            stage: "complete".into(),
            ready: true,
        };
        ConfigStore::new(root.join("installation.toml"))
            .write_text(&toml::to_string_pretty(&record).unwrap())
            .unwrap();
        root
    }
    fn fresh(revision: u64) -> String {
        let now = now().unwrap();
        fixture::manifest(revision, 2)
            .replace("issued_at = 1000", &format!("issued_at = {}", now - 1))
            .replace("expires_at = 2000", &format!("expires_at = {}", now + 3600))
    }
    #[test]
    fn signed_bundle_is_cached_and_invalid_or_expired_updates_keep_active_state() {
        let temp = fixture::temporary();
        let root = root(&temp.0);
        let source = fixture::keypair(&temp.0);
        configure(&root, &source.manifest_url, &source.public_key_hex).unwrap();
        fs::create_dir_all(root.join("updates/manifests")).unwrap();
        let file = temp.0.join("manifest.toml");
        let sig = temp.0.join("signature");
        fs::write(&file, fresh(2)).unwrap();
        fixture::sign(&temp.0, &file, &sig);
        let (accepted, offer) = accept_downloaded(&root, &file, &sig, &temp.0).unwrap();
        assert!(offer.available);
        assert_eq!(accepted.current, InstalledVersion::initial());
        assert_eq!(
            versions::manifest(&root, &offer.manifest_digest)
                .unwrap()
                .revision,
            2
        );
        let before = fs::read(root.join("version-state.toml")).unwrap();
        for invalid in [
            fresh(1),
            fresh(2).replace(&"b".repeat(64), &"d".repeat(64)),
            fixture::manifest(3, 2),
        ] {
            fs::write(&file, invalid).unwrap();
            fixture::sign(&temp.0, &file, &sig);
            assert!(accept_downloaded(&root, &file, &sig, &temp.0).is_err());
            assert_eq!(fs::read(root.join("version-state.toml")).unwrap(), before);
        }
        fs::write(&file, fresh(3)).unwrap(); // signature still belongs to the expired previous file
        assert!(accept_downloaded(&root, &file, &sig, &temp.0).is_err());
        assert_eq!(fs::read(root.join("version-state.toml")).unwrap(), before);
        fs::write(&file, fixture::manifest(3, 2)).unwrap();
        fixture::sign(&temp.0, &file, &sig);
        let expired_digest = signatures::sha256(&file).unwrap();
        fs::copy(
            &file,
            root.join("updates/manifests")
                .join(format!("{expired_digest}.toml")),
        )
        .unwrap();
        fs::copy(
            &sig,
            root.join("updates/manifests")
                .join(format!("{expired_digest}.sig")),
        )
        .unwrap();
        assert_eq!(
            versions::manifest(&root, &expired_digest).unwrap().revision,
            3
        );
        let cached = root
            .join("updates/manifests")
            .join(format!("{}.toml", offer.manifest_digest));
        fs::write(cached, "corrupt").unwrap();
        assert!(versions::manifest(&root, &offer.manifest_digest).is_err());
    }
    #[test]
    fn active_operation_lock_blocks_checks_updates_and_rollback() {
        let temp = fixture::temporary();
        let root = root(&temp.0);
        let lock = crate::services::processes::exclusive_lock(&root.join("install.lock")).unwrap();
        assert!(check(&root).is_err());
        assert!(apply(&root, false, |_| panic!("must not start work")).is_err());
        assert!(rollback(&root).is_err());
        assert!(!root.join("updates").exists());
        drop(lock);
    }
    #[test]
    fn source_is_disabled_by_default_and_silent_key_replacement_is_refused() {
        let temp = fixture::temporary();
        let root = root(&temp.0);
        assert!(versions::source(&root).is_err());
        assert!(!root.join("update-source.toml").exists());
        let source = fixture::keypair(&temp.0);
        configure(&root, &source.manifest_url, &source.public_key_hex).unwrap();
        configure(&root, &source.manifest_url, &source.public_key_hex).unwrap();
        assert!(configure(&root, &source.manifest_url, &"c".repeat(64)).is_err());
        assert_eq!(versions::source(&root).unwrap(), source);
    }
}
