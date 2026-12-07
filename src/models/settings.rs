use crate::error::{LauncherError, Result};
#[derive(Debug, Clone)]
pub struct Setting {
    pub key: String,
    pub label: String,
    pub choices: Vec<String>,
}
pub fn catalog() -> &'static [Setting] {
    static CATALOG: std::sync::OnceLock<Vec<Setting>> = std::sync::OnceLock::new();
    CATALOG.get_or_init(build_catalog).as_slice()
}
fn build_catalog() -> Vec<Setting> {
    let mut out = Vec::new();
    let mut label = String::new();
    let mut choices = Vec::new();
    let mut experimental = false;
    for line in include_str!("../../config/xmem/run.conf.default").lines() {
        if let Some(s) = line.strip_prefix("# label: ") {
            label = s.into();
        }
        if let Some(s) = line.strip_prefix("# choices: ") {
            choices = s.split('|').map(str::to_owned).collect();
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
pub fn validate(key: &str, value: &str) -> Result<()> {
    if catalog()
        .iter()
        .any(|s| s.key == key && (value.is_empty() || s.choices.iter().any(|v| v == value)))
    {
        Ok(())
    } else {
        Err(LauncherError::Validation(format!(
            "Opção não suportada: {key}={value}"
        )))
    }
}
