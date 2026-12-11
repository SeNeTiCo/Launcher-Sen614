use crate::{
    core::installation::{InstallationRecord, Installer, validate_artifacts},
    error::{LauncherError, Result},
    models::{
        updates::{Manifest, UpdateSource, hex, require},
        version::{INITIAL_XMEM_COMMIT, UPSTREAM_ORIGIN},
    },
    services::{
        git, processes,
        signatures::{self, Temporary},
        storage::ConfigStore,
    },
};
use serde::{Deserialize, Serialize};
use std::{
    fs::File,
    path::{Path, PathBuf},
};
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct InstalledVersion {
    pub commit: String,
    pub sequence: u64,
    pub manifest_digest: Option<String>,
}
impl InstalledVersion {
    pub fn initial() -> Self {
        Self {
            commit: INITIAL_XMEM_COMMIT.into(),
            sequence: 0,
            manifest_digest: None,
        }
    }
    fn validate(&self) -> Result<()> {
        require(hex(&self.commit, 40), "Commit de versão local inválido")?;
        match &self.manifest_digest {
            None => require(self.sequence == 0, "Sequência inválida para versão local"),
            Some(digest) => require(
                hex(digest, 64) && self.sequence > 0,
                "Referência de aprovação inválida",
            ),
        }
    }
}
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct VersionState {
    pub schema_version: u32,
    pub current: InstalledVersion,
    pub previous: Option<InstalledVersion>,
    pub highest_revision: u64,
    pub highest_manifest_digest: Option<String>,
    pub highest_sequence: u64,
    pub highest_commit: Option<String>,
}
impl VersionState {
    pub fn initial() -> Self {
        Self {
            schema_version: 1,
            current: InstalledVersion::initial(),
            previous: None,
            highest_revision: 0,
            highest_manifest_digest: None,
            highest_sequence: 0,
            highest_commit: None,
        }
    }
    pub fn validate(&self) -> Result<()> {
        require(self.schema_version == 1, "Estado de versões incompatível")?;
        self.current.validate()?;
        if let Some(v) = &self.previous {
            v.validate()?;
            require(
                v.commit != self.current.commit,
                "Versões ativa e anterior duplicadas",
            )?;
        }
        require(
            self.highest_sequence >= self.current.sequence
                && self
                    .previous
                    .as_ref()
                    .is_none_or(|v| self.highest_sequence >= v.sequence),
            "Sequência local inconsistente",
        )?;
        require(
            if self.highest_revision == 0 {
                self.highest_manifest_digest.is_none()
                    && self.highest_sequence == 0
                    && self.highest_commit.is_none()
            } else {
                self.highest_manifest_digest
                    .as_ref()
                    .is_some_and(|h| hex(h, 64))
                    && self.highest_commit.as_ref().is_some_and(|h| hex(h, 40))
            },
            "Histórico de aprovação inconsistente",
        )
    }
    pub(crate) fn accept(&mut self, manifest: &Manifest, digest: &str) -> Result<()> {
        require(
            manifest.revision >= self.highest_revision,
            "Manifesto antigo recusado",
        )?;
        if manifest.revision == self.highest_revision {
            require(
                self.highest_manifest_digest.as_deref() == Some(digest),
                "Conteúdo diferente para a mesma revisão do manifesto",
            )?;
        }
        require(
            manifest.latest().sequence >= self.highest_sequence,
            "Manifesto tenta reduzir a sequência aprovada",
        )?;
        if manifest.latest().sequence == self.highest_sequence {
            require(
                self.highest_commit.as_deref() == Some(&manifest.latest().commit),
                "Sequência já aprovada não pode identificar outro commit",
            )?;
        }
        self.highest_commit = Some(manifest.latest().commit.clone());
        self.highest_revision = manifest.revision;
        self.highest_manifest_digest = Some(digest.into());
        self.highest_sequence = manifest.latest().sequence;
        self.validate()
    }
    pub(crate) fn activate(&mut self, version: InstalledVersion) -> Result<()> {
        version.validate()?;
        require(
            version.commit != self.current.commit,
            "Versão já está ativa",
        )?;
        self.previous = Some(self.current.clone());
        self.current = version;
        self.validate()
    }
    pub(crate) fn rollback(&mut self) -> Result<()> {
        let old = self.previous.take().ok_or_else(|| {
            LauncherError::Validation("Nenhuma versão anterior disponível".into())
        })?;
        self.previous = Some(std::mem::replace(&mut self.current, old));
        self.validate()
    }
}
#[derive(Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Preparation {
    pub version: InstalledVersion,
    pub stage: String,
    pub ready: bool,
}
pub fn load(root: &Path) -> Result<VersionState> {
    managed(root)?;
    let path = root.join("version-state.toml");
    match signatures::read_text(&path, 65536) {
        Ok(text) => {
            let state: VersionState = toml::from_str(&text)?;
            state.validate()?;
            Ok(state)
        }
        Err(LauncherError::Io { source, .. }) if source.kind() == std::io::ErrorKind::NotFound => {
            let record: InstallationRecord = toml::from_str(&signatures::read_text(
                &root.join("installation.toml"),
                65536,
            )?)?;
            require(
                record.schema_version == 1 && record.ready && record.commit == INITIAL_XMEM_COMMIT,
                "A instalação inicial ainda não foi concluída",
            )?;
            Ok(VersionState::initial())
        }
        Err(e) => Err(e),
    }
}
pub(crate) fn save(root: &Path, state: &VersionState) -> Result<()> {
    state.validate()?;
    ConfigStore::new(root.join("version-state.toml")).write_text(&toml::to_string_pretty(state)?)
}
pub(crate) fn managed(root: &Path) -> Result<()> {
    Installer::new(root.into())?;
    require(
        signatures::read_text(&root.join(".launcher-managed"), 64)? == "victory-xmem-launcher:1",
        "Instalação não pertence ao launcher",
    )
}
pub(crate) fn lock(root: &Path) -> Result<File> {
    managed(root)?;
    require(
        processes::output(processes::command("/usr/bin/id").arg("-u"))?.trim() != "0",
        "Execute o launcher como usuário comum, sem sudo",
    )?;
    let lock = processes::exclusive_lock(&root.join("install.lock"))?;
    let scopes = processes::output(processes::command("/usr/bin/systemctl").args([
        "--user",
        "list-units",
        "--state=active",
        "--no-legend",
        "um-*.scope",
    ]))?;
    require(
        scopes.trim().is_empty(),
        "Uma sessão xmem está ativa; encerre-a antes de atualizar ou restaurar",
    )?;
    Ok(lock)
}
pub(crate) fn source(root: &Path) -> Result<UpdateSource> {
    let path = root.join("update-source.toml");
    let text = match signatures::read_text(&path, 4096) {
        Err(LauncherError::Io { source, .. }) if source.kind() == std::io::ErrorKind::NotFound => {
            return Err(LauncherError::Validation(
                "Consulta remota desativada: configure a URL do manifesto e a chave pública".into(),
            ));
        }
        other => other?,
    };
    let source: UpdateSource = toml::from_str(&text)?;
    source.validate()?;
    Ok(source)
}
pub(crate) fn manifest(root: &Path, digest: &str) -> Result<Manifest> {
    require(hex(digest, 64), "Identificador de manifesto inválido")?;
    let folder = root.join("updates/manifests");
    let path = folder.join(format!("{digest}.toml"));
    require(
        signatures::sha256(&path)? == digest,
        "Manifesto local corrompido",
    )?;
    let temp = Temporary::new(&root.join("updates"))?;
    signatures::verify(
        &source(root)?,
        &path,
        &folder.join(format!("{digest}.sig")),
        &temp.0,
    )?;
    // Expiration applies to accepting updates, never to running an installed version offline.
    Manifest::parse(
        &signatures::read_text(&path, crate::models::updates::MANIFEST_LIMIT)?,
        None,
    )
}
pub(crate) fn checkout(root: &Path, version: &InstalledVersion) -> PathBuf {
    root.join("versions").join(&version.commit)
}
pub(crate) fn validate_code(path: &Path, commit: &str) -> Result<()> {
    require(
        processes::output(git::git(path).args(["remote", "get-url", "origin"]))?.trim()
            == UPSTREAM_ORIGIN,
        "Origem do checkout divergente",
    )?;
    validate_revision(path, commit)
}
pub(crate) fn validate_revision(path: &Path, commit: &str) -> Result<()> {
    require(
        processes::output(git::git(path).args(["rev-parse", "HEAD"]))?.trim() == commit,
        "Commit instalado divergente",
    )?;
    require(
        processes::output(git::git(path).args([
            "status",
            "--porcelain=v1",
            "--untracked-files=no",
        ]))?
        .trim()
        .is_empty(),
        "Código do xmem contém alterações locais",
    )
}
pub(crate) fn validate(root: &Path, version: &InstalledVersion) -> Result<PathBuf> {
    version.validate()?;
    if *version == InstalledVersion::initial() {
        let record: InstallationRecord = toml::from_str(&signatures::read_text(
            &root.join("installation.toml"),
            65536,
        )?)?;
        require(
            record.schema_version == 1 && record.ready && record.commit == version.commit,
            "Instalação inicial incompleta",
        )?;
    }
    let path = checkout(root, version);
    let commit = if *version == InstalledVersion::initial() {
        super::port_updates::commit(&path, &version.commit)?
    } else {
        version.commit.clone()
    };
    if commit != version.commit {
        validate_code(&path, &commit)?;
        validate_artifacts(&path)?;
        return Ok(path);
    }
    validate_code(&path, &version.commit)?;
    if let Some(digest) = &version.manifest_digest {
        let manifest = manifest(root, digest)?;
        let release = manifest
            .releases
            .iter()
            .find(|r| r.commit == version.commit && r.sequence == version.sequence)
            .ok_or_else(|| {
                LauncherError::Validation("Versão não consta na aprovação assinada".into())
            })?;
        validate_scripts(&path, release)?;
    }
    if *version != InstalledVersion::initial() {
        let record: Preparation = toml::from_str(&signatures::read_text(
            &path.join(".launcher-preparation.toml"),
            65536,
        )?)?;
        require(
            record.ready && record.version == *version,
            "Preparação dessa versão ainda não foi concluída",
        )?;
    }
    validate_artifacts(&path)?;
    Ok(path)
}
pub(crate) fn validate_scripts(
    path: &Path,
    release: &crate::models::updates::Release,
) -> Result<()> {
    require(
        signatures::sha256(&path.join("setup.sh"))? == release.setup_sha256
            && signatures::sha256(&path.join("run.sh"))? == release.run_sha256,
        "Scripts divergem dos hashes assinados",
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support as fixture;
    use std::fs;
    #[test]
    fn atomic_activation_and_rollback_keep_data_configs_and_revision() {
        let temp = fixture::temporary();
        let root = &temp.0;
        Installer::new(root.into()).unwrap().claim_root().unwrap();
        fs::create_dir(root.join("data")).unwrap();
        fs::write(root.join("data/save"), "progress").unwrap();
        fs::write(root.join("config.toml"), "user config").unwrap();
        let mut state = VersionState::initial();
        state
            .accept(&fixture::parsed(2, 2), &"b".repeat(64))
            .unwrap();
        let next = InstalledVersion {
            commit: "a".repeat(40),
            sequence: 2,
            manifest_digest: Some("b".repeat(64)),
        };
        state.activate(next.clone()).unwrap();
        save(root, &state).unwrap();
        assert_eq!(load(root).unwrap().current, next);
        state.rollback().unwrap();
        save(root, &state).unwrap();
        let restored = load(root).unwrap();
        assert_eq!(restored.current, InstalledVersion::initial());
        assert_eq!(restored.previous, Some(next));
        assert_eq!(restored.highest_revision, 2);
        assert_eq!(restored.highest_sequence, 2);
        assert_eq!(
            fs::read_to_string(root.join("data/save")).unwrap(),
            "progress"
        );
        assert_eq!(
            fs::read_to_string(root.join("config.toml")).unwrap(),
            "user config"
        );
        assert!(!root.join("updates").exists()); // state transaction requires no network
    }
    #[test]
    fn locally_confirmed_version_can_be_activated_and_rolled_back_without_a_manifest() {
        let temp = fixture::temporary();
        let root = &temp.0;
        Installer::new(root.into()).unwrap().claim_root().unwrap();
        let mut state = VersionState::initial();
        let next = InstalledVersion {
            commit: "a".repeat(40),
            sequence: 0,
            manifest_digest: None,
        };
        state.activate(next.clone()).unwrap();
        save(root, &state).unwrap();
        let mut state = load(root).unwrap();
        assert_eq!(state.current, next);
        assert_eq!(state.highest_revision, 0);
        state.rollback().unwrap();
        assert_eq!(state.current, InstalledVersion::initial());
        assert_eq!(state.previous, Some(next));
    }

    #[test]
    fn interrupted_candidates_never_change_the_active_version() {
        let temp = fixture::temporary();
        let root = &temp.0;
        Installer::new(root.into()).unwrap().claim_root().unwrap();
        let state = VersionState::initial();
        save(root, &state).unwrap();
        let version = InstalledVersion {
            commit: "a".repeat(40),
            sequence: 1,
            manifest_digest: Some("b".repeat(64)),
        };
        let candidate = checkout(root, &version);
        fs::create_dir_all(&candidate).unwrap();
        ConfigStore::new(candidate.join(".launcher-preparation.toml"))
            .write_text(
                &toml::to_string_pretty(&Preparation {
                    version: version.clone(),
                    stage: "mesa".into(),
                    ready: false,
                })
                .unwrap(),
            )
            .unwrap();
        assert!(validate(root, &version).is_err());
        assert_eq!(load(root).unwrap().current, state.current);
    }
}
