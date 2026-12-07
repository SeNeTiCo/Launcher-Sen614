use super::{icons::icon, theme, *};
use iced::{
    Alignment, Element, Font, Length,
    widget::{
        Space, button, checkbox, column, container, image, pick_list, progress_bar, row,
        scrollable, text_input,
    },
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
        .width(48)
        .height(48)
        .padding(12)
        .on_press(Message::ToggleMusic)
        .style(|theme, status| {
            let mut style = theme::secondary_button(theme, status);
            style.border.radius = 24.0.into();
            style
        });
        let mute = iced::widget::tooltip(
            mute,
            self.localized_text(if self.music.muted {
                "Ativar som"
            } else {
                "Silenciar"
            }),
            iced::widget::tooltip::Position::Top,
        );
        let licenses = button(self.localized_text("Licenças").size(12))
            .padding([8, 16])
            .style(theme::secondary_button)
            .on_press(Message::LegalPage(Some(LegalPage::About)));
        let control = container(
            row![
                mute,
                Space::new().width(Length::Fill),
                licenses,
                Space::new().width(Length::Fill),
                Space::new().width(48),
            ]
            .align_y(Alignment::Center),
        )
        .width(Length::Fill)
        .height(Length::Fill)
        .align_x(iced::alignment::Horizontal::Left)
        .align_y(iced::alignment::Vertical::Bottom)
        .padding(20);
        iced::widget::stack![self.view_content(), control].into()
    }

    fn view_content(&self) -> Element<'_, Message> {
        if let Some(page) = self.legal_page {
            return self.view_legal(page);
        }
        if self.first_run {
            return self.view_first_run();
        }

        if self.busy == Some(Action::Play) {
            return self.view_terminal();
        }
        if self.show_star_popup {
            return self.view_star_modal();
        }
        if self.port_setup_open {
            return self.view_port_setup();
        }
        if self.settings_open {
            return self.view_settings();
        }
        self.view_main()
    }

    fn view_main(&self) -> Element<'_, Message> {
        let idle = self.busy.is_none() && !self.copying;
        let can_run = |_a: Action| idle;

        let star_label = if self.config.support_preference == SupportPreference::AlreadyStarred {
            "Obrigado pelo apoio"
        } else {
            "Apoiar o projeto"
        };
        let star_pill = button(self.localized_label("star", star_label, 13))
            .padding([8, 16])
            .style(theme::star_pill)
            .on_press(Message::Star);

        let language_menu = pick_list(
            crate::i18n::Language::ALL,
            Some(self.config.language),
            Message::Language,
        )
        .font(Font::DEFAULT)
        .text_size(13)
        .padding([8, 12])
        .width(180)
        .style(theme::language_picker)
        .menu_style(theme::language_menu);
        let support_controls = column![star_pill, language_menu]
            .spacing(8)
            .align_x(Alignment::End);

        let header = row![
            column![
                self.localized_text("BIBLIOTECA  /  XMEM")
                    .size(11)
                    .color(theme::ACCENT_PURPLE),
                self.localized_text("Grand Theft Auto VI")
                    .size(30)
                    .color(theme::TEXT_PRIMARY),
                row![
                    icon("check"),
                    self.localized_text(if self.config.use_existing_environment {
                        "Ambiente existente selecionado"
                    } else {
                        "Instalação gerenciada pelo launcher"
                    })
                    .size(12)
                    .color(theme::TEXT_MUTED)
                ]
                .spacing(7)
                .align_y(Alignment::Center),
            ]
            .spacing(7),
            Space::new().width(Length::Fill),
            support_controls,
        ]
        .align_y(Alignment::Center);

        let confirm_btn = {
            let b = button(self.localized_text(if self.game.is_empty() {
                "Procurar"
            } else {
                "Confirmar"
            }))
            .padding([10, 14])
            .style(theme::secondary_button);
            if can_run(Action::Select) {
                b.on_press(Message::Run(Action::Select))
            } else {
                b
            }
        };
        let browse_btn = {
            let b = button(self.localized_text("Alterar…"))
                .padding([10, 14])
                .style(theme::secondary_button);
            if idle { b.on_press(Message::Browse) } else { b }
        };

        let game_card = container(
            column![
                row![
                    self.localized_label("folder", "Arquivos do jogo", 13),
                    self.localized_text("selecione sua copia do jogo que você fez do seu xbox para backup pessoal de maneira 100% legal")
                        .size(12)
                        .color(theme::TEXT_MUTED),
                ]
                .spacing(6)
                .align_y(Alignment::Center),
                row![
                    text_input(&self.translate("Pasta com os arquivos do jogo"), &self.game)
                        .style(theme::dark_input)
                        .padding([10, 12])
                        .on_input(Message::Game),
                    confirm_btn,
                    browse_btn,
                ]
                .spacing(8)
                .align_y(Alignment::Center),
                self.localized_text("Se o Fedora bloquear o SSD, abra e desbloqueie o disco no gerenciador de arquivos antes de confirmar a pasta.")
                    .size(12)
                    .color(theme::TEXT_MUTED),
            ]
            .spacing(8),
        )
        .padding(16)
        .width(Length::Fill)
        .style(theme::card);

        let paths_block = column![game_card].spacing(12);

        let port_installed =
            crate::core::port::installed(std::path::Path::new(&self.root), &self.config);
        let install_action = if port_installed {
            Action::Reinstall
        } else {
            Action::Install
        };
        let install_btn = {
            let b = button(
                container(self.localized_label(
                    "download",
                    if port_installed {
                        "Reinstalar"
                    } else {
                        "Instalar"
                    },
                    15,
                ))
                .width(Length::Fill)
                .align_x(Alignment::Center),
            )
            .padding([14, 18])
            .width(Length::Fill)
            .style(theme::secondary_button);
            if can_run(install_action) {
                b.on_press(Message::Run(install_action))
            } else {
                b
            }
        };
        let prepare_btn = {
            let b = button(
                container(self.localized_label("shader", "Preparar shaders", 15))
                    .width(Length::Fill)
                    .align_x(Alignment::Center),
            )
            .padding([14, 18])
            .width(Length::Fill)
            .style(theme::purple_button);
            if can_run(Action::Prepare) {
                b.on_press(Message::Run(Action::Prepare))
            } else {
                b
            }
        };
        let play_btn = {
            let b = button(
                container(self.localized_label("play-dark", "Jogar", 17))
                    .width(Length::Fill)
                    .align_x(Alignment::Center),
            )
            .padding([14, 18])
            .width(Length::Fill)
            .style(theme::play_button);
            if can_run(Action::Play) {
                b.on_press(Message::Run(Action::Play))
            } else {
                b
            }
        };
        let mut primary_actions = row![install_btn].spacing(14);
        if port_installed {
            let uninstall = button(self.localized_text("Desinstalar").size(15))
                .padding([14, 18])
                .style(theme::secondary_button);
            primary_actions = primary_actions.push(if idle {
                uninstall.on_press(Message::Run(Action::Uninstall))
            } else {
                uninstall
            });
        }
        let primary_actions = primary_actions.push(prepare_btn).push(play_btn);

        let configure = button(self.localized_label("settings", "Ajustar configurações", 13))
            .padding([10, 16])
            .style(theme::purple_button);
        let configure = if idle {
            configure.on_press(Message::OpenSettings)
        } else {
            configure
        };
        let framegen_card = container(
            row![
                column![
                    self.localized_label("settings", "Configurações", 15),
                    self.localized_text(format!(
                        "Preset {} · {} ajuste(s) manual(is)",
                        self.config.graphics.preset,
                        self.config.graphics.overrides.len()
                    ))
                    .size(12)
                    .color(theme::TEXT_MUTED)
                ]
                .spacing(5),
                Space::new().width(Length::Fill),
                configure
            ]
            .align_y(Alignment::Center),
        )
        .padding(16)
        .width(Length::Fill)
        .style(theme::card);
        let update_btn = |label: &'static str, a: Action| {
            let b = button(
                container(self.localized_label(
                    match a {
                        Action::Rollback => "history",
                        _ => "download",
                    },
                    label,
                    13,
                ))
                .width(Length::Fill)
                .align_x(Alignment::Center),
            )
            .padding([10, 14])
            .width(Length::Fill)
            .style(theme::secondary_button);
            if can_run(a) {
                b.on_press(Message::Run(a))
            } else {
                b
            }
        };
        let updates_card =
            container(
                column![
                    row![
                        update_btn("Verificar e atualizar", Action::Update),
                        update_btn("Restaurar anterior", Action::Rollback),
                    ]
                    .spacing(12),
                    checkbox(self.packages)
                        .label(self.translate(
                            "Autorizar pacotes ausentes (o sistema pedirá autenticação)"
                        ))
                        .size(16)
                        .text_size(13)
                        .on_toggle(Message::Packages),
                ]
                .spacing(12),
            )
            .padding(16)
            .width(Length::Fill)
            .style(theme::card);

        let copy_btn = {
            let b = button(self.localized_label(
                "copy",
                if self.copying {
                    "Copiando log…"
                } else {
                    "Copiar log de diagnóstico (.txt)"
                },
                13,
            ))
            .padding([9, 14])
            .style(theme::purple_button);
            if self.copying {
                b
            } else {
                b.on_press(Message::CopyLog)
            }
        };
        let open_logs_btn = button(self.localized_label("folder", "Pasta dos logs", 13))
            .padding([9, 14])
            .style(theme::secondary_button)
            .on_press(Message::OpenLogsFolder);

        let mut activity_col = column![
            row![
                self.localized_label("terminal", "Atividade", 15),
                Space::new().width(Length::Fill),
                copy_btn,
                open_logs_btn,
            ]
            .spacing(10)
            .align_y(Alignment::Center),
            self.localized_text(&self.status)
                .size(13)
                .color(theme::TEXT_MUTED),
        ]
        .spacing(10);

        if let Some((n, total)) = self.progress {
            activity_col = activity_col.push(progress_bar(0.0..=total.max(1) as f32, n as f32));
        }
        if matches!(self.busy, Some(Action::Prepare)) {
            activity_col = activity_col.push(
                button(self.localized_text("Encerrar preparação"))
                    .padding([8, 14])
                    .style(theme::danger_button)
                    .on_press(Message::Cancel),
            );
        }
        if !self.logs.is_empty() {
            activity_col = activity_col.push(
                container(
                    scrollable(
                        self.localized_text(
                            self.logs.iter().cloned().collect::<Vec<_>>().join("\n"),
                        )
                        .font(Font::MONOSPACE)
                        .size(12)
                        .color(theme::TEXT_MUTED),
                    )
                    .anchor_bottom()
                    .height(120)
                    .width(Length::Fill),
                )
                .padding(10)
                .style(theme::terminal_box),
            );
        }
        let activity_card = container(activity_col)
            .padding(16)
            .width(Length::Fill)
            .style(theme::card);

        let page = column![
            header,
            primary_actions,
            paths_block,
            framegen_card,
            updates_card,
            activity_card,
        ]
        .spacing(18);

        let sidebar = self.view_ports_sidebar();
        let content =
            scrollable(container(page).padding([0, 8]).width(Length::Fill)).height(Length::Fill);

        container(
            row![sidebar, content]
                .spacing(18)
                .width(Length::Fill)
                .height(Length::Fill),
        )
        .padding(iced::Padding {
            bottom: 80.0,
            ..iced::Padding::new(20.0)
        })
        .width(Length::Fill)
        .height(Length::Fill)
        .style(theme::app_root)
        .into()
    }

    fn view_ports_sidebar(&self) -> Element<'_, Message> {
        let xmem_active = self.port == Port::Xmem;
        // Shared artwork for every port: keep the supplied cover complete, without cropping.
        static COVER: std::sync::OnceLock<iced::widget::image::Handle> = std::sync::OnceLock::new();
        let cover = image(
            COVER
                .get_or_init(|| {
                    iced::widget::image::Handle::from_bytes(
                        include_bytes!("../../assets/images/port-cover.png").as_slice(),
                    )
                })
                .clone(),
        )
        .width(Length::Fill)
        .height(299)
        .content_fit(iced::ContentFit::Contain)
        .border_radius(10);

        let xmem_card = button(
            column![
                cover,
                row![
                    self.localized_text("VIctory-xmem")
                        .size(16)
                        .color(theme::TEXT_PRIMARY),
                    Space::new().width(Length::Fill),
                    self.localized_text(if xmem_active { "Selecionado" } else { "" })
                        .size(11)
                        .color(theme::ACCENT_LIME),
                ]
                .align_y(Alignment::Center),
                self.localized_text("Xbox Series X  /  PC")
                    .size(11)
                    .color(theme::TEXT_MUTED),
            ]
            .spacing(12),
        )
        .padding(10)
        .width(Length::Fill)
        .style(theme::port_card(xmem_active))
        .on_press(Message::SelectPort(Port::Xmem));

        container(
            column![
                row![
                    icon("library"),
                    self.localized_text("Seus ports")
                        .size(14)
                        .color(theme::TEXT_PRIMARY)
                ]
                .spacing(9)
                .align_y(Alignment::Center),
                self.localized_text("VICTORY / XMEM")
                    .size(10)
                    .color(theme::TEXT_MUTED),
                xmem_card,
                {
                    let b = button(self.localized_label("settings", "Configurar este port", 13))
                        .padding([10, 14])
                        .width(Length::Fill)
                        .style(theme::purple_button);
                    if self.busy.is_none() && !self.copying {
                        b.on_press(Message::OpenPortSetup)
                    } else {
                        b
                    }
                },
                self.localized_text("Selecione um port para ver suas opções.")
                    .size(12)
                    .color(theme::TEXT_MUTED),
                Space::new().height(Length::Fill),
            ]
            .spacing(18)
            .height(Length::Fill),
        )
        .padding(14)
        .width(270)
        .height(Length::Fill)
        .style(theme::sidebar)
        .into()
    }

    fn view_star_modal(&self) -> Element<'_, Message> {
        let subtitle = "Se o Launcher Sen614 está ajudando você, deixe uma estrela no repositório oficial do projeto no GitHub.";

        let modal = container(
            column![
                self.localized_text("Apoie o Launcher Sen614")
                    .size(22)
                    .color(theme::TEXT_PRIMARY),
                self.localized_text(subtitle).size(14).color(theme::TEXT_MUTED),
                self.localized_text("Este aviso aparece ao abrir o launcher e só para quando você clicar em \"Já dei uma estrela\".")
                    .size(12)
                    .color(theme::TEXT_MUTED),
                row![
                    button(self.localized_label("star","Dar uma estrela no GitHub",14))
                        .padding([10, 16])
                        .style(theme::play_button)
                        .on_press(Message::Star),
                    button(self.localized_text("Já dei uma estrela").size(14))
                        .padding([10, 16])
                        .style(theme::purple_button)
                        .on_press(Message::AlreadyStarred),
                    button(self.localized_text("Depois").size(14))
                        .padding([10, 14])
                        .style(theme::secondary_button)
                        .on_press(Message::DismissStarPopup),
                ]
                .spacing(10),
            ]
            .spacing(16),
        )
        .padding(24)
        .max_width(540)
        .style(theme::modal_card);

        container(modal)
            .width(Length::Fill)
            .height(Length::Fill)
            .center_x(Length::Fill)
            .center_y(Length::Fill)
            .style(theme::app_root)
            .into()
    }

    fn view_terminal(&self) -> Element<'_, Message> {
        let close_game = button(self.localized_label(
            "stop",
            if self.cancelling {
                "Fechando jogo…"
            } else {
                "Fechar jogo"
            },
            14,
        ))
        .padding([10, 18])
        .style(theme::danger_button);
        let close_game = if self.cancelling {
            close_game
        } else {
            close_game.on_press(Message::Cancel)
        };

        let copy_log = button(self.localized_label(
            "copy",
            if self.copying {
                "Copiando log…"
            } else {
                "Copiar log"
            },
            14,
        ))
        .padding([10, 18])
        .style(theme::purple_button);
        let copy_log = if self.copying {
            copy_log
        } else {
            copy_log.on_press(Message::CopyLog)
        };

        let header = row![close_game, copy_log].spacing(12);

        let body: Element<'_, Message> = if !self.window_active {
            container(self.localized_text(""))
                .height(Length::Fill)
                .width(Length::Fill)
                .into()
        } else {
            let content = if self.terminal_text.is_empty() {
                "Aguardando saída do jogo…"
            } else {
                &self.terminal_text
            };
            container(
                scrollable(
                    self.localized_text(content)
                        .font(Font::MONOSPACE)
                        .size(12)
                        .color(theme::TEXT_PRIMARY),
                )
                .anchor_bottom()
                .height(Length::Fill)
                .width(Length::Fill),
            )
            .padding(14)
            .width(Length::Fill)
            .height(Length::Fill)
            .style(theme::terminal_box)
            .into()
        };

        container(
            column![
                header,
                self.localized_text(&self.status)
                    .size(13)
                    .color(theme::TEXT_MUTED),
                body,
            ]
            .spacing(12)
            .height(Length::Fill)
            .width(Length::Fill),
        )
        .padding(20)
        .width(Length::Fill)
        .height(Length::Fill)
        .style(theme::app_root)
        .into()
    }
}
