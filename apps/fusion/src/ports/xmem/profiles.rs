use std::{
    collections::{BTreeMap, BTreeSet},
    path::Path,
    sync::OnceLock,
};

use sen614_core::{
    error::{LauncherError, Result},
    services::{processes, storage},
};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone)]
pub struct Setting {
    pub key: String,
    pub label: String,
    pub choices: Vec<String>,
}

pub fn catalog() -> &'static [Setting] {
    static CATALOG: OnceLock<Vec<Setting>> = OnceLock::new();
    CATALOG.get_or_init(build_catalog).as_slice()
}

fn build_catalog() -> Vec<Setting> {
    let mut out = Vec::new();
    let mut label = String::new();
    let mut choices = Vec::new();
    let mut experimental = false;
    for line in include_str!("config/run.conf.default").lines() {
        if let Some(value) = line.strip_prefix("# label: ") {
            label = value.into();
        }
        if let Some(value) = line.strip_prefix("# choices: ") {
            choices = value.split('|').map(str::to_owned).collect();
        }
        if line.to_ascii_lowercase().contains("experimental") {
            experimental = true;
        }
        if !line.starts_with('#')
            && let Some((key, _)) = line.split_once('=')
        {
            if !experimental && key != "VICTORY_PRESET" && key != "VICTORY_FIDELITYFX_FRAMEGEN" {
                let options = match key {
                    "CONSOLE" => vec!["series-x".into(), "series-s".into()],
                    "VICTORY_WARM_JOBS" => (1..=64).map(|n| n.to_string()).collect(),
                    _ => {
                        if choices.is_empty() {
                            vec!["0".into(), "1".into()]
                        } else {
                            choices.clone()
                        }
                    }
                };
                let translated = match key {
                    "CONSOLE" => "Console",
                    "VICTORY_OUTPUT" => "Resolução de saída",
                    "VICTORY_FSR_4K" => "Qualidade do FSR",
                    "VICTORY_BVH_BUILDER" => "Ray tracing",
                    "VICTORY_LOD_SCALE" => "Distância de detalhes",
                    "VICTORY_LOW_SHADOWS" => "Resolução das sombras",
                    "VICTORY_VOLUMETRIC_QUALITY" => "Qualidade volumétrica",
                    "VICTORY_TREE_QUALITY" => "Qualidade das árvores",
                    "VICTORY_FRAME_INTERVAL_MS" => "Intervalo entre quadros (ms)",
                    "KEEP_FREE" => "RAM reservada ao sistema (MiB)",
                    _ => &label,
                };
                out.push(Setting {
                    key: key.into(),
                    label: translated.into(),
                    choices: options,
                });
            }
            label.clear();
            choices.clear();
            experimental = false;
        }
    }
    out
}

