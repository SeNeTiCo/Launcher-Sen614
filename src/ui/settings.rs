use super::*;
use crate::models::{graphics::QualityPreset, profiles::Library, settings::catalog};
use iced::{
    Alignment, Element, Length,
    widget::{
        Space, button, checkbox, column, container, pick_list, row, scrollable, text, text_input,
    },
};
impl App {
    pub(super) fn settings_update(&mut self, message: Message) {
        let result: Result<(), String> = (|| {
            match message {
                Message::SettingsSection(section) => self.settings_section = section,
                Message::OpenSettings => {
                    self.mangohud_available = crate::services::mangohud::available();
                    self.settings_section = SettingsSection::Essentials;
                    self.profiles = Library::load(std::path::Path::new(&self.root))
                        .map_err(|e| e.to_string())?;
                    self.selected_profile = self
                        .config
                        .active_profile_id
                        .and_then(|id| self.profiles.profiles.iter().find(|p| p.id == id).cloned());
                    if let Some(p) = &self.selected_profile {
                        self.profile_name = p.name.clone();
                    }
                    self.port_setup_open = false;
                    self.settings_open = true;
                }
                Message::CloseSettings => {
                    self.settings_open = false;
                    self.port_setup_open = false;
                }
                Message::ApplySettings => {
                    self.save()?;
                    self.status="Configurações salvas para VIctory-xmem. Aplicadas no próximo início do jogo.".into();
                }
                Message::MangoHudTotalFps(enabled) => {
                    self.config.mangohud_total_fps = enabled;
                    self.delete_armed = false;
                }
                Message::Preset(preset) => {
                    self.config.graphics.preset = preset;
                    self.config.graphics.overrides.clear();
                    self.config.graphics.frame_generation = FrameGeneration::Off;
                    self.delete_armed = false;
                }
                Message::Setting(key, value) => {
                    if key == "CONSOLE" && value == "series-s" {
                        self.config.graphics.frame_generation = FrameGeneration::Off;
                        self.config
                            .graphics
                            .overrides
                            .insert("VICTORY_FSR_4K".into(), String::new());
                        self.config
                            .graphics
                            .overrides
                            .insert("VICTORY_OUTPUT".into(), "1920x1080".into());
                    }
                    self.delete_armed = false;
                    if value == "Padrão do port" {
                        self.config.graphics.overrides.insert(key, String::new());
                    } else {
                        crate::models::settings::validate(&key, &value)
                            .map_err(|e| e.to_string())?;
                        self.config.graphics.overrides.insert(key, value);
                    }
                }
                Message::ProfileName(name) => {
                    self.profile_name = name;
                    self.delete_armed = false;
                }
                Message::SelectProfile(profile) => {
                    profile.graphics.validate().map_err(|e| e.to_string())?;
                    self.config.graphics = profile.graphics.clone();
                    self.profile_name = profile.name.clone();
                    self.config.active_profile_id = Some(profile.id);
                    self.selected_profile = Some(profile);
                    self.delete_armed = false;
                }
                Message::CreateProfile | Message::UpdateProfile | Message::DeleteProfile => {
                    if matches!(message, Message::DeleteProfile) && !self.delete_armed {
                        self.delete_armed = true;
                        self.status = "Clique em Confirmar exclusão para remover o perfil.".into();
                        return Ok(());
                    }
                    self.save()?;
                    let root = PathBuf::from(&self.root);
                    let graphics = self.config.graphics.clone();
                    let name = self.profile_name.clone();
                    let id = self.selected_profile.as_ref().map(|p| p.id);
                    let mut selected = id;
                    self.profiles = Library::transaction(&root, |library| {
                        match message {
                            Message::CreateProfile => {
                                selected = Some(library.create("xmem", &name, graphics)?)
                            }
                            Message::UpdateProfile => {
                                let id = id.ok_or_else(|| {
                                    crate::error::LauncherError::Validation(
                                        "Selecione um perfil".into(),
                                    )
                                })?;
                                library.replace("xmem", id, graphics)?;
                                library.rename("xmem", id, &name)?;
                            }
                            Message::DeleteProfile => {
                                library.delete(
                                    "xmem",
                                    id.ok_or_else(|| {
                                        crate::error::LauncherError::Validation(
                                            "Selecione um perfil".into(),
                                        )
                                    })?,
                                )?;
                                selected = None;
                            }
                            _ => {}
                        }
                        Ok(())
                    })
                    .map_err(|e| e.to_string())?;
                    self.selected_profile = selected
                        .and_then(|id| self.profiles.profiles.iter().find(|p| p.id == id).cloned());
                    self.config.active_profile_id = self.selected_profile.as_ref().map(|p| p.id);
                    self.save()?;
                    self.delete_armed = false;
                    self.status = "Biblioteca de perfis atualizada.".into();
                }
                _ => {}
            }
            Ok(())
        })();
        if let Err(error) = result {
            self.status = format!("Erro: {error}");
        }
    }

