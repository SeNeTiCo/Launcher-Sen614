use serde::Deserialize;

use sen614_core::error::{LauncherError, Result};

#[derive(Debug, Clone, Deserialize)]
pub struct ProtonSpec {
    pub name: String,
    pub version: String,
    pub url: String,
    pub sha512: String,
    pub archive: String,
}

#[derive(Debug, Deserialize)]
struct ToolsFile {
    proton: ProtonSpec,
}

pub fn proton() -> Result<ProtonSpec> {
    let file: ToolsFile = toml::from_str(include_str!("../config/tools.toml"))?;
    validate_proton(&file.proton)?;
    Ok(file.proton)
}

fn validate_proton(spec: &ProtonSpec) -> Result<()> {
    if spec.name.is_empty()
        || spec.name.starts_with('/')
        || spec.name.contains('/')
        || spec.name.contains("..")
        || spec
            .name
            .chars()
            .any(|c| c.is_control() || c.is_whitespace())
    {
        return Err(LauncherError::Validation(
            "Nome de artefato do Fusion inválido".into(),
        ));
    }
    if spec.version.is_empty() || !spec.url.starts_with("https://") {
        return Err(LauncherError::Validation(
            "URL do artefato do Fusion precisa usar HTTPS".into(),
        ));
    }
    if spec
        .url
        .chars()
        .any(|c| c.is_control() || c.is_whitespace())
        || spec.url.contains('@')
    {
        return Err(LauncherError::Validation(
            "URL do artefato do Fusion inválida".into(),
        ));
    }
    if spec.sha512.len() != 128 || !spec.sha512.bytes().all(|c| c.is_ascii_hexdigit()) {
        return Err(LauncherError::Validation(
            "Hash SHA-512 do artefato do Fusion inválido".into(),
        ));
    }
    if spec.archive != "tar.gz" {
        return Err(LauncherError::Validation(
            "Formato de artefato do Fusion não suportado".into(),
        ));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn embedded_fusion_tools_are_pinned_and_valid() {
        let proton = proton().unwrap();
        assert_eq!(proton.name, "GE-Proton11-16-x86_64");
        assert_eq!(proton.version, "GE-Proton11-16");
        assert_eq!(proton.sha512.len(), 128);
        assert!(
            proton
                .url
                .starts_with("https://github.com/GloriousEggroll/")
        );
    }

    #[test]
    fn invalid_fusion_tool_specs_are_rejected() {
        let valid = proton().unwrap();
        let mut bad = valid.clone();
        bad.url = "http://example.invalid/tool.tar.gz".into();
        assert!(validate_proton(&bad).is_err());
        let mut bad = valid.clone();
        bad.sha512 = "abc".into();
        assert!(validate_proton(&bad).is_err());
        let mut bad = valid;
        bad.name = "../evil".into();
        assert!(validate_proton(&bad).is_err());
    }
}