pub fn validate_setting(key: &str, value: &str) -> Result<()> {
    if catalog().iter().any(|setting| {
        setting.key == key && (value.is_empty() || setting.choices.iter().any(|v| v == value))
    }) {
        Ok(())
    } else {
        Err(LauncherError::Validation(format!(
            "Opção não suportada: {key}={value}"
        )))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum FrameGeneration {
    Off,
    Standard,
    #[default]
    MachineLearning,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum QualityPreset {
    #[default]
    Minimum,
    Medium,
    High,
}

impl std::fmt::Display for QualityPreset {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Self::Minimum => "Mínimo",
            Self::Medium => "Médio",
            Self::High => "Alto",
        })
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct GraphicsSettings {
    pub frame_generation: FrameGeneration,
    pub preset: QualityPreset,
    pub overrides: BTreeMap<String, String>,
}

impl Default for GraphicsSettings {
    fn default() -> Self {
        Self {
            frame_generation: FrameGeneration::MachineLearning,
            preset: QualityPreset::Minimum,
            overrides: BTreeMap::new(),
        }
    }
}

impl GraphicsSettings {
    pub fn validate(&self) -> Result<()> {
        for (key, value) in &self.overrides {
            validate_setting(key, value)?;
        }
        if self.effective("CONSOLE") == "series-s"
            && (self.frame_generation != FrameGeneration::Off
                || !matches!(
                    self.effective("VICTORY_OUTPUT").as_str(),
                    "" | "1280x720" | "1664x936" | "1920x1080"
                )
                || !self.effective("VICTORY_FSR_4K").is_empty())
        {
            return Err(LauncherError::Validation(
                "Series S requer geração de quadros desligada, FSR 4 desativado e saída de até 1920x1080".into(),
            ));
        }
        Ok(())
    }

    pub fn operational_arguments(&self) -> impl Iterator<Item = String> + '_ {
        ["VICTORY_LOG", "KEEP_FREE", "VICTORY_WARM_JOBS"]
            .into_iter()
            .filter_map(|key| {
                self.overrides
                    .get(key)
                    .map(|value| format!("{key}={value}"))
            })
    }

    pub fn arguments(&self) -> Vec<String> {
        let (name, data) = match self.preset {
            QualityPreset::Minimum => ("potato", include_str!("config/minimum.conf")),
            QualityPreset::Medium => ("medium", include_str!("config/medium.conf")),
            QualityPreset::High => ("high", include_str!("config/high.conf")),
        };
        let mut values = BTreeMap::from([
            ("CONSOLE".to_owned(), "series-x".to_owned()),
            ("VICTORY_PRESET".into(), name.into()),
            ("VICTORY_OUTPUT".into(), "1920x1080".into()),
            ("VICTORY_FRAME_INTERVAL_MS".into(), "0".into()),
        ]);
        for line in data.lines().filter(|line| !line.starts_with('#')) {
            if let Some((key, value)) = line.split_once('=') {
                values.insert(key.into(), value.into());
            }
        }
        for (key, value) in &self.overrides {
            values.insert(key.clone(), value.clone());
        }
        values.insert(
            "VICTORY_FIDELITYFX_FRAMEGEN".into(),
            match self.frame_generation {
                FrameGeneration::Off => "0",
                FrameGeneration::Standard => "1",
                FrameGeneration::MachineLearning => "4",
            }
            .into(),
        );
        values
            .into_iter()
            .map(|(key, value)| format!("{key}={value}"))
            .collect()
    }

    pub fn effective(&self, key: &str) -> String {
        self.arguments()
            .iter()
            .find_map(|item| {
                item.split_once('=')
                    .filter(|(entry_key, _)| *entry_key == key)
                    .map(|(_, value)| value.to_owned())
            })
            .unwrap_or_default()
    }
}

struct ProfileLock(std::fs::File);

impl Drop for ProfileLock {
    fn drop(&mut self) {
        let _ = self.0.unlock();
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Profile {
    pub id: u64,
    pub name: String,
    pub owner_port: String,
    pub graphics: GraphicsSettings,
}

impl PartialEq for Profile {
    fn eq(&self, other: &Self) -> bool {
        self.id == other.id
    }
}

impl Eq for Profile {}

#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Library {
    #[serde(default)]
    pub profiles: Vec<Profile>,
    #[serde(default)]
    pub next_id: u64,
}

const MAX_LIBRARY_BYTES: usize = 262144;

impl Library {
    pub fn load(root: &Path) -> Result<Self> {
        let path = root.join("profiles.toml");
        let text = match std::fs::read_to_string(&path) {
            Ok(text) => text,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
                return Ok(Self::default());
            }
            Err(error) => return Err(LauncherError::io(&path, error)),
        };
        if text.len() > MAX_LIBRARY_BYTES {
            return Err(LauncherError::Validation(
                "Biblioteca de perfis muito grande".into(),
            ));
        }
        let library: Self = toml::from_str(&text)?;
        if library.profiles.len() > 128 {
            return Err(LauncherError::Validation(
                "Limite de perfis excedido".into(),
            ));
        }
        let mut ids = BTreeSet::new();
        for profile in &library.profiles {
            profile.graphics.validate()?;
            if !ids.insert(profile.id) || profile.id >= library.next_id {
                return Err(LauncherError::Validation(
                    "Índice de perfis inválido".into(),
                ));
            }
        }
        Ok(library)
    }

    pub fn create(&mut self, port: &str, name: &str, graphics: GraphicsSettings) -> Result<u64> {
        graphics.validate()?;
        let name = name.trim();
        if name.is_empty()
            || name.chars().count() > 60
            || name.chars().any(char::is_control)
            || self.profiles.len() >= 128
        {
            return Err(LauncherError::Validation(
                "Nome de perfil inválido ou limite atingido".into(),
            ));
        }
        let id = self.next_id;
        self.next_id = self
            .next_id
            .checked_add(1)
            .ok_or_else(|| LauncherError::Validation("Limite de identificadores".into()))?;
        self.profiles.push(Profile {
            id,
            name: name.into(),
            owner_port: port.into(),
            graphics,
        });
        Ok(id)
    }

    pub fn transaction(root: &Path, edit: impl FnOnce(&mut Self) -> Result<()>) -> Result<Self> {
        let _lock = ProfileLock(processes::exclusive_lock(&root.join("profiles.lock"))?);
        let mut library = Self::load(root)?;
        edit(&mut library)?;
        let text = toml::to_string_pretty(&library)?;
        if text.len() > MAX_LIBRARY_BYTES {
            return Err(LauncherError::Validation("Biblioteca muito grande".into()));
        }
        storage::write_text(&root.join("profiles.toml"), &text)?;
        Ok(library)
    }

    pub fn rename(&mut self, port: &str, id: u64, name: &str) -> Result<()> {
        let name = name.trim();
        if name.is_empty() || name.chars().count() > 60 || name.chars().any(char::is_control) {
            return Err(LauncherError::Validation("Nome de perfil inválido".into()));
        }
        self.owned(port, id)?.name = name.into();
        Ok(())
    }

    pub fn replace(&mut self, port: &str, id: u64, graphics: GraphicsSettings) -> Result<()> {
        graphics.validate()?;
        self.owned(port, id)?.graphics = graphics;
        Ok(())
    }

    fn owned(&mut self, port: &str, id: u64) -> Result<&mut Profile> {
        let profile = self
            .profiles
            .iter_mut()
            .find(|profile| profile.id == id)
            .ok_or_else(|| LauncherError::Validation("Perfil não encontrado".into()))?;
        if profile.owner_port != port {
            return Err(LauncherError::Validation(
                "Este perfil só pode ser modificado no port de origem".into(),
            ));
        }
        Ok(profile)
    }

    pub fn delete(&mut self, port: &str, id: u64) -> Result<()> {
        self.owned(port, id)?;
        self.profiles.retain(|profile| profile.id != id);
        Ok(())
    }

    pub fn save(&self, root: &Path) -> Result<()> {
        let _lock = ProfileLock(processes::exclusive_lock(&root.join("profiles.lock"))?);
        let text = toml::to_string_pretty(self)?;
        if text.len() > MAX_LIBRARY_BYTES {
            return Err(LauncherError::Validation(
                "Biblioteca de perfis muito grande".into(),
            ));
        }
        storage::write_text(&root.join("profiles.toml"), &text)
    }

    pub fn compatible_arguments(&self, id: u64, allowed: &[&str]) -> Result<Vec<String>> {
        let profile = self
            .profiles
            .iter()
            .find(|profile| profile.id == id)
            .ok_or_else(|| LauncherError::Validation("Perfil não encontrado".into()))?;
        let args: Vec<_> = profile
            .graphics
            .arguments()
            .into_iter()
            .filter(|arg| {
                arg.split_once('=')
                    .is_some_and(|(key, _)| allowed.contains(&key))
            })
            .collect();
        if args.is_empty() {
            return Err(LauncherError::Validation(
                "Perfil sem opções compatíveis com este port".into(),
            ));
        }
        Ok(args)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temporary(name: &str) -> std::path::PathBuf {
        let path = std::env::temp_dir().join(format!(
            "sen614-xmem-profiles-{}-{name}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&path);
        std::fs::create_dir_all(&path).unwrap();
        path
    }

    #[test]
    fn presets_and_overrides_reach_command_arguments() {
        let mut graphics = GraphicsSettings::default();
        for (preset, expected) in [
            (QualityPreset::Minimum, "VICTORY_LOD_SCALE=0.05"),
            (QualityPreset::Medium, "VICTORY_LOD_SCALE=0.35"),
            (QualityPreset::High, "VICTORY_LOD_SCALE=0.5"),
        ] {
            graphics.preset = preset;
            graphics.validate().unwrap();
            assert!(graphics.arguments().contains(&expected.to_string()));
        }
        graphics
            .overrides
            .insert("VICTORY_LOW_SHADOWS".into(), "512".into());
        assert!(
            graphics
                .arguments()
                .contains(&"VICTORY_LOW_SHADOWS=512".into())
        );
        graphics
            .overrides
            .insert("VICTORY_OUTPUT".into(), "$(bad)".into());
        assert!(graphics.validate().is_err());
    }

    #[test]
    fn profiles_keep_owner_and_roundtrip() {
        let root = temporary("roundtrip");
        let library = Library::transaction(&root, |library| {
            library.create("xmem", "Original", GraphicsSettings::default())?;
            Ok(())
        })
        .unwrap();
        let id = library.profiles[0].id;
        assert!(
            Library::transaction(&root, |library| library.replace(
                "other",
                id,
                GraphicsSettings::default()
            ))
            .is_err()
        );
        Library::transaction(&root, |library| library.rename("xmem", id, "Renomeado")).unwrap();
        let loaded = Library::load(&root).unwrap();
        assert_eq!(loaded.profiles[0].name, "Renomeado");
        assert_eq!(
            loaded
                .compatible_arguments(id, &["VICTORY_OUTPUT"])
                .unwrap(),
            vec!["VICTORY_OUTPUT=1920x1080"]
        );
        std::fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn series_s_rules_are_enforced() {
        let mut graphics = GraphicsSettings::default();
        graphics
            .overrides
            .insert("CONSOLE".into(), "series-s".into());
        assert!(graphics.validate().is_err());
        graphics.frame_generation = FrameGeneration::Off;
        graphics
            .overrides
            .insert("VICTORY_FSR_4K".into(), String::new());
        assert!(graphics.validate().is_ok());
    }
}
