use super::*;
use iced::{
    Alignment, Element, Length,
    widget::{Space, button, column, container, row, scrollable, text_input},
};
impl App {
    pub(super) fn port_setup_update(&mut self, message: Message) -> Task<Message> {
        let language = self.config.language;
        match message {
            Message::OpenPortSetup => {
                self.settings_open = false;
                self.port_setup_open = true;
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
                                    "Selecionar instalação do xmem",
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
                    let result = crate::core::reference::validate_at(&path)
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
                                    "Selecionar pasta de save do XMEM",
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
                self.localized_text("XMEM / INSTALAÇÃO")
                    .size(11)
                    .color(theme::ACCENT_PURPLE),
                self.localized_text("Configurar este port").size(28)
            ]
            .spacing(6),
            Space::new().width(Length::Fill),
            back
        ]
        .align_y(Alignment::Center);
        let card=container(column![self.localized_text("Já tem o xmem instalado?").size(20),self.localized_text("Selecione a pasta da instalação do port que contém run.sh. Esta opção é para adicionar uma instalação manualmente; não é a pasta dos arquivos do jogo.").size(14).color(theme::TEXT_MUTED),row![text_input(&self.translate("Pasta da instalação do xmem"),&self.port_directory).on_input(Message::PortDirectory),choose].spacing(12).align_y(Alignment::Center),select].spacing(18)).padding(22).width(Length::Fill).style(theme::card);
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
        let active_save = self
            .config
            .save_data_directory
            .as_ref()
            .map(|p| format!("Pasta ativa de dados do save: {}", p.display()))
            .unwrap_or_default();
        let save_card = container(column![
            self.localized_text("Já tem um save do jogo?").size(20),
            self.localized_text("Escolha a pasta data, a pasta com o ID do jogo ou sua pasta saves. Mantenha a estrutura original do XMEM com as pastas de usuário, contêineres e arquivos de dados.")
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
