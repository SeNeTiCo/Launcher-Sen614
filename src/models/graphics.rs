use serde::{Deserialize, Serialize};
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum FrameGeneration {
    Off,
    Standard,
    #[default]
    MachineLearning,
}
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct GraphicsSettings {
    pub frame_generation: FrameGeneration,
    pub preset: QualityPreset,
    pub overrides: std::collections::BTreeMap<String, String>,
}
impl Default for GraphicsSettings {
    fn default() -> Self {
        Self {
            frame_generation: FrameGeneration::MachineLearning,
            preset: QualityPreset::Minimum,
            overrides: Default::default(),
        }
    }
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
        write!(
            f,
            "{}",
            match self {
                Self::Minimum => "Mínimo",
                Self::Medium => "Médio",
                Self::High => "Alto",
            }
        )
    }
}
impl GraphicsSettings {
    pub fn validate(&self) -> crate::error::Result<()> {
        for (k, v) in &self.overrides {
            super::settings::validate(k, v)?;
        }
        if self.effective("CONSOLE") == "series-s"
            && (self.frame_generation != FrameGeneration::Off
                || !matches!(
                    self.effective("VICTORY_OUTPUT").as_str(),
                    "" | "1280x720" | "1664x936" | "1920x1080"
                )
                || !self.effective("VICTORY_FSR_4K").is_empty())
        {
            return Err(crate::error::LauncherError::Validation("Series S requer geração de quadros desligada, FSR 4 desativado e saída de até 1920x1080".into()));
        }
        Ok(())
    }
    pub(crate) fn operational_arguments(&self) -> impl Iterator<Item = String> + '_ {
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
            QualityPreset::Minimum => ("potato", include_str!("../../config/xmem/minimum.conf")),
            QualityPreset::Medium => ("medium", include_str!("../../config/xmem/medium.conf")),
            QualityPreset::High => ("high", include_str!("../../config/xmem/high.conf")),
        };
        let mut values = std::collections::BTreeMap::from([
            ("CONSOLE".to_owned(), "series-x".to_owned()),
            ("VICTORY_PRESET".into(), name.into()),
            ("VICTORY_OUTPUT".into(), "1920x1080".into()),
            ("VICTORY_FRAME_INTERVAL_MS".into(), "0".into()),
        ]);
        for line in data.lines().filter(|s| !s.starts_with('#')) {
            if let Some((k, v)) = line.split_once('=') {
                values.insert(k.into(), v.into());
            }
        }
        for (k, v) in &self.overrides {
            values.insert(k.clone(), v.clone());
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
            .map(|(k, v)| format!("{k}={v}"))
            .collect()
    }
    pub fn effective(&self, key: &str) -> String {
        self.arguments()
            .iter()
            .find_map(|s| {
                s.split_once('=')
                    .filter(|(k, _)| *k == key)
                    .map(|(_, v)| v.to_owned())
            })
            .unwrap_or_default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn presets_and_overrides_reach_command_arguments() {
        let mut g = GraphicsSettings::default();
        for (p, v) in [
            (QualityPreset::Minimum, "VICTORY_LOD_SCALE=0.05"),
            (QualityPreset::Medium, "VICTORY_LOD_SCALE=0.35"),
            (QualityPreset::High, "VICTORY_LOD_SCALE=0.5"),
        ] {
            g.preset = p;
            g.validate().unwrap();
            assert!(g.arguments().contains(&v.to_owned()));
        }
        g.overrides
            .insert("VICTORY_LOW_SHADOWS".into(), "512".into());
        assert!(g.arguments().contains(&"VICTORY_LOW_SHADOWS=512".into()));
        g.overrides.insert("VICTORY_OUTPUT".into(), "$(bad)".into());
        assert!(g.validate().is_err());
    }
    #[test]
    fn series_s_incompatible_parameters_are_rejected() {
        let mut g = GraphicsSettings::default();
        g.overrides.insert("CONSOLE".into(), "series-s".into());
        assert!(g.validate().is_err());
        g.frame_generation = FrameGeneration::Off;
        g.overrides.insert("VICTORY_FSR_4K".into(), String::new());
        assert!(g.validate().is_ok());
    }
}