    pub(super) fn view_settings(&self) -> Element<'_, Message> {
        let header = row![
            column![
                self.localized_text("XMEM / CONFIGURAÇÕES")
                    .size(11)
                    .color(theme::ACCENT_PURPLE),
                self.localized_text("Do seu jeito").size(28),
                self.localized_text(
                    "Escolha um preset ou ajuste só o que precisa. Vale no próximo início do jogo."
                )
                .size(13)
                .color(theme::TEXT_MUTED)
            ]
            .spacing(7),
            Space::new().width(Length::Fill),
            button(self.localized_text("Voltar"))
                .on_press(Message::CloseSettings)
                .style(theme::secondary_button)
                .padding([10, 18])
        ]
        .align_y(Alignment::Center);
        let tab = |title: &'static str, section| {
            button(self.localized_text(title))
                .padding([10, 18])
                .style(theme::port_card(self.settings_section == section))
                .on_press(Message::SettingsSection(section))
        };
        let tabs = row![
            tab("Essenciais", SettingsSection::Essentials),
            tab("Avançado", SettingsSection::Advanced),
            tab("Meus perfis", SettingsSection::Profiles)
        ]
        .spacing(10);
        let content: Element<'_, Message> = match self.settings_section {
            SettingsSection::Essentials => self.view_essentials(),
            SettingsSection::Advanced => self.view_advanced(),
            SettingsSection::Profiles => self.view_profiles(),
        };
        let footer = row![
            self.localized_text(&self.status)
                .size(12)
                .color(theme::TEXT_MUTED)
                .width(Length::Fill),
            button(self.localized_text("Salvar ajustes"))
                .on_press(Message::ApplySettings)
                .padding([12, 22])
                .style(theme::play_button)
        ]
        .spacing(16)
        .align_y(Alignment::Center);
        container(
            column![
                header,
                tabs,
                scrollable(content).height(Length::Fill).width(Length::Fill),
                container(footer)
                    .padding(12)
                    .width(Length::Fill)
                    .style(theme::app_root)
            ]
            .spacing(18),
        )
        .padding(24)
        .width(Length::Fill)
        .height(Length::Fill)
        .style(theme::app_root)
        .into()
    }
    fn view_essentials(&self) -> Element<'_, Message> {
        let quick = |preset, title: &'static str, hint: &'static str| {
            button(
                column![
                    self.localized_text(title).size(17),
                    self.localized_text(hint).size(12).color(theme::TEXT_MUTED)
                ]
                .spacing(6),
            )
            .width(Length::Fill)
            .padding(16)
            .style(theme::port_card(self.config.graphics.preset == preset))
            .on_press(Message::Preset(preset))
        };
        let presets = container(
            column![
                self.localized_text("PRESET RÁPIDO").size(11).color(theme::ACCENT_PURPLE),
                row![
                    quick(QualityPreset::Minimum, "Mínimo", "Prioriza desempenho"),
                    quick(
                        QualityPreset::Medium,
                        "Médio",
                        "Equilibra detalhe e desempenho"
                    ),
                    quick(QualityPreset::High, "Alto", "Prioriza qualidade visual")
                ]
                .spacing(12),
                self.localized_text(if self.config.graphics.overrides.is_empty() && self.config.graphics.frame_generation==FrameGeneration::Off {
                    "Trocar o preset redefine os ajustes manuais e desliga a geração de quadros."
                } else {
                    "Personalizado: há ajustes manuais sobre o preset selecionado."
                })
                .size(12)
                .color(theme::TEXT_MUTED)
            ]
            .spacing(12),
        )
        .padding(18)
        .width(Length::Fill)
        .clip(true)
        .style(theme::card);
        let image = container(
            column![
                section_title(self.config.language, "IMAGEM"),
                self.simple_option(
                    "CONSOLE",
                    "Perfil do console",
                    "Series X oferece mais detalhe; Series S usa menos memória."
                ),
                self.simple_option(
                    "VICTORY_OUTPUT",
                    "Resolução",
                    "Tamanho da imagem exibida na tela."
                ),
                self.simple_option(
                    "VICTORY_FULLSCREEN",
                    "Tela cheia sem bordas",
                    "Ocupa a tela sem a moldura da janela."
                ),
                self.simple_option(
                    "VICTORY_FSR_4K",
                    "FSR 4",
                    "Reconstrução da imagem na resolução de saída."
                ),
                self.frame_option(),
                self.simple_option(
                    "VICTORY_BVH_BUILDER",
                    "Ray tracing",
                    "Desligar reduz o trabalho da GPU."
                )
            ]
            .spacing(20),
        )
        .padding(20)
        .width(Length::Fill)
        .clip(true)
        .style(theme::card);
        let performance = container(
            column![
                section_title(self.config.language, "EXECUÇÃO"),
                self.simple_option(
                    "VICTORY_SKIP_BINK",
                    "Vídeos de abertura",
                    "Escolha quais vídeos pular ao iniciar."
                ),
                self.simple_option(
                    "VICTORY_WARM",
                    "Preparar pipelines antes de abrir",
                    "Reaproveita o cache; a primeira preparação pode levar alguns minutos."
                ),
                self.simple_option(
                    "KEEP_FREE",
                    "RAM para o restante do PC",
                    "Memória reservada para o sistema e outros programas."
                ),
                self.simple_option("MUTE", "Sem som", "Desativa o áudio do jogo."),
                self.mangohud_option()
            ]
            .spacing(20),
        )
        .padding(20)
        .width(Length::Fill)
        .clip(true)
        .style(theme::card);
        column![presets, image, performance]
            .spacing(16)
            .width(Length::Fill)
            .into()
    }
    fn mangohud_option(&self) -> Element<'_, Message> {
        if !self.mangohud_available {
            return column![
                self.localized_text("FPS total verdadeiro + frame gen")
                    .size(14),
                self.localized_text("Instale o MangoHud")
                    .size(13)
                    .color(theme::TEXT_MUTED)
            ]
            .spacing(6)
            .into();
        }
        column![
            checkbox(self.config.mangohud_total_fps)
                .label(self.translate("FPS total verdadeiro + frame gen"))
                .on_toggle(Message::MangoHudTotalFps),
            self.localized_text(
                "Sempre no canto superior direito. O atalho segue a configuração do MangoHud."
            )
            .size(12)
            .color(theme::TEXT_MUTED)
        ]
        .spacing(6)
        .into()
    }
    fn simple_option(
        &self,
        key: &'static str,
        title: &'static str,
        description: &'static str,
    ) -> Element<'_, Message> {
        if key == "VICTORY_FSR_4K" && self.config.graphics.effective("CONSOLE") == "series-s" {
            return option_row(
                self.config.language,
                title,
                "Disponível no perfil Series X.",
                self.localized_text("Indisponível no Series S")
                    .size(13)
                    .color(theme::TEXT_MUTED)
                    .width(240)
                    .into(),
            );
        }
        let item = catalog()
            .iter()
            .find(|s| s.key == key)
            .expect("essential option belongs to the approved catalog");
        let mut choices = vec![Choice::new(self.config.language, key, "")];
        choices.extend(
            item.choices
                .iter()
                .filter(|v| {
                    key != "VICTORY_OUTPUT"
                        || self.config.graphics.effective("CONSOLE") != "series-s"
                        || matches!(v.as_str(), "1280x720" | "1664x936" | "1920x1080")
                })
                .map(|v| Choice::new(self.config.language, key, v)),
        );
        let selected = Choice::new(
            self.config.language,
            key,
            &self.config.graphics.effective(key),
        );
        option_row(
            self.config.language,
            title,
            description,
            pick_list(choices, Some(selected), move |choice| {
                Message::Setting(
                    key.into(),
                    if choice.value.is_empty() {
                        "Padrão do port".into()
                    } else {
                        choice.value
                    },
                )
            })
            .width(240)
            .into(),
        )
    }
    fn frame_option(&self) -> Element<'_, Message> {
        if self.config.graphics.effective("CONSOLE") == "series-s" {
            return option_row(
                self.config.language,
                "Geração de quadros",
                "Disponível no perfil Series X.",
                self.localized_text("Desligado no Series S")
                    .size(13)
                    .color(theme::TEXT_MUTED)
                    .width(240)
                    .into(),
            );
        }
        let choices = vec![
            Choice {
                value: "0".into(),
                label: self.translate("Desligado"),
            },
            Choice {
                value: "1".into(),
                label: self.translate("Padrão (FSR 3)"),
            },
            Choice {
                value: "4".into(),
                label: self.translate("ML (hardware compatível)"),
            },
        ];
        let value = match self.config.graphics.frame_generation {
            FrameGeneration::Off => "0",
            FrameGeneration::Standard => "1",
            FrameGeneration::MachineLearning => "4",
        };
        let selected = choices.iter().find(|c| c.value == value).cloned();
        option_row(
            self.config.language,
            "Geração de quadros",
            "Quadros adicionais; ML depende do hardware e do runtime.",
            pick_list(choices, selected, |c| {
                Message::Frame(match c.value.as_str() {
                    "1" => FrameGeneration::Standard,
                    "4" => FrameGeneration::MachineLearning,
                    _ => FrameGeneration::Off,
                })
            })
            .width(240)
            .into(),
        )
    }
    fn view_advanced(&self) -> Element<'_, Message> {
        let mut controls = column![
            self.localized_text("Ajustes detalhados").size(20),
            self.localized_text(
                "Opções adicionais do port. Os ajustes essenciais ficam na primeira aba."
            )
            .size(13)
            .color(theme::TEXT_MUTED)
        ]
        .spacing(18);
        for item in catalog()
            .iter()
            .filter(|s| !ESSENTIAL_KEYS.contains(&s.key.as_str()))
        {
            let mut choices = vec![Choice::new(self.config.language, &item.key, "")];
            choices.extend(
                item.choices
                    .iter()
                    .map(|v| Choice::new(self.config.language, &item.key, v)),
            );
            let current = Choice::new(
                self.config.language,
                &item.key,
                &self.config.graphics.effective(&item.key),
            );
            let key = item.key.clone();
            controls = controls.push(
                row![
                    column![
                        self.localized_text(item.label.as_str()).size(14),
                        self.localized_text(item.key.as_str())
                            .size(10)
                            .color(theme::TEXT_MUTED)
                    ]
                    .spacing(4)
                    .width(Length::Fill),
                    pick_list(choices, Some(current), move |c| Message::Setting(
                        key.clone(),
                        if c.value.is_empty() {
                            "Padrão do port".into()
                        } else {
                            c.value
                        }
                    ))
                    .width(240)
                ]
                .spacing(18)
                .align_y(Alignment::Center),
            );
        }
        container(controls)
            .padding(20)
            .width(Length::Fill)
            .clip(true)
            .style(theme::card)
            .into()
    }
    fn view_profiles(&self) -> Element<'_, Message> {
        let own = self
            .selected_profile
            .as_ref()
            .is_some_and(|p| p.owner_port == "xmem");
        let mut update = button(self.localized_text("Atualizar"))
            .style(theme::purple_button)
            .padding([10, 16]);
        let mut delete = button(self.localized_text(if self.delete_armed {
            "Confirmar exclusão"
        } else {
            "Excluir"
        }))
        .style(theme::danger_button)
        .padding([10, 16]);
        if own {
            update = update.on_press(Message::UpdateProfile);
            delete = delete.on_press(Message::DeleteProfile);
        }
        let origin = self
            .selected_profile
            .as_ref()
            .map(|p| {
                format!(
                    "Criado em {}{}",
                    p.owner_port,
                    if own { "" } else { " · somente leitura aqui" }
                )
            })
            .unwrap_or_else(|| "Nenhum perfil selecionado".into());
        container(column![self.localized_text("Meus perfis").size(20),self.localized_text("Reutilize seus ajustes. Só o port de origem pode editar ou excluir o perfil salvo.").size(13).color(theme::TEXT_MUTED),pick_list(self.profiles.profiles.clone(),self.selected_profile.clone(),Message::SelectProfile).placeholder(self.translate("Selecionar perfil")).width(Length::Fill),self.localized_text(origin).size(12).color(theme::TEXT_MUTED),text_input(&self.translate("Nome do perfil"),&self.profile_name).on_input(Message::ProfileName).padding(12),row![button(self.localized_text("Salvar como novo")).on_press(Message::CreateProfile).style(theme::purple_button).padding([10,16]),update,delete].spacing(12)].spacing(18)).padding(20).width(Length::Fill).clip(true).style(theme::card).into()
    }
}
const ESSENTIAL_KEYS: &[&str] = &[
    "CONSOLE",
    "VICTORY_OUTPUT",
    "VICTORY_FULLSCREEN",
    "VICTORY_FSR_4K",
    "VICTORY_BVH_BUILDER",
    "VICTORY_SKIP_BINK",
    "VICTORY_WARM",
    "KEEP_FREE",
    "MUTE",
];
#[derive(Debug, Clone, PartialEq, Eq)]
struct Choice {
    value: String,
    label: String,
}
impl std::fmt::Display for Choice {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.label)
    }
}
impl Choice {
    fn new(language: crate::i18n::Language, key: &str, value: &str) -> Self {
        let label = match (key, value) {
            (_, "") => "Automático".into(),
            ("CONSOLE", "series-x") => "Series X".into(),
            ("CONSOLE", "series-s") => "Series S".into(),
            ("VICTORY_OUTPUT", "1280x720") => "720p".into(),
            ("VICTORY_OUTPUT", "1664x936") => "936p".into(),
            ("VICTORY_OUTPUT", "1920x1080") => "1080p".into(),
            ("VICTORY_OUTPUT", "2560x1440") => "1440p".into(),
            ("VICTORY_OUTPUT", "3840x2160") => "4K".into(),
            ("VICTORY_FSR_4K", "quality") => "Qualidade".into(),
            ("VICTORY_FSR_4K", "balanced") => "Equilibrado".into(),
            ("VICTORY_FSR_4K", "performance") => "Desempenho".into(),
            ("VICTORY_SKIP_BINK", "1") => "Pular introduções".into(),
            ("VICTORY_SKIP_BINK", "all") => "Pular todos".into(),
            ("KEEP_FREE", v) => v
                .parse::<u32>()
                .map(|n| format!("{} GB", n / 1024))
                .unwrap_or_else(|_| v.into()),
            (_, "0") if is_toggle(key) => "Desligado".into(),
            (_, "1") if is_toggle(key) => "Ligado".into(),
            _ => value.into(),
        };
        Self {
            value: value.into(),
            label: language.translate(&label),
        }
    }
}
fn is_toggle(key: &str) -> bool {
    catalog()
        .iter()
        .find(|s| s.key == key)
        .is_some_and(|s| s.choices.iter().all(|v| v == "0" || v == "1"))
}
fn section_title(
    language: crate::i18n::Language,
    title: &'static str,
) -> Element<'static, Message> {
    text(language.translate(title))
        .size(11)
        .color(theme::ACCENT_PURPLE)
        .into()
}
fn option_row<'a>(
    language: crate::i18n::Language,
    title: &'static str,
    description: &'static str,
    control: Element<'a, Message>,
) -> Element<'a, Message> {
    row![
        column![
            text(language.translate(title)).size(15),
            text(language.translate(description))
                .size(12)
                .color(theme::TEXT_MUTED)
        ]
        .spacing(5)
        .width(Length::Fill),
        control
    ]
    .spacing(24)
    .align_y(Alignment::Center)
    .into()
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn english_choices_preserve_the_ports_engine_values() {
        let choice = Choice::new(
            crate::i18n::Language::English,
            "VICTORY_FSR_4K",
            "performance",
        );
        assert_eq!(choice.label, "Performance");
        assert_eq!(choice.value, "performance");
        let choice = Choice::new(crate::i18n::Language::English, "VICTORY_FULLSCREEN", "1");
        assert_eq!(choice.label, "On");
        assert_eq!(choice.value, "1");
    }

    #[test]
    fn friendly_choices_keep_engine_values() {
        for (key, value, label) in [
            ("VICTORY_OUTPUT", "1920x1080", "1080p"),
            ("VICTORY_FSR_4K", "performance", "Desempenho"),
            ("KEEP_FREE", "8192", "8 GB"),
            ("VICTORY_SHADOW_CASCADES", "1", "1"),
            ("VICTORY_FULLSCREEN", "1", "Ligado"),
        ] {
            let choice = Choice::new(crate::i18n::Language::Portuguese, key, value);
            assert_eq!(choice.label, label);
            assert_eq!(choice.value, value);
        }
        assert!(
            ESSENTIAL_KEYS
                .iter()
                .all(|key| catalog().iter().any(|s| s.key == *key))
        );
    }
}
