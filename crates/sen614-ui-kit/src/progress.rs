use std::f32::consts::FRAC_PI_2;

use iced::{
    Alignment, Background, Border, Color, Element, Gradient, Length, Radians, Theme,
    gradient::Linear,
    widget::{Space, column, container, progress_bar, row, text},
};

use crate::theme;

pub const VIOLET_DEEP: Color = Color::from_rgb(0.427, 0.157, 0.851);
pub const VIOLET_BRIGHT: Color = Color::from_rgb(0.545, 0.361, 0.965);
pub const VIOLET_GLOW: Color = Color::from_rgb(0.753, 0.518, 0.988);
pub const VIOLET_TEXT: Color = Color::from_rgb(0.812, 0.675, 1.000);
pub const VIOLET_TRACK: Color = Color::from_rgb(0.110, 0.092, 0.175);
pub const VIOLET_BORDER: Color = Color::from_rgb(0.285, 0.210, 0.455);
pub const ERROR_START: Color = Color::from_rgb(0.680, 0.210, 0.410);
pub const ERROR_END: Color = Color::from_rgb(0.880, 0.320, 0.520);

/// Tracks installation/operation progress and renders a styled violet bar.
#[derive(Debug, Clone, Default)]
pub struct InstallProgress {
    visible: bool,
    active: bool,
    failed: bool,
    value: f32,
    cap: f32,
    label: String,
}

impl InstallProgress {
    pub fn start(&mut self, label: impl Into<String>) {
        self.visible = true;
        self.active = true;
        self.failed = false;
        self.value = 0.06;
        self.cap = 0.18;
        self.label = label.into();
    }

    pub fn advance_from_line(&mut self, line: &str) {
        if !self.visible {
            self.visible = true;
        }
        self.active = true;
        self.failed = false;
        let trimmed = line.trim();
        if !trimmed.is_empty() {
            self.label = trimmed.chars().take(120).collect();
        }
        let (target, cap) = stage_bounds(trimmed);
        if target > self.value {
            self.value = target;
        } else {
            self.value = (self.value + 0.015).min(cap);
        }
        self.cap = self.cap.max(cap).min(0.96);
    }

    /// Gently advances the bar during long-running steps without reaching 100%
    /// before completion.
    pub fn tick(&mut self) {
        if self.active && self.value < self.cap {
            self.value = (self.value + 0.002).min(self.cap);
        }
    }

    pub fn finish(&mut self, ok: bool, label: impl Into<String>) {
        self.visible = true;
        self.active = false;
        self.failed = !ok;
        self.label = label.into();
        if ok {
            self.value = 1.0;
            self.cap = 1.0;
        } else {
            self.value = self.value.clamp(0.12, 0.95);
        }
    }

    pub fn pause_for_confirm(&mut self, label: impl Into<String>) {
        self.visible = true;
        self.active = false;
        self.failed = false;
        self.value = self.value.max(0.10);
        self.label = label.into();
    }

    pub fn reset(&mut self) {
        self.visible = false;
        self.active = false;
        self.failed = false;
        self.value = 0.0;
        self.cap = 0.0;
        self.label.clear();
    }

    pub fn is_visible(&self) -> bool {
        self.visible
    }

    pub fn value(&self) -> f32 {
        self.value
    }

    pub fn label(&self) -> &str {
        &self.label
    }

    pub fn view<'a, Message: 'a>(&self, display_label: String) -> Element<'a, Message> {
        let percent = (self.value.clamp(0.0, 1.0) * 100.0).round() as u32;
        let failed = self.failed;
        let percent_color = if failed { ERROR_END } else { VIOLET_TEXT };
        let bar = progress_bar(0.0..=1.0, self.value.clamp(0.0, 1.0))
            .length(Length::Fill)
            .girth(Length::Fixed(10.0))
            .style(move |_theme: &Theme| violet_bar_style(failed));

        let header = row![
            text(display_label).size(12).color(theme::TEXT_PRIMARY),
            Space::new().width(Length::Fill),
            text(format!("{percent}%")).size(12).color(percent_color),
        ]
        .spacing(8)
        .align_y(Alignment::Center);

        container(column![header, bar].spacing(7))
            .padding([10, 12])
            .width(Length::Fill)
            .style(progress_card_style)
            .into()
    }
}

fn progress_card_style(_theme: &Theme) -> container::Style {
    container::Style {
        background: Some(Background::Color(Color::from_rgb(0.088, 0.075, 0.138))),
        text_color: Some(theme::TEXT_PRIMARY),
        border: Border {
            color: VIOLET_BORDER,
            width: 1.0,
            radius: 10.0.into(),
        },
        ..Default::default()
    }
}

