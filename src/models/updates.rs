use crate::{
    error::{LauncherError, Result},
    models::version::UPSTREAM_ORIGIN,
};
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;
pub const PROFILE: &str = "fedora45-v1";
pub const MANIFEST_LIMIT: usize = 128 * 1024;
pub(crate) fn require(condition: bool, message: &str) -> Result<()> {
    if condition {
        Ok(())
    } else {
        Err(LauncherError::Validation(message.into()))
    }
}
pub fn hex(value: &str, len: usize) -> bool {
    value.len() == len
        && value
            .bytes()
            .all(|c| c.is_ascii_digit() || (b'a'..=b'f').contains(&c))
}
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct UpdateSource {
    pub schema_version: u32,
    pub manifest_url: String,
    pub public_key_hex: String,
}
impl UpdateSource {
    pub fn validate(&self) -> Result<()> {
        require(
            self.schema_version == 1,
            "Esquema de confiança não suportado",
        )?;
        require(
            hex(&self.public_key_hex, 64) && self.public_key_hex.bytes().any(|c| c != b'0'),
            "Chave pública Ed25519 deve ter 64 caracteres hexadecimais minúsculos",
        )?;
        let path = self
            .manifest_url
            .strip_prefix("https://raw.githubusercontent.com/")
            .ok_or_else(|| {
                LauncherError::Validation(
                    "Manifesto deve usar HTTPS em raw.githubusercontent.com".into(),
                )
            })?;
        let parts: Vec<_> = path.split('/').collect();
        require(
            parts.len() >= 4
                && path.len() <= 2048
                && parts.iter().all(|part| {
                    !part.is_empty()
                        && *part != "."
                        && *part != ".."
                        && part
                            .bytes()
                            .all(|c| c.is_ascii_alphanumeric() || b"._-".contains(&c))
                })
                && path.ends_with(".toml"),
            "URL do manifesto GitHub inválida",
        )
    }
}
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct Release {
    pub commit: String,
    pub sequence: u64,
    pub profile: String,
    pub setup_sha256: String,
    pub run_sha256: String,
    #[serde(default)]
    pub required_packages: Vec<String>,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Manifest {
    pub schema_version: u32,
    pub revision: u64,
    pub issued_at: u64,
    pub expires_at: u64,
    pub upstream: String,
    pub releases: Vec<Release>,
}
impl Manifest {
    pub fn parse(text: &str, now: Option<u64>) -> Result<Self> {
        require(text.len() <= MANIFEST_LIMIT, "Manifesto excede 128 KiB")?;
        let m: Self = toml::from_str(text)?;
        require(
            m.schema_version == 1 && m.revision > 0 && m.upstream == UPSTREAM_ORIGIN,
            "Esquema, revisão ou origem do manifesto inválidos",
        )?;
        require(
            m.expires_at > m.issued_at && m.expires_at - m.issued_at <= 31 * 86400,
            "Validade do manifesto deve ser de até 31 dias",
        )?;
        if let Some(now) = now {
            require(
                m.issued_at <= now.saturating_add(300) && m.expires_at > now,
                "Manifesto expirado ou emitido no futuro; confira o relógio",
            )?;
        }
        require(
            !m.releases.is_empty() && m.releases.len() <= 128,
            "Lista de versões inválida",
        )?;
        let mut commits = BTreeSet::new();
        let mut sequences = BTreeSet::new();
        for r in &m.releases {
            require(
                hex(&r.commit, 40)
                    && r.commit.bytes().any(|c| c != b'0')
                    && r.sequence > 0
                    && commits.insert(&r.commit)
                    && sequences.insert(r.sequence),
                "Commit ou sequência inválido/duplicado",
            )?;
            require(
                r.profile == PROFILE,
                "Versão requer um perfil ainda não suportado pelo launcher",
            )?;
            require(
                hex(&r.setup_sha256, 64) && hex(&r.run_sha256, 64),
                "Hashes de scripts inválidos",
            )?;
            require(
                r.required_packages.len() <= 256
                    && r.required_packages.iter().all(|name| {
                        crate::services::dnf::approved_packages().contains(&name.as_str())
                    }),
                "Manifesto pede pacote fora do perfil local autorizado",
            )?;
        }
        Ok(m)
    }
    pub fn latest(&self) -> &Release {
        self.releases
            .iter()
            .max_by_key(|r| r.sequence)
            .expect("validated manifest")
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{core::versions::VersionState, test_support as fixture};
    #[test]
    fn policy_rejects_unknown_commands_packages_profiles_and_origins() {
        let valid = fixture::manifest(1, 1);
        Manifest::parse(&valid, Some(1500)).unwrap();
        for invalid in [
            valid.replace("fedora45-v1", "remote-shell"),
            valid.replace("lobomfz/VIctory-xmem", "evil/repo"),
            valid.replace("[\"git\"]", "[\"--allowerasing\"]"),
            valid.replace("[\"git\"]", "[\"chatgpt\"]"),
            format!("command = 'rm -rf /'\n{valid}"),
            valid.replace(&"a".repeat(40), "../escape"),
        ] {
            assert!(Manifest::parse(&invalid, Some(1500)).is_err());
        }
        let mut source = UpdateSource {
            schema_version: 1,
            manifest_url: "https://raw.githubusercontent.com/example/launcher/main/manifest.toml"
                .into(),
            public_key_hex: "a".repeat(64),
        };
        source.validate().unwrap();
        for url in [
            "http://raw.githubusercontent.com/u/r/main/manifest.toml",
            "https://evil.example/u/r/main/manifest.toml",
            "https://raw.githubusercontent.com/u/r/../manifest.toml",
            "https://raw.githubusercontent.com/u/r/main/manifest.toml?token=secret",
        ] {
            source.manifest_url = url.into();
            assert!(source.validate().is_err());
        }
    }
    #[test]
    fn expiration_replay_and_equivocation_do_not_replace_accepted_state() {
        let text = fixture::manifest(2, 2);
        assert!(Manifest::parse(&text, Some(2000)).is_err());
        assert!(Manifest::parse(&text, Some(699)).is_err());
        Manifest::parse(&text, None).unwrap(); // installed approval remains usable offline
        let mut state = VersionState::initial();
        state
            .accept(&fixture::parsed(2, 2), &"a".repeat(64))
            .unwrap();
        assert!(
            state
                .accept(&fixture::parsed(1, 2), &"b".repeat(64))
                .is_err()
        );
        assert!(
            state
                .accept(&fixture::parsed(2, 2), &"b".repeat(64))
                .is_err()
        );
        assert!(
            state
                .accept(&fixture::parsed(3, 1), &"b".repeat(64))
                .is_err()
        );
        let changed = fixture::manifest(3, 2).replace(&"a".repeat(40), &"d".repeat(40));
        assert!(
            state
                .accept(
                    &Manifest::parse(&changed, Some(1500)).unwrap(),
                    &"c".repeat(64)
                )
                .is_err()
        );
        assert_eq!(state.highest_revision, 2);
        assert_eq!(state.highest_sequence, 2);
    }
}
