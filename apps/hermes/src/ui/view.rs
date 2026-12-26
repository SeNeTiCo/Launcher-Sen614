use super::{legal::LegalPage, *};
use crate::core::ports::PortStatus;
use crate::i18n::{FUSION_PROMPT_OPEN, FUSION_PROMPT_TITLE, FUSION_PROMPT_WARNING};
use crate::services::updater;
use iced::{
    Alignment, Element, Font, Length,
    widget::{Space, button, checkbox, column, container, pick_list, row, scrollable, text},
};
use sen614_ui_kit::{
    cover,
    icons::{self, icon},
    theme,
};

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
        let manager_btn = button(self.localized_text("Gerenciador").size(12))
            .padding([8, 14])
            .style(theme::secondary_button);
        let manager_btn = if self.busy.is_none() {
            manager_btn.on_press(Message::OpenManager)
        } else {
            manager_btn
        };
        let experimental = button(self.localized_text("Ports experimentais").size(12))
            .padding([8, 14])
            .style(theme::secondary_button);
        let experimental = if self.busy.is_none() {
            experimental.on_press(Message::OpenFusionPrompt)
        } else {
            experimental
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
        let left_slot = row![
            sen614_ui_kit::app_icon(30.0),
            Space::new().width(8),
            mute,
            Space::new().width(Length::Fill),
        ]
        .align_y(Alignment::Center)
        .width(150);
        let control = container(
            row![
                left_slot,
                Space::new().width(Length::Fill),
                updates,
                Space::new().width(8),
                manager_btn,
                Space::new().width(8),
                licenses,
                Space::new().width(8),
                experimental,
                Space::new().width(Length::Fill),
                language_menu,
            ]
            .align_y(Alignment::Center),
        )
        .width(Length::Fill)
        .padding([14, 16]);
        let content = container(self.view_content())
            .width(Length::Fill)
            .height(Length::Fill);
        container(
            column![control, content]
                .width(Length::Fill)
                .height(Length::Fill),
        )
        .width(Length::Fill)
        .height(Length::Fill)
        .style(theme::app_root)
        .into()
    }

    fn view_content(&self) -> Element<'_, Message> {
        if let Some(page) = self.legal_page {
            return self.view_legal(page);
        }
        if self.updates_open {
            return self.view_updates();
        }
        if self.manager.open {
            let english = self.config.language == crate::i18n::Language::English;
            return sen614_manager::ui::view_manager(&self.manager, english).map(Message::Manager);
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

        let frame = self.transition.frame();
        let cover_width = 315.0;
        let cover_height = 420.0;
        let cover_art = || {
            cover::cover_image_animated(
                Length::Fixed(cover_width),
                Length::Fixed(cover_height),
                frame,
            )
        };
        let cover: Element<'_, Message> = if self.ports.len() > 1 {
            row![
                nav_arrow("chevron-left", input::NavAction::Left, idle),
                Space::new().width(26),
                cover_art(),
                Space::new().width(26),
                nav_arrow("chevron-right", input::NavAction::Right, idle),
            ]
            .align_y(Alignment::Center)
            .into()
        } else {
            cover_art()
        };

        let detail_alpha = frame.detail_alpha();
        let mut info_col = column![
            self.localized_text(info.name)
                .size(30)
                .color(transition::with_alpha(theme::TEXT_PRIMARY, detail_alpha)),
            self.localized_text(status_label)
                .size(14)
                .color(transition::with_alpha(status_color, detail_alpha)),
        ]
        .spacing(4)
        .align_x(Alignment::Center);
        if installed && has_missing {
            info_col = info_col.push(
                self.localized_text(format!("Faltam: {}", missing.join(", ")))
                    .size(12)
                    .color(transition::with_alpha(theme::TEXT_MUTED, detail_alpha)),
            );
        } else if installed && !self.deps_supported {
            info_col = info_col.push(
                self.localized_text("Não foi possível verificar as dependências nesta distro.")
                    .size(12)
                    .color(transition::with_alpha(theme::TEXT_MUTED, detail_alpha)),
            );
        }

        let install_btn = {
            let b = button(
                container(self.localized_label("download", format!("Instalar {}", info.name), 16))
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
                container(self.localized_label("play-dark", format!("Abrir {}", info.name), 17))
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
        let secondary_btn = if has_missing {
            let b = button(
                container(self.localized_label("download", "Instalar dependências faltantes", 14))
                    .width(Length::Fill)
                    .align_x(Alignment::Center),
            )
            .padding([11, 16])
            .width(Length::Fill)
            .style(theme::purple_button);
            if idle {
                Element::from(b.on_press(Message::InstallDependencies))
            } else {
                Element::from(b)
            }
        } else {
            let b = button(
                container(self.localized_label("refresh", "Verificar dependências", 13))
                    .width(Length::Fill)
                    .align_x(Alignment::Center),
            )
            .padding([10, 14])
            .width(Length::Fill)
            .style(theme::secondary_button);
            if idle {
                Element::from(b.on_press(Message::InstallDependencies))
            } else {
                Element::from(b)
            }
        };
        let mut action_col = column![].spacing(8).width(Length::Fill);
        if installed {
            action_col = action_col.push(open_btn).push(secondary_btn);
        } else {
            action_col = action_col.push(install_btn);
        }
        let actions = container(action_col).width(Length::Fixed(360.0));

        let log_visible = self.show_log || self.busy.is_some();
        let log_toggle = button(self.localized_label(
            "terminal",
            if self.show_log {
                "Ocultar log"
            } else {
                "Mostrar log"
            },
            12,
        ))
        .padding([8, 14])
        .style(theme::secondary_button)
        .on_press(Message::ToggleLog);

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
        let mut log_col = column![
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
        ]
        .spacing(8);
        if self.progress.is_visible() {
            log_col = log_col.push(self.progress.view(self.translate(self.progress.label())));
        }
        log_col = log_col.push(
            scrollable(
                text(log_text)
                    .font(Font::MONOSPACE)
                    .size(12)
                    .color(theme::TEXT_PRIMARY),
            )
            .height(Length::Fixed(220.0))
            .width(Length::Fill),
        );
        let log_box = container(log_col)
            .padding(14)
            .width(Length::Fixed(620.0))
            .style(theme::terminal_box);

        let mut center = column![cover]
            .spacing(10)
            .align_x(Alignment::Center)
            .width(Length::Fill);
        if self.ports.len() > 1 {
            center = center.push(
                self.localized_text(format!("{} / {}", self.selected_port + 1, self.ports.len()))
                    .size(11)
                    .color(theme::TEXT_MUTED),
            );
        }
        center = center.push(info_col).push(actions).push(log_toggle);
        if log_visible {
            center = center.push(log_box);
        }

        if log_visible {
            container(scrollable(center).width(Length::Fill).height(Length::Fill))
                .padding([12, 24])
                .width(Length::Fill)
                .height(Length::Fill)
                .style(theme::app_root)
                .into()
        } else {
            container(center)
                .padding([10, 24])
                .width(Length::Fill)
                .height(Length::Fill)
                .center_x(Length::Fill)
                .center_y(Length::Fill)
                .style(theme::app_root)
                .into()
        }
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

fn nav_arrow<'a>(
    name: &'static str,
    action: input::NavAction,
    enabled: bool,
) -> Element<'a, Message> {
    let button = button(
        container(icons::icon_sized::<Message>(name, 26.0))
            .center_x(Length::Fill)
            .center_y(Length::Fill),
    )
    .width(52)
    .height(52)
    .padding(10)
    .style(|theme, status| {
        let mut style = theme::secondary_button(theme, status);
        style.border.radius = 26.0.into();
        style
    });
    if enabled {
        button.on_press(Message::Nav(action)).into()
    } else {
        button.into()
    }
}