fn violet_bar_style(failed: bool) -> progress_bar::Style {
    let gradient = if failed {
        Linear::new(Radians(FRAC_PI_2))
            .add_stop(0.0, ERROR_START)
            .add_stop(1.0, ERROR_END)
    } else {
        Linear::new(Radians(FRAC_PI_2))
            .add_stop(0.0, VIOLET_DEEP)
            .add_stop(0.55, VIOLET_BRIGHT)
            .add_stop(1.0, VIOLET_GLOW)
    };
    progress_bar::Style {
        background: Background::Color(VIOLET_TRACK),
        bar: Background::Gradient(Gradient::Linear(gradient)),
        border: Border {
            color: VIOLET_BORDER,
            width: 1.0,
            radius: 999.0.into(),
        },
    }
}

fn stage_bounds(line: &str) -> (f32, f32) {
    let lower = line.to_ascii_lowercase();
    if lower.contains("verificando depend") || lower.contains("checking depend") {
        return (0.08, 0.16);
    }
    if lower.contains("instalando pacotes") || lower.contains("installing system packages") {
        return (0.16, 0.30);
    }
    if lower.contains("radicle") && lower.contains("identidade") {
        return (0.34, 0.42);
    }
    if lower.contains("iniciando o nó radicle") || lower.contains("aguardando o nó radicle") {
        return (0.42, 0.50);
    }
    if lower.contains("conectando ao seed") || lower.contains("sincronizando") {
        return (0.50, 0.62);
    }
    if lower.contains("fonte assinada") || lower.contains("repositório verificado") {
        return (0.62, 0.72);
    }
    if lower.contains("baixando pengvin") || lower.contains("downloading pengvin") {
        return (0.62, 0.74);
    }
    if lower.contains("instalador oficial do pengvin") {
        return (0.74, 0.95);
    }
    if lower.contains("ge-proton") || lower.contains("proton") {
        return (0.26, 0.40);
    }
    if lower.contains("snapshot do radv") || lower.contains("driver vulkan radv") {
        return (0.42, 0.54);
    }
    if lower.contains("commit aprovado") || lower.contains("novo commit") {
        return (0.40, 0.50);
    }
    if lower.contains("rust") || lower.contains("rustup") || lower.contains("radicle") {
        return (0.48, 0.58);
    }
    if lower.contains("preparando xmem: sdk") {
        return (0.58, 0.63);
    }
    if lower.contains("preparando xmem: dlls") {
        return (0.63, 0.68);
    }
    if lower.contains("preparando xmem: mesa") {
        return (0.68, 0.74);
    }
    if lower.contains("preparando xmem: vkd3d") {
        return (0.74, 0.79);
    }
    if lower.contains("preparando xmem: wine") {
        return (0.79, 0.84);
    }
    if lower.contains("preparando xmem: prefix") {
        return (0.84, 0.88);
    }
    if lower.contains("preparando xmem: victory") {
        return (0.88, 0.92);
    }
    if lower.contains("preparando xmem: fsr4") {
        return (0.92, 0.95);
    }
    if lower.contains("windows 11") {
        return (0.95, 0.98);
    }
    if lower.contains("baixando") || lower.contains("downloading") {
        return (0.35, 0.65);
    }
    if lower.contains("extraindo") || lower.contains("extracting") {
        return (0.68, 0.84);
    }
    if lower.contains("validando") || lower.contains("validating") {
        return (0.85, 0.95);
    }
    if lower.contains("validada") || lower.contains("instalado") || lower.contains("conclu") {
        return (0.96, 0.99);
    }
    (0.12, 0.92)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn progress_advances_monotonically_and_finishes_cleanly() {
        let mut progress = InstallProgress::default();
        assert!(!progress.is_visible());
        progress.start("Verificando dependências…");
        assert!(progress.is_visible());
        let initial = progress.value();

        progress.advance_from_line("Instalando pacotes do sistema: git");
        assert!(progress.value() > initial);
        let after_pkgs = progress.value();

        progress.advance_from_line("Baixando GE-Proton11-16 verificado");
        assert!(progress.value() >= after_pkgs);

        progress.tick();
        assert!(progress.value() <= 0.96);

        progress.finish(true, "Concluído");
        assert_eq!(progress.value(), 1.0);
    }

    #[test]
    fn failed_finish_preserves_partial_progress() {
        let mut progress = InstallProgress::default();
        progress.start("Instalando Xmem…");
        progress.advance_from_line("Obtendo commit aprovado do Xmem");
        progress.finish(false, "Erro");
        assert!(progress.value() >= 0.12 && progress.value() < 1.0);
    }
}
