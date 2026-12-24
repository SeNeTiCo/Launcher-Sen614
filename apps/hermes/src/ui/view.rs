use super::{legal::LegalPage, *};
use crate::core::ports::PortStatus;
use crate::i18n::{FUSION_PROMPT_OPEN, FUSION_PROMPT_TITLE, FUSION_PROMPT_WARNING};
use crate::services::updater;
use iced::{
    Alignment, Element, Font, Length,
    widget::{Space, button, checkbox, column, container, pick_list, row, scrollable, text},
};
use sen614_ui_kit::{cover, icons::icon, theme};

impl App {
    pub(super) fn view(&self) -> Element<'_, Message> {
        let mute = button(
            container(icon(if self.music.muted {
                "speaker-muted"
            } else {
                "speaker"
            }))
            .center_x(Length::Fill)
            .center_y(Length::Fill),
        )
        .width(44)
        .height(44)
        .padding(10)
        .on_press(Message::ToggleMusic)
        .style(|theme, status| {
            let mut style = theme::secondary_button(theme, status);
            style.border.radius = 22.0.into();
            style
        });
        let licenses = button(self.localized_text("Licenças").size(12))
            .padding([8, 14])
            .style(theme::secondary_button)
            .on_press(Message::LegalPage(Some(LegalPage::About)));
        let updates = button(self.localized_text("Atualizações").size(12))
            .padding([8, 14])
            .style(theme::secondary_button)
            .on_press(Message::OpenUpdates);
        let experimental = button(self.localized_text("Ports experimentais").size(12))
            .padding([8, 14])
            .style(theme::secondary_button);
        let experimental = if self.busy.is_none() {
            experimental.on_press(Message::OpenFusionPrompt)
        } else {
            experimental
        };
        let control = container(
            row![
                mute,
                Space::new().width(Length::Fill),
                updates,
                Space::new().width(8),
                licenses,
                Space::new().width(8),
                experimental,
                Space::new().width(Length::Fill),
                Space::new().width(44),
            ]
            .align_y(Alignment::Center),
        )
        .width(Length::Fill)
        .padding(14);
        iced::widget::stack![self.view_content(), control].into()
    }

    fn view_content(&self) -> Element<'_, Message> {
        if let Some(page) = self.legal_page {
            return self.view_legal(page);
        }
        if self.updates_open {
            return self.view_updates();
        }
        if self.fusion_prompt_open {
            return self.view_fusion_prompt();
        }
        if self.confirm_packages.is_some() {
            return self.view_confirm_packages();
        }
        self.view_main()
    }

    fn view_main(&self) -> Element<'_, Message> {
        let port = self.current_port();
        let info = port.info();
        let installed = self
            .port_status
            .as_ref()
            .is_some_and(PortStatus::is_installed);
        let idle = self.busy.is_none();
        let mut missing = self.missing_packages.clone();
        missing.extend(self.missing_tools.iter().cloned());
        let has_missing = !missing.is_empty();
        let status_label = if !installed {
            "Não instalado"
        } else if has_missing {
            "Faltam dependências"
        } else if self.deps_supported {
            "Tudo pronto"
        } else {
            "Instalado"
        };
        let status_color = if installed && !has_missing && self.deps_supported {
            theme::ACCENT_LIME
        } else if installed && has_missing {
            theme::ACCENT_PURPLE
        } else {
            theme::TEXT_MUTED
        };

        let language_menu = pick_list(
            crate::i18n::Language::ALL,
            Some(self.config.language),
            Message::Language,
        )
        .font(Font::DEFAULT)
        .text_size(13)
        .padding([8, 12])
        .width(150)
        .style(theme::language_picker)
        .menu_style(theme::language_menu);

        let header = row![
            column![
                self.localized_text(format!("BIBLIOTECA  /  {}", info.name.to_uppercase()))
                    .size(11)
                    .color(theme::ACCENT_PURPLE),
                self.localized_text("Sen614")
                    .size(30)
                    .color(theme::TEXT_PRIMARY),
                self.localized_text("Instalador de ports com launchers próprios")
                    .size(12)
                    .color(theme::TEXT_MUTED),
            ]
            .spacing(7),
            Space::new().width(Length::Fill),
            language_menu,
        ]
        .align_y(Alignment::Center);

        let port_card = container(
            column![
                row![
                    self.localized_text(info.name)
                        .size(22)
                        .color(theme::TEXT_PRIMARY),
                    Space::new().width(Length::Fill),
                    self.localized_text(status_label)
                        .size(12)
                        .color(status_color),
                ]
                .align_y(Alignment::Center),
                self.localized_text(info.version)
                    .size(12)
                    .color(theme::TEXT_MUTED),
                self.localized_text(info.description)
                    .size(14)
                    .color(theme::TEXT_PRIMARY),
                self.localized_text(
                    "O Sen614 baixa as dependências e instala a versão original. Build, atualizações, saves, gráficos e execução ficam com o launcher do próprio port.",
                )
                .size(12)
                .color(theme::TEXT_MUTED),
                if installed && has_missing {
                    Element::from(
                        self.localized_text(format!("Faltam: {}", missing.join(", ")))
                            .size(13)
                            .color(theme::TEXT_PRIMARY),
                    )
                } else if installed && !self.deps_supported {
                    Element::from(
                        self.localized_text(
                            "Não foi possível verificar as dependências nesta distro.",
                        )
                        .size(13)
                        .color(theme::TEXT_MUTED),
                    )
                } else {
                    Element::from(Space::new().height(Length::Shrink))
                },
            ]
            .spacing(10),
        )
        .padding(18)
        .width(Length::Fill)
        .style(theme::card);

        let install_btn = {
            let b = button(
                container(self.localized_label("download", "Instalar PengVIn", 16))
                    .width(Length::Fill)
                    .align_x(Alignment::Center),
            )
            .padding([14, 18])
            .width(Length::Fill)
            .style(theme::purple_button);
            if idle {
                b.on_press(Message::Install)
            } else {
                b
            }
        };
        let open_btn = {
            let b = button(
                container(self.localized_label("play-dark", "Abrir PengVIn", 17))
                    .width(Length::Fill)
                    .align_x(Alignment::Center),
            )
            .padding([14, 18])
            .width(Length::Fill)
            .style(theme::play_button);
            if idle && installed {
                b.on_press(Message::Open)
            } else {
                b
            }
        };

        let deps_btn = {
            let b = button(
                container(self.localized_label("download", "Instalar dependências faltantes", 16))
                    .width(Length::Fill)
                    .align_x(Alignment::Center),
            )
            .padding([14, 18])
            .width(Length::Fill)
            .style(theme::purple_button);
            if idle {
                b.on_press(Message::InstallDependencies)
            } else {
                b
            }
        };
        let verify_btn = {
            let b = button(
                container(self.localized_label("refresh", "Verificar dependências", 13))
                    .width(Length::Fill)
                    .align_x(Alignment::Center),
            )
            .padding([10, 14])
            .width(Length::Fill)
            .style(theme::secondary_button);
            if idle {
                b.on_press(Message::InstallDependencies)
            } else {
                b
            }
        };
        let actions: Element<'_, Message> = if !installed {
            Element::from(install_btn)
        } else if has_missing {
            Element::from(row![Element::from(deps_btn), Element::from(open_btn)].spacing(10))
        } else {
            Element::from(column![open_btn, verify_btn].spacing(8))
        };

        let log_text = if self.logs.is_empty() {
            if self.status.is_empty() {
                "Os detalhes da instalação aparecem aqui.".to_string()
            } else {
                self.status.clone()
            }
        } else {
            self.logs.iter().cloned().collect::<Vec<_>>().join("\n")
        };
        let copy_log = button(self.localized_label("copy", "Copiar log", 12))
            .padding([8, 12])
            .style(theme::secondary_button)
            .on_press(Message::CopyLog);
        let log_box = container(
            column![
                row![
                    self.localized_text(if self.busy.is_some() {
                        "Trabalhando…"
                    } else {
                        "Log"
                    })
                    .size(13)
                    .color(theme::TEXT_PRIMARY),
                    Space::new().width(Length::Fill),
                    copy_log,
                ]
                .align_y(Alignment::Center),
                scrollable(
                    text(log_text)
                        .font(Font::MONOSPACE)
                        .size(12)
                        .color(theme::TEXT_PRIMARY),
                )
                .height(Length::Fixed(240.0))
                .width(Length::Fill),
            ]
            .spacing(8),
        )
        .padding(14)
        .width(Length::Fill)
        .style(theme::terminal_box);

        let main = column![header, port_card, actions, log_box]
            .spacing(16)
            .width(Length::Fill);

        let sidebar = self.view_sidebar();
        let body = row![sidebar, container(main).padding(20).width(Length::Fill)]
            .spacing(16)
            .height(Length::Fill);

        container(body)
            .padding(16)
            .width(Length::Fill)
            .height(Length::Fill)
            .style(theme::app_root)
            .into()
    }

    fn view_sidebar(&self) -> Element<'_, Message> {
        let mut cards = column![].spacing(12);
        for (index, port) in self.ports.iter().enumerate() {
            let info = port.info();
            let selected = index == self.selected_port;
            let card = button(
                column![
                    cover::cover_image(Length::Fill, Length::Fixed(320.0)),
                    column![
                        row![
                            self.localized_text(info.name)
                                .size(15)
                                .color(theme::TEXT_PRIMARY),
                            Space::new().width(Length::Fill),
                            self.localized_text(if selected { "Selecionado" } else { "" })
                                .size(10)
                                .color(theme::ACCENT_LIME),
                        ]
                        .align_y(Alignment::Center),
                        self.localized_text(info.version)
                            .size(11)
                            .color(theme::TEXT_MUTED),
                    ]
                    .spacing(3)
                    .padding([6, 4])
                    .width(Length::Fill),
                ]
                .spacing(2)
                .width(Length::Fill),
            )
            .padding(6)
            .width(Length::Fill)
            .style(theme::cover_card(selected));
            let card = if self.busy.is_none() {
                card.on_press(Message::SelectPort(index))
            } else {
                card
            };
            cards = cards.push(card);
        }
        container(
            column![
                row![
                    icon("library"),
                    self.localized_text("Seus ports")
                        .size(14)
                        .color(theme::TEXT_PRIMARY),
                ]
                .spacing(9)
                .align_y(Alignment::Center),
                scrollable(cards).height(Length::Fill),
                self.localized_text("Use setas, mouse ou controle para escolher.")
                    .size(11)
                    .color(theme::TEXT_MUTED),
                self.localized_text("Enter ou A abre ou instala o port.")
                    .size(11)
                    .color(theme::TEXT_MUTED),
            ]
            .spacing(6)
            .height(Length::Fill),
        )
        .padding(14)
        .width(280)
        .height(Length::Fill)
        .style(theme::sidebar)
        .into()
    }

    fn view_updates(&self) -> Element<'_, Message> {
        let idle = self.busy.is_none();
        let mut content = column![
            row![
                self.localized_text("Atualizações")
                    .size(22)
                    .color(theme::TEXT_PRIMARY),
                Space::new().width(Length::Fill),
                button(self.localized_text("Voltar").size(13))
                    .padding([8, 12])
                    .style(theme::secondary_button)
                    .on_press(Message::CloseUpdates),
            ]
            .align_y(Alignment::Center),
            self.localized_text(format!(
                "Versão atual: {}",
                updater::current_version()
            ))
            .size(14)
            .color(theme::TEXT_MUTED),
            checkbox(self.config.auto_update)
                .label(self.translate("Atualizar automaticamente"))
                .on_toggle(Message::ToggleAutoUpdate),
            self.localized_text(
                "Quando ligado, o Sen614 verifica o GitHub Releases ao abrir e instala atualizações em segundo plano.",
            )
            .size(12)
            .color(theme::TEXT_MUTED),
        ]
        .spacing(12);
        if !host::inside_flatpak() {
            content = content.push(
                self.localized_text(
                    "A instalação automática funciona apenas na versão Flatpak. Fora dela, baixe o novo arquivo no GitHub Releases.",
                )
                .size(12)
                .color(theme::TEXT_MUTED),
            );
        }
        if !self.status.is_empty() {
            content = content.push(
                self.localized_text(&self.status)
                    .size(13)
                    .color(theme::TEXT_PRIMARY),
            );
        }
        if let Some(info) = &self.available_update {
            content = content.push(
                self.localized_text(format!("Nova versão disponível: {}", info.version))
                    .size(16)
                    .color(theme::ACCENT_LIME),
            );
            let update_btn = button(self.localized_label("download", "Atualizar agora", 14))
                .padding([10, 16])
                .style(theme::purple_button);
            content = content.push(if idle {
                Element::from(update_btn.on_press(Message::InstallUpdate))
            } else {
                Element::from(update_btn)
            });
        }
        if self.update_installed {
            let restart_btn = button(self.localized_label("play-dark", "Reiniciar agora", 15))
                .padding([12, 18])
                .style(theme::play_button);
            content = content.push(if idle {
                Element::from(restart_btn.on_press(Message::RestartUpdate))
            } else {
                Element::from(restart_btn)
            });
        }
        let check_btn = button(self.localized_label("refresh", "Verificar atualização agora", 13))
            .padding([10, 14])
            .style(theme::secondary_button);
        content = content.push(if idle {
            Element::from(check_btn.on_press(Message::CheckUpdates))
        } else {
            Element::from(check_btn)
        });
        let card = container(content)
            .padding(24)
            .max_width(640)
            .style(theme::modal_card);
        container(card)
            .width(Length::Fill)
            .height(Length::Fill)
            .center_x(Length::Fill)
            .center_y(Length::Fill)
            .style(theme::app_root)
            .into()
    }

    fn view_fusion_prompt(&self) -> Element<'_, Message> {
        let open = button(self.localized_label("play-dark", FUSION_PROMPT_OPEN, 14))
            .padding([10, 16])
            .style(theme::purple_button)
            .on_press(Message::ConfirmOpenFusion);
        let cancel = button(self.localized_text("Cancelar").size(14))
            .padding([10, 14])
            .style(theme::secondary_button)
            .on_press(Message::CancelOpenFusion);
        let content = column![
            self.localized_text(FUSION_PROMPT_TITLE)
                .size(22)
                .color(theme::TEXT_PRIMARY),
            self.localized_text(FUSION_PROMPT_WARNING)
                .size(14)
                .color(theme::TEXT_MUTED),
            row![open, cancel].spacing(10),
        ]
        .spacing(12);
        let modal = container(content)
            .padding(24)
            .max_width(620)
            .style(theme::modal_card);
        container(modal)
            .width(Length::Fill)
            .height(Length::Fill)
            .center_x(Length::Fill)
            .center_y(Length::Fill)
            .style(theme::app_root)
            .into()
    }

    fn view_confirm_packages(&self) -> Element<'_, Message> {
        let (packages, tools) = self
            .confirm_packages
            .as_ref()
            .map(|pending| (pending.packages.join(", "), pending.tools.join(", ")))
            .unwrap_or_default();
        let confirm = button(self.localized_label("download", "Autorizar e instalar", 14))
            .padding([10, 16])
            .style(theme::purple_button)
            .on_press(Message::ConfirmInstall);
        let cancel = button(self.localized_text("Cancelar").size(14))
            .padding([10, 14])
            .style(theme::secondary_button)
            .on_press(Message::CancelInstall);
        let mut content = column![
            self.localized_text("O que falta instalar")
                .size(22)
                .color(theme::TEXT_PRIMARY),
            self.localized_text(
                "A varredura encontrou apenas os itens abaixo. O sistema pedirá sua senha (Polkit) para instalar pacotes:",
            )
            .size(14)
            .color(theme::TEXT_MUTED),
        ]
        .spacing(12);
        if !packages.is_empty() {
            content = content.push(
                self.localized_text("Pacotes do sistema")
                    .size(15)
                    .color(theme::TEXT_PRIMARY),
            );
            content = content.push(
                self.localized_text(packages)
                    .size(13)
                    .color(theme::TEXT_PRIMARY),
            );
        }
        if !tools.is_empty() {
            content = content.push(
                self.localized_text("Ferramentas baixadas pelo Sen614")
                    .size(15)
                    .color(theme::TEXT_PRIMARY),
            );
            content = content.push(
                self.localized_text(tools)
                    .size(13)
                    .color(theme::TEXT_PRIMARY),
            );
        }
        content = content.push(row![confirm, cancel].spacing(10));
        let modal = container(content)
            .padding(24)
            .max_width(620)
            .style(theme::modal_card);
        container(modal)
            .width(Length::Fill)
            .height(Length::Fill)
            .center_x(Length::Fill)
            .center_y(Length::Fill)
            .style(theme::app_root)
            .into()
    }
}
