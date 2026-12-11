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
        let is_larp = self.port == Port::LarpCity;
        let root = std::path::Path::new(&self.root);
        let larp_installed = is_larp && crate::core::larpcity::installed(root);
        let can_run = |action: Action| {
            idle && self.port.supports(action)
                && (!is_larp || action != Action::Play || crate::core::larpcity::can_play(root))
        };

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
                self.localized_text(if is_larp {
                    "BIBLIOTECA  /  LARPCITY"
                } else {
                    "BIBLIOTECA  /  XMEM"
                })
                .size(11)
                .color(theme::ACCENT_PURPLE),
                self.localized_text("Grand Theft Auto VI")
                    .size(30)
                    .color(theme::TEXT_PRIMARY),
                row![
                    icon("check"),
                    self.localized_text(if is_larp {
                        format!(
                            "LarpCity {} · {}",
                            crate::core::larpcity::active_version(root),
                            self.translate("Ajustes gráficos no F10")
                        )
                    } else if self.config.use_existing_environment {
                        self.translate("Ambiente existente selecionado")
                    } else {
                        self.translate("Instalação gerenciada pelo launcher")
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

        let port_installed = if is_larp {
            larp_installed
        } else {
            crate::core::port::installed(root, &self.config)
        };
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
        let primary_actions = if is_larp {
            if larp_installed {
                row![play_btn]
            } else {
                row![install_btn, play_btn].spacing(14)
            }
        } else {
            let mut actions = row![install_btn].spacing(14);
            if port_installed {
                let uninstall = button(self.localized_text("Desinstalar").size(15))
                    .padding([14, 18])
                    .style(theme::secondary_button);
                actions = actions.push(if idle {
                    uninstall.on_press(Message::Run(Action::Uninstall))
                } else {
                    uninstall
                });
            }
            actions.push(prepare_btn).push(play_btn)
        };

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

        let mut page = column![header, primary_actions, paths_block].spacing(18);
        if !is_larp {
            page = page.push(updates_card);
        } else if !larp_installed {
            let packages = checkbox(self.packages)
                .label(self.translate("Autorizar pacotes ausentes (o sistema pedirá autenticação)"))
                .size(16)
                .text_size(13);
            page = page.push(if idle {
                packages.on_toggle(Message::Packages)
            } else {
                packages
            });
        }
        if larp_installed {
            page = page.push(
                container(
                    column![
                        row![
                            update_btn("Atualizar para versão estável", Action::Update),
                            update_btn("Atualizar para versão de teste", Action::UpdateTest),
                        ]
                        .spacing(8),
                        update_btn("Restaurar anterior", Action::Rollback),
                    ]
                    .spacing(8),
                )
                .padding(16)
                .width(Length::Fill)
                .style(theme::card),
            );
        }
        if larp_installed {
            let follow_label = if graphics_runtime::follows(root) {
                "Parar de acompanhar o RADV do Xmem"
            } else {
                "Acompanhar o RADV do Xmem"
            };
            let runtime = column![
                row![
                    self.localized_label("settings", "Runtime gráfico", 15),
                    Space::new().width(Length::Fill),
                    self.localized_text(graphics_runtime::active_proton(
                        root,
                        graphics_runtime::Port::LarpCity
                    ))
                    .size(12)
                    .color(theme::TEXT_MUTED)
                ]
                .align_y(Alignment::Center),
                row![
                    update_btn(
                        "Usar RADV do Xmem",
                        Action::Runtime(RuntimeOperation::AdoptRadv)
                    ),
                    update_btn(
                        "Restaurar RADV anterior",
                        Action::Runtime(RuntimeOperation::RestoreRadv)
                    ),
                ]
                .spacing(8),
                row![
                    update_btn(
                        "Verificar GE-Proton",
                        Action::Runtime(RuntimeOperation::UpdateProton)
                    ),
                    update_btn(
                        "Restaurar GE-Proton anterior",
                        Action::Runtime(RuntimeOperation::RestoreProton)
                    ),
                ]
                .spacing(8),
                row![
                    update_btn(
                        "Marcar combinação funcional",
                        Action::Runtime(RuntimeOperation::Remember)
                    ),
                    update_btn(
                        "Restaurar combinação funcional",
                        Action::Runtime(RuntimeOperation::RestoreCombination)
                    ),
                ]
                .spacing(8),
                update_btn(follow_label, Action::Runtime(RuntimeOperation::FollowRadv)),
            ]
            .spacing(8);
            page = page.push(
                container(runtime)
                    .padding(16)
                    .width(Length::Fill)
                    .style(theme::card),
            );
        }
        let page = page.push(activity_card);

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
        // Shared artwork for every port: keep the supplied cover complete, without cropping.
        static COVER: std::sync::OnceLock<iced::widget::image::Handle> = std::sync::OnceLock::new();
        let card = |port, name, cover_height| {
            let selected = self.port == port;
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
            .height(cover_height)
            .content_fit(iced::ContentFit::Contain)
            .border_radius(10);

            let button = button(
                column![
                    cover,
                    row![
                        self.localized_text(name)
                            .size(16)
                            .color(theme::TEXT_PRIMARY),
                        Space::new().width(Length::Fill),
                        self.localized_text(if selected { "Selecionado" } else { "" })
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
            .style(theme::port_card(selected));
            if self.busy.is_none() && !self.copying {
                button.on_press(Message::SelectPort(port))
            } else {
                button
            }
        };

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
                scrollable(
                    column![
                        card(Port::Xmem, "VIctory-xmem", 200),
                        card(Port::LarpCity, "LarpCity", 120),
                    ]
                    .spacing(10)
                )
                .height(Length::Fill),
                {
                    let b = button(self.localized_label("settings", "Configurar este port", 13))
                        .padding([10, 14])
                        .width(Length::Fill)
                        .style(theme::purple_button);
                    if self.busy.is_none() && !self.copying {
                        Element::from(b.on_press(Message::OpenPortSetup))
                    } else {
                        Element::from(b)
                    }
                },
                self.localized_text("Selecione um port para ver suas opções.")
                    .size(12)
                    .color(theme::TEXT_MUTED),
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
