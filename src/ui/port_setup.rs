use super::*;
use iced::{
    Alignment, Element, Length,
    widget::{Space, button, column, container, row, scrollable, text_input},
};
impl App {
    pub(super) fn port_setup_update(&mut self, message: Message) -> Task<Message> {
        let language = self.config.language;
        let is_larp = self.port == Port::LarpCity;
        let root = PathBuf::from(&self.root);
        match message {
            Message::OpenPortSetup => {
                self.settings_open = false;
                self.port_setup_open = true;
                if is_larp {
                    match (
                        crate::core::larpcity::selected_directory(&root),
                        crate::core::larpcity::selected_save(&root),
                    ) {
                        (Ok(directory), Ok(save)) => {
                            self.port_directory = directory.display().to_string();
                            self.save_directory = save.display().to_string();
                        }
                        (Err(error), _) | (_, Err(error)) => self.status = error.to_string(),
                    }
                    return Task::none();
                }
                self.save_directory = self
                    .config
                    .save_data_directory
                    .as_ref()
                    .map(|p| p.display().to_string())
                    .unwrap_or_default();
                self.port_directory = self
                    .config
                    .existing_port_directory
                    .as_ref()
                    .map(|p| p.display().to_string())
                    .unwrap_or_else(|| {
                        PathBuf::from(std::env::var_os("HOME").unwrap_or_default())
                            .join(".local/share/LauncherDoRafa/xmem")
                            .display()
                            .to_string()
                    });
            }
            Message::PortDirectory(s) => {
                if !self.port_picking {
                    self.port_directory = s;
                }
            }
            Message::BrowsePort => {
                if self.port_picking {
                    return Task::none();
                }
                self.port_picking = true;
                let (tx, rx) = iced::futures::channel::oneshot::channel();
                std::thread::spawn(move || {
                    let result = (|| {
                        let output = processes::command("/usr/bin/kdialog")
                            .args(
                                [
                                    "--title",
                                    if is_larp {
                                        "Selecionar instalação do LarpCity"
                                    } else {
                                        "Selecionar instalação do xmem"
                                    },
                                    "--getexistingdirectory",
                                ]
                                .map(|arg| language.translate(arg)),
                            )
                            .output()
                            .map_err(|e| e.to_string())?;
                        if !output.status.success() {
                            return Err("Seleção cancelada".into());
                        }
                        String::from_utf8(output.stdout)
                            .map(|s| s.trim_end_matches('\n').to_owned())
                            .map_err(|e| e.to_string())
                    })();
                    let _ = tx.send(result);
                });
                return Task::perform(
                    async move {
                        rx.await
                            .unwrap_or_else(|_| Err("Falha no seletor de pasta".into()))
                    },
                    Message::PortPicked,
                );
            }
            Message::PortPicked(result) => {
                self.port_picking = false;
                match result {
                    Ok(path) => self.port_directory = path,
                    Err(e) => self.status = e,
                }
            }
            Message::ValidatePort => {
                if self.port_picking {
                    return Task::none();
                }
                self.port_picking = true;
                let path = PathBuf::from(&self.port_directory);
                let (tx, rx) = iced::futures::channel::oneshot::channel();
                std::thread::spawn(move || {
                    let result = if is_larp {
                        crate::core::larpcity::select_manual(&root, &path)
                    } else {
                        crate::core::reference::validate_at(&path)
                    }
                    .map(|p| p.display().to_string())
                    .map_err(|e| e.to_string());
                    let _ = tx.send(result);
                });
                return Task::perform(
                    async move {
                        rx.await
                            .unwrap_or_else(|_| Err("Falha ao validar a instalação".into()))
                    },
                    Message::PortValidated,
                );
            }
            Message::PortValidated(result) => {
                self.port_picking = false;
                match result {
                    Ok(path) => {
                        if is_larp {
                            self.port_directory = path;
                            self.status = "Instalação do LarpCity selecionada.".into();
                            return Task::none();
                        }
                        let previous = self.config.clone();
                        self.config.existing_port_directory = Some(path.into());
                        self.config.use_existing_environment = true;
                        match self.save(){Ok(())=>self.status="Instalação manual selecionada. O launcher não reinstalará seus componentes ao jogar.".into(),Err(e)=>{self.config=previous;self.status=e;}}
                    }
                    Err(e) => self.status = format!("Instalação não selecionada: {e}"),
                }
            }
            Message::SaveDirectory(path) => {
                if !self.port_picking {
                    self.save_directory = path;
                }
            }
            Message::BrowseSave => {
                if self.port_picking {
                    return Task::none();
                }
                self.port_picking = true;
                let (tx, rx) = iced::futures::channel::oneshot::channel();
                std::thread::spawn(move || {
                    let result = (|| {
                        let output = processes::command("/usr/bin/kdialog")
                            .args(
                                [
                                    "--title",
                                    if is_larp {
                                        "Selecionar pasta de save do LarpCity"
                                    } else {
                                        "Selecionar pasta de save do XMEM"
                                    },
                                    "--getexistingdirectory",
                                ]
                                .map(|arg| language.translate(arg)),
                            )
                            .output()
                            .map_err(|e| e.to_string())?;
                        if !output.status.success() {
                            return Err("Seleção cancelada".into());
                        }
                        String::from_utf8(output.stdout)
                            .map(|s| s.trim_end_matches('\n').to_owned())
                            .map_err(|e| e.to_string())
                    })();
                    let _ = tx.send(result);
                });
                return Task::perform(
                    async move {
                        rx.await
                            .unwrap_or_else(|_| Err("Falha no seletor de save".into()))
                    },
                    Message::SavePicked,
                );
            }
            Message::SavePicked(result) => {
                self.port_picking = false;
                match result {
                    Ok(path) => self.save_directory = path,
                    Err(error) => self.status = error,
                }
            }
            Message::ValidateSave => {
                if self.port_picking {
                    return Task::none();
                }
                self.port_picking = true;
                let selected = PathBuf::from(&self.save_directory);
                let game = self.config.game_directory.clone();
                let (tx, rx) = iced::futures::channel::oneshot::channel();
                std::thread::spawn(move || {
                    let result = (|| {
                        if is_larp {
                            return crate::core::larpcity::select_save(&root, &selected)
                                .map(|p| p.display().to_string())
                                .map_err(|e| e.to_string());
                        }
                        let game = game.ok_or_else(|| {
                            "Selecione primeiro a pasta do jogo na tela do port".to_string()
                        })?;
                        let game =
                            crate::services::game::validate(&game).map_err(|e| e.to_string())?;
                        crate::core::saves::validate(&selected, game.title_id)
                            .map(|p| p.display().to_string())
                            .map_err(|e| e.to_string())
                    })();
                    let _ = tx.send(result);
                });
                return Task::perform(
                    async move {
                        rx.await
                            .unwrap_or_else(|_| Err("Falha ao validar o save".into()))
                    },
                    Message::SaveValidated,
                );
            }
            Message::SaveValidated(result) => {
                self.port_picking = false;
                match result {
                    Ok(path) => {
                        if is_larp {
                            self.save_directory = path;
                            self.status =
                                "Save do LarpCity selecionado para o próximo início.".into();
                            return Task::none();
                        }
                        let previous = self.config.clone();
                        self.config.save_data_directory = Some(PathBuf::from(&path));
                        match self.save() {
                            Ok(()) => {
                                self.save_directory = path;
                                self.status = "Save selecionado. O jogo lerá e gravará nessa pasta no próximo início.".into();
                            }
                            Err(error) => {
                                self.config = previous;
                                self.status = error;
                            }
                        }
                    }
                    Err(error) => self.status = format!("Save não selecionado: {error}"),
                }
            }
            _ => {}
        }
        Task::none()
    }
    pub(super) fn view_port_setup(&self) -> Element<'_, Message> {
        let is_larp = self.port == Port::LarpCity;
        let choose = button(self.localized_text("Escolher pasta"))
            .padding([10, 16])
            .style(theme::secondary_button);
        let choose = if self.port_picking {
            choose
        } else {
            choose.on_press(Message::BrowsePort)
        };
        let select = button(self.localized_text(if self.port_picking {
            "Verificando…"
        } else {
            "Usar esta instalação"
        }))
        .padding([12, 18])
        .style(theme::play_button);
        let select = if self.port_picking {
            select
        } else {
            select.on_press(Message::ValidatePort)
        };
        let back = button(self.localized_text("Voltar"))
            .padding([10, 16])
            .style(theme::secondary_button);
        let back = if self.port_picking {
            back
        } else {
            back.on_press(Message::CloseSettings)
        };
        let header = row![
            column![
                self.localized_text(if is_larp {
                    "LARPCITY / INSTALAÇÃO"
                } else {
                    "XMEM / INSTALAÇÃO"
                })
                .size(11)
                .color(theme::ACCENT_PURPLE),
                self.localized_text("Configurar este port").size(28)
            ]
            .spacing(6),
            Space::new().width(Length::Fill),
            back
        ]
        .align_y(Alignment::Center);
        let heading = if is_larp {
            "Já tem o LarpCity instalado?"
        } else {
            "Já tem o xmem instalado?"
        };
        let description = if is_larp {
            "Selecione a pasta LarpCity para Linux/Proton que contém bin/larp.exe e bin/fsr."
        } else {
            "Selecione a pasta da instalação do port que contém run.sh. Esta opção é para adicionar uma instalação manualmente; não é a pasta dos arquivos do jogo."
        };
        let placeholder = if is_larp {
            "Pasta da instalação do LarpCity"
        } else {
            "Pasta da instalação do xmem"
        };
        let card = container(
            column![
                self.localized_text(heading).size(20),
                self.localized_text(description)
                    .size(14)
                    .color(theme::TEXT_MUTED),
                row![
                    text_input(&self.translate(placeholder), &self.port_directory)
                        .on_input(Message::PortDirectory),
                    choose,
                ]
                .spacing(12)
                .align_y(Alignment::Center),
                select,
            ]
            .spacing(18),
        )
        .padding(22)
        .width(Length::Fill)
        .style(theme::card);
        let choose_save = button(self.localized_text("Escolher pasta"))
            .padding([10, 16])
            .style(theme::secondary_button);
        let use_save = button(self.localized_text("Usar este save"))
            .padding([12, 18])
            .style(theme::play_button);
        let (choose_save, use_save) = if self.port_picking {
            (choose_save, use_save)
        } else {
            (
                choose_save.on_press(Message::BrowseSave),
                use_save.on_press(Message::ValidateSave),
            )
        };
        let active_save = if is_larp {
            crate::core::larpcity::selected_save(std::path::Path::new(&self.root))
                .ok()
                .map(|p| format!("Pasta ativa de dados do save: {}", p.display()))
                .unwrap_or_default()
        } else {
            self.config
                .save_data_directory
                .as_ref()
                .map(|p| format!("Pasta ativa de dados do save: {}", p.display()))
                .unwrap_or_default()
        };
        let save_card = container(column![
            self.localized_text("Já tem um save do jogo?").size(20),
            self.localized_text(if is_larp { "Escolha a pasta data do LarpCity, a pasta com o ID do jogo ou sua pasta saves. Preserve as pastas de usuário, contêineres, manifest e arquivos de dados." } else { "Escolha a pasta data, a pasta com o ID do jogo ou sua pasta saves. Mantenha a estrutura original do XMEM com as pastas de usuário, contêineres e arquivos de dados." })
                .size(14).color(theme::TEXT_MUTED),
            row![text_input(&self.translate("Pasta do save existente"), &self.save_directory)
                .on_input(Message::SaveDirectory), choose_save].spacing(12).align_y(Alignment::Center),
            self.localized_text("O jogo passará a ler e gravar diretamente nessa pasta.").size(13).color(theme::TEXT_MUTED),
            use_save,
            self.localized_text(active_save).size(13).color(theme::TEXT_MUTED),
        ].spacing(18)).padding(22).width(Length::Fill).style(theme::card);
        container(scrollable(
            column![
                header,
                card,
                save_card,
                self.localized_text(
                    "Para baixar e instalar automaticamente, volte à tela do port e use Instalar."
                )
                .size(13)
                .color(theme::TEXT_MUTED),
                self.localized_text(&self.status).size(13)
            ]
            .spacing(24),
        ))
        .padding(28)
        .width(Length::Fill)
        .height(Length::Fill)
        .style(theme::app_root)
        .into()
    }
}
