use std::{
    collections::VecDeque,
    path::Path,
    sync::mpsc::{self, Receiver},
    time::Duration,
};

use iced::{
    Alignment, Background, Border, Color, Element, Length, Subscription, Task, Theme,
    widget::{Space, button, column, container, row, scrollable, text, text_input},
};
use sen614_ui_kit::theme;

use crate::{
    ports::xmem::{self, RunMode, StatusInfo, XmemConfig},
    preflight::{self, Check, Report, ReportStatus},
};

const MAX_LOG_LINES: usize = 200;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Tab {
    Preflight,
    Xmem,
}

struct FusionApp {
    tab: Tab,
    report: Option<Report>,
    error: Option<String>,
    rx: Option<Receiver<Result<Report, String>>>,
    busy: bool,
    xmem_status: Option<StatusInfo>,
    xmem_config: XmemConfig,
    game_input: String,
    save_input: String,
    xmem_busy: bool,
    xmem_status_line: String,
    xmem_logs: VecDeque<String>,
    xmem_rx: Option<Receiver<XmemEvent>>,
    xmem_confirm: Option<(Vec<String>, Vec<String>)>,
}

enum XmemEvent {
    Line(String),
    NeedConfirm {
        packages: Vec<String>,
        tools: Vec<String>,
    },
    Done(Result<String, String>),
}

#[derive(Debug, Clone)]
enum Message {
    Tick,
    RefreshPreflight,
    SelectTab(Tab),
    GameInput(String),
    SaveInput(String),
    ValidateGame,
    SaveSaveDirectory,
    InstallXmem,
    ConfirmXmemInstall,
    CancelXmemInstall,
    PlayXmem,
    UpdateXmem,
    RollbackXmem,
    Close,
}

impl Default for FusionApp {
    fn default() -> Self {
        let status = xmem::status().ok();
        let config = status
            .as_ref()
            .and_then(|status| xmem::load_config(status).ok())
            .unwrap_or_default();
        let game_input = config
            .game_directory
            .as_ref()
            .map(|path| path.display().to_string())
            .unwrap_or_default();
        let save_input = config
            .save_data_directory
            .as_ref()
            .map(|path| path.display().to_string())
            .unwrap_or_default();
        let mut app = Self {
            tab: Tab::Preflight,
            report: None,
            error: None,
            rx: None,
            busy: false,
            xmem_status: status,
            xmem_config: config,
            game_input,
            save_input,
            xmem_busy: false,
            xmem_status_line: String::new(),
            xmem_logs: VecDeque::new(),
            xmem_rx: None,
            xmem_confirm: None,
        };
        app.start_preflight();
        app
    }
}

fn fallback_status() -> StatusInfo {
    StatusInfo {
        root: None,
        source: None,
        active_commit: None,
        previous_commit: None,
        checkout: None,
        config_path: xmem::config_path(),
    }
}

impl FusionApp {
    fn start_preflight(&mut self) {
        let (tx, rx) = mpsc::channel();
        self.report = None;
        self.error = None;
        self.rx = Some(rx);
        self.busy = true;
        std::thread::spawn(move || {
            let result = preflight::check_system().map_err(|error| error.to_string());
            let _ = tx.send(result);
        });
    }

    fn refresh_xmem(&mut self) {
        match xmem::status() {
            Ok(status) => {
                if let Ok(config) = xmem::load_config(&status) {
                    self.game_input = config
                        .game_directory
                        .as_ref()
                        .map(|path| path.display().to_string())
                        .unwrap_or_default();
                    self.save_input = config
                        .save_data_directory
                        .as_ref()
                        .map(|path| path.display().to_string())
                        .unwrap_or_default();
                    self.xmem_config = config;
                }
                self.xmem_status = Some(status);
            }
            Err(error) => {
                self.xmem_status_line = format!("Erro ao consultar Xmem: {error}");
            }
        }
    }

    fn push_xmem_log(&mut self, line: String) {
        for part in line.lines() {
            if self.xmem_logs.len() >= MAX_LOG_LINES {
                self.xmem_logs.pop_front();
            }
            self.xmem_logs.push_back(part.chars().take(500).collect());
        }
    }

    fn start_xmem_task<F>(&mut self, busy_label: &str, job: F)
    where
        F: FnOnce(&dyn Fn(&str), &mpsc::Sender<XmemEvent>) + Send + 'static,
    {
        if self.xmem_busy {
            return;
        }
        let (tx, rx) = mpsc::channel();
        self.xmem_rx = Some(rx);
        self.xmem_busy = true;
        self.xmem_status_line = busy_label.to_string();
        self.xmem_logs.clear();
        std::thread::spawn(move || {
            let report = |line: &str| {
                let _ = tx.send(XmemEvent::Line(line.to_string()));
            };
            job(&report, &tx);
        });
    }

    fn start_install(&mut self, authorized: bool) {
        self.start_xmem_task(
            if authorized {
                "Instalando Xmem…"
            } else {
                "Verificando dependências do Xmem…"
            },
            move |report, tx| {
                if authorized {
                    let result = xmem::install(true, report).map_err(|error| error.to_string());
                    let _ = tx.send(XmemEvent::Done(result));
                    return;
                }
                match xmem::dependency_plan() {
                    Ok(plan) if !plan.supported => {
                        let _ = tx.send(XmemEvent::Done(Err(
                            "Distro não suportada para instalação automática de pacotes.".into(),
                        )));
                    }
                    Ok(plan)
                        if !plan.missing_packages.is_empty() || !plan.missing_tools.is_empty() =>
                    {
                        let _ = tx.send(XmemEvent::NeedConfirm {
                            packages: plan.missing_packages,
                            tools: plan.missing_tools,
                        });
                    }
                    Ok(_) => {
                        let result =
                            xmem::install(false, report).map_err(|error| error.to_string());
                        let _ = tx.send(XmemEvent::Done(result));
                    }
                    Err(error) => {
                        let _ = tx.send(XmemEvent::Done(Err(error.to_string())));
                    }
                }
            },
        );
    }

    fn update(&mut self, message: Message) -> Task<Message> {
        match message {
            Message::Tick => {
                if let Some(rx) = &self.rx
                    && let Ok(result) = rx.try_recv()
                {
                    self.rx = None;
                    self.busy = false;
                    match result {
                        Ok(report) => self.report = Some(report),
                        Err(error) => self.error = Some(error),
                    }
                }
                let mut events = Vec::new();
                if let Some(rx) = &self.xmem_rx {
                    while let Ok(event) = rx.try_recv() {
                        events.push(event);
                    }
                }
                for event in events {
                    match event {
                        XmemEvent::Line(line) => {
                            self.xmem_status_line = line.clone();
                            self.push_xmem_log(line);
                        }
                        XmemEvent::NeedConfirm { packages, tools } => {
                            self.xmem_rx = None;
                            self.xmem_busy = false;
                            self.xmem_status_line =
                                "Autorize a instalação dos pacotes necessários.".into();
                            self.xmem_confirm = Some((packages, tools));
                        }
                        XmemEvent::Done(result) => {
                            self.xmem_rx = None;
                            self.xmem_busy = false;
                            match result {
                                Ok(message) => {
                                    self.xmem_status_line = message.clone();
                                    self.push_xmem_log(message);
                                }
                                Err(error) => {
                                    self.xmem_status_line = format!("Erro: {error}");
                                    self.push_xmem_log(format!("Erro: {error}"));
                                }
                            }
                            self.refresh_xmem();
                        }
                    }
                }
                Task::none()
            }
            Message::RefreshPreflight => {
                if !self.busy {
                    self.start_preflight();
                }
                Task::none()
            }
            Message::SelectTab(tab) => {
                self.tab = tab;
                if tab == Tab::Xmem {
                    self.refresh_xmem();
                }
                Task::none()
            }
            Message::GameInput(value) => {
                self.game_input = value;
                Task::none()
            }
            Message::SaveInput(value) => {
                self.save_input = value;
                Task::none()
            }
            Message::ValidateGame => {
                let input = self.game_input.trim().to_string();
                self.start_xmem_task("Validando pasta do jogo…", move |_report, tx| {
                    let result = xmem::select_game(Path::new(&input))
                        .map(|(game, _)| {
                            format!("Pasta do jogo validada (TitleId {:08X}).", game.title_id)
                        })
                        .map_err(|error| error.to_string());
                    let _ = tx.send(XmemEvent::Done(result));
                });
                Task::none()
            }
            Message::SaveSaveDirectory => {
                let input = self.save_input.trim().to_string();
                let status = self.xmem_status.clone().unwrap_or_else(fallback_status);
                self.start_xmem_task("Validando pasta de saves…", move |_report, tx| {
                    let result = (|| {
                        let mut config =
                            xmem::load_config(&status).map_err(|error| error.to_string())?;
                        let value = if input.is_empty() {
                            None
                        } else {
                            Some(std::path::PathBuf::from(&input))
                        };
                        if let Some(path) = &value {
                            let game_dir = config.game_directory.as_ref().ok_or_else(|| {
                                "Valide a pasta do jogo antes de salvar os saves.".to_string()
                            })?;
                            let game = crate::ports::xmem::game::validate(game_dir)
                                .map_err(|error| error.to_string())?;
                            crate::ports::xmem::saves::validate(path, game.title_id)
                                .map_err(|error| error.to_string())?;
                        }
                        config.save_data_directory = value;
                        config.validate().map_err(|error| error.to_string())?;
                        xmem::save_config(&config).map_err(|error| error.to_string())?;
                        Ok::<_, String>("Pasta de saves salva.".into())
                    })()
                    .map_err(|error: String| error);
                    let _ = tx.send(XmemEvent::Done(result));
                });
                Task::none()
            }
            Message::InstallXmem => {
                self.start_install(false);
                Task::none()
            }
            Message::ConfirmXmemInstall => {
                self.xmem_confirm = None;
                self.start_install(true);
                Task::none()
            }
            Message::CancelXmemInstall => {
                self.xmem_confirm = None;
                self.xmem_status_line = "Instalação cancelada.".into();
                Task::none()
            }
            Message::PlayXmem => {
                self.start_xmem_task(
                    "Xmem em execução (o Fusion aguarda o término)…",
                    |report, tx| {
                        let result = match xmem::launch(RunMode::Play, report) {
                            Ok(outcome) => Ok(format!(
                                "Xmem terminou (sucesso={}). Log: {}",
                                outcome.success,
                                outcome.log.display()
                            )),
                            Err(error) => Err(error.to_string()),
                        };
                        let _ = tx.send(XmemEvent::Done(result));
                    },
                );
                Task::none()
            }
            Message::UpdateXmem => {
                self.start_xmem_task("Atualizando Xmem…", |report, tx| {
                    let result = xmem::update_from_main(report).map_err(|error| error.to_string());
                    let _ = tx.send(XmemEvent::Done(result));
                });
                Task::none()
            }
            Message::RollbackXmem => {
                self.start_xmem_task("Restaurando versão anterior do Xmem…", |report, tx| {
                    let result = xmem::rollback(report).map_err(|error| error.to_string());
                    let _ = tx.send(XmemEvent::Done(result));
                });
                Task::none()
            }
            Message::Close => iced::exit(),
        }
    }

    fn subscription(&self) -> Subscription<Message> {
        iced::time::every(Duration::from_millis(150)).map(|_| Message::Tick)
    }

    fn view(&self) -> Element<'_, Message> {
        if let Some((packages, tools)) = &self.xmem_confirm {
            return self.view_confirm_xmem_install(packages, tools);
        }
        let status = if self.tab == Tab::Preflight {
            self.report.as_ref().map(|report| report.status)
        } else {
            None
        };
        let status_label = if self.tab == Tab::Preflight {
            if self.busy {
                "VERIFICANDO"
            } else if let Some(status) = status {
                status.label()
            } else {
                "ERRO"
            }
        } else if self.xmem_busy {
            "TRABALHANDO"
        } else if self.xmem_status.as_ref().is_some_and(StatusInfo::installed) {
            "XMEM PRONTO"
        } else {
            "XMEM NÃO INSTALADO"
        };
        let status_color = match status {
            Some(ReportStatus::Compatible) => theme::ACCENT_LIME,
            Some(ReportStatus::Missing) => theme::ACCENT_PURPLE,
            Some(ReportStatus::Unsupported) => Color::from_rgb(0.95, 0.38, 0.38),
            None => {
                if self.tab == Tab::Xmem
                    && self.xmem_status.as_ref().is_some_and(StatusInfo::installed)
                {
                    theme::ACCENT_LIME
                } else {
                    theme::TEXT_MUTED
                }
            }
        };
        let badge = container(text(status_label).size(11).color(theme::TEXT_DARK))
            .padding([5, 10])
            .style(move |_theme| container::Style {
                background: Some(Background::Color(status_color)),
                border: Border {
                    radius: 8.0.into(),
                    ..Default::default()
                },
                ..Default::default()
            });

        let tab_button = |label: &'static str, target: Tab| {
            button(text(label).size(13))
                .padding([8, 14])
                .style(move |_theme, status| {
                    let mut style = theme::secondary_button(_theme, status);
                    if self.tab == target {
                        style.border.color = theme::ACCENT_PURPLE;
                        style.border.width = 1.5;
                    }
                    style
                })
                .on_press(Message::SelectTab(target))
        };
        let header = row![
            column![
                text("Sen614 Fusion").size(28).color(theme::TEXT_PRIMARY),
                text("Ports antigos e adaptadores experimentais")
                    .size(13)
                    .color(theme::TEXT_MUTED),
            ]
            .spacing(4),
            Space::new().width(Length::Fill),
            badge,
        ]
        .align_y(Alignment::Center);
        let tabs = row![
            tab_button("Compatibilidade", Tab::Preflight),
            tab_button("Xmem", Tab::Xmem),
        ]
        .spacing(8);
        let mut body = column![header, tabs].spacing(14).width(Length::Fill);
        body = match self.tab {
            Tab::Preflight => self.view_preflight(body),
            Tab::Xmem => self.view_xmem(body),
        };
        let close = button(text("Fechar").size(14))
            .padding([10, 16])
            .style(theme::secondary_button)
            .on_press(Message::Close);
        body = body.push(close);
        container(scrollable(body).width(Length::Fill).height(Length::Fill))
            .padding(24)
            .width(Length::Fill)
            .height(Length::Fill)
            .style(theme::app_root)
            .into()
    }

    fn view_preflight<'a>(
        &'a self,
        mut body: iced::widget::Column<'a, Message>,
    ) -> iced::widget::Column<'a, Message> {
        if self.busy {
            body = body.push(
                container(
                    text("Verificando compatibilidade do sistema no host…")
                        .size(15)
                        .color(theme::TEXT_PRIMARY),
                )
                .padding(18)
                .width(Length::Fill)
                .style(theme::card),
            );
        } else if let Some(error) = &self.error {
            body = body.push(
                container(
                    text(format!("Não foi possível concluir o preflight: {error}"))
                        .size(14)
                        .color(Color::from_rgb(0.95, 0.45, 0.45)),
                )
                .padding(18)
                .width(Length::Fill)
                .style(theme::card),
            );
        } else if let Some(report) = &self.report {
            body = self.view_report(body, report);
        }
        let refresh = button(text("Verificar novamente").size(14))
            .padding([10, 16])
            .style(theme::purple_button);
        let refresh = if self.busy {
            refresh
        } else {
            refresh.on_press(Message::RefreshPreflight)
        };
        body.push(refresh)
    }

    fn view_report<'a>(
        &self,
        mut body: iced::widget::Column<'a, Message>,
        report: &'a Report,
    ) -> iced::widget::Column<'a, Message> {
        body = body.push(
            container(
                column![
                    text(format!("Sistema: {}", report.distro))
                        .size(15)
                        .color(theme::TEXT_PRIMARY),
                    text("Esta tela apenas verifica o ambiente. Nada foi instalado ou alterado.")
                        .size(12)
                        .color(theme::TEXT_MUTED),
                ]
                .spacing(4),
            )
            .padding(16)
            .width(Length::Fill)
            .style(theme::card),
        );
        let mut checks = column![].spacing(8);
        for Check { label, ok, detail } in &report.checks {
            let marker = if *ok { "OK" } else { "!" };
            let marker_color = if *ok {
                theme::ACCENT_LIME
            } else {
                theme::ACCENT_PURPLE
            };
            let marker_box = container(text(marker).size(11).color(marker_color))
                .padding([3, 7])
                .style(|_theme| container::Style {
                    border: Border {
                        color: theme::BORDER_SUBTLE,
                        width: 1.0,
                        radius: 6.0.into(),
                    },
                    ..Default::default()
                });
            checks = checks.push(
                row![
                    marker_box,
                    column![
                        text(label).size(14).color(theme::TEXT_PRIMARY),
                        text(detail).size(12).color(theme::TEXT_MUTED),
                    ]
                    .spacing(2)
                    .width(Length::Fill),
                ]
                .spacing(10)
                .align_y(Alignment::Center),
            );
        }
        body = body.push(
            container(checks)
                .padding(16)
                .width(Length::Fill)
                .style(theme::card),
        );
        if !report.unsupported.is_empty() {
            body = body.push(detail_card(
                "Não suportado".to_string(),
                &report.unsupported,
                Color::from_rgb(0.95, 0.45, 0.45),
            ));
        }
        if !report.missing_packages.is_empty() {
            body = body.push(detail_card(
                format!("Pacotes ausentes ({})", report.missing_packages.len()),
                &report.missing_packages,
                theme::TEXT_PRIMARY,
            ));
        }
        if !report.missing_commands.is_empty() {
            body = body.push(detail_card(
                "Comandos ausentes no host".to_string(),
                &report.missing_commands,
                theme::TEXT_PRIMARY,
            ));
        }
        if !report.missing_pkg_config.is_empty() {
            body = body.push(detail_card(
                "Bibliotecas/versões mínimas ausentes".to_string(),
                &report.missing_pkg_config,
                theme::TEXT_PRIMARY,
            ));
        }
        if !report.warnings.is_empty() {
            body = body.push(detail_card(
                "Avisos".to_string(),
                &report.warnings,
                theme::TEXT_MUTED,
            ));
        }
        body
    }

    fn view_xmem<'a>(
        &'a self,
        mut body: iced::widget::Column<'a, Message>,
    ) -> iced::widget::Column<'a, Message> {
        let status = self.xmem_status.clone().unwrap_or_else(fallback_status);
        let installed = status.installed();
        let idle = !self.xmem_busy;

        let mut info = column![].spacing(5);
        if installed {
            info = info
                .push(
                    text(format!(
                        "Xmem pronto — {}",
                        status.source.map(|source| source.label()).unwrap_or("")
                    ))
                    .size(17)
                    .color(theme::ACCENT_LIME),
                )
                .push(
                    text(format!(
                        "Commit ativo: {}",
                        status.active_commit.clone().unwrap_or_default()
                    ))
                    .size(12)
                    .color(theme::TEXT_MUTED),
                )
                .push(
                    text(format!(
                        "Versão anterior: {}",
                        status
                            .previous_commit
                            .clone()
                            .unwrap_or_else(|| "nenhuma".into())
                    ))
                    .size(12)
                    .color(theme::TEXT_MUTED),
                )
                .push(
                    text(format!(
                        "Raiz em uso: {}",
                        status
                            .root
                            .as_ref()
                            .map(|path| path.display().to_string())
                            .unwrap_or_default()
                    ))
                    .size(11)
                    .color(theme::TEXT_MUTED),
                );
        } else {
            info = info
                .push(
                    text("Xmem não instalado")
                        .size(17)
                        .color(theme::TEXT_PRIMARY),
                )
                .push(
                    text("A instalação nova usa a pasta própria do Fusion. Se existir uma instalação v1 válida, ela é adotada no lugar sem mover arquivos.")
                        .size(12)
                        .color(theme::TEXT_MUTED),
                );
        }
        body = body.push(
            container(info)
                .padding(16)
                .width(Length::Fill)
                .style(theme::card),
        );

        if installed {
            let game_input = text_input("Caminho da pasta do jogo", &self.game_input)
                .padding(10)
                .on_input(Message::GameInput);
            let validate_game = button(text("Validar e salvar jogo").size(13))
                .padding([10, 14])
                .style(theme::purple_button);
            let validate_game = if idle {
                validate_game.on_press(Message::ValidateGame)
            } else {
                validate_game
            };
            let save_input = text_input(
                "Pasta de saves (opcional; vazio usa o padrão do Xmem)",
                &self.save_input,
            )
            .padding(10)
            .on_input(Message::SaveInput);
            let save_saves = button(text("Salvar pasta de saves").size(13))
                .padding([10, 14])
                .style(theme::secondary_button);
            let save_saves = if idle {
                save_saves.on_press(Message::SaveSaveDirectory)
            } else {
                save_saves
            };
            let paths = container(
                column![
                    text("Pastas do Xmem").size(15).color(theme::TEXT_PRIMARY),
                    game_input,
                    validate_game,
                    save_input,
                    save_saves,
                ]
                .spacing(8),
            )
            .padding(16)
            .width(Length::Fill)
            .style(theme::card);
            body = body.push(paths);

            let play = button(text("Jogar (Xmem)").size(15))
                .padding([12, 18])
                .style(theme::play_button);
            let play = if idle {
                play.on_press(Message::PlayXmem)
            } else {
                play
            };
            let update = button(text("Atualizar pela main").size(13))
                .padding([10, 14])
                .style(theme::purple_button);
            let update = if idle {
                update.on_press(Message::UpdateXmem)
            } else {
                update
            };
            let rollback = button(text("Restaurar versão anterior").size(13))
                .padding([10, 14])
                .style(theme::secondary_button);
            let rollback = if idle && status.previous_commit.is_some() {
                rollback.on_press(Message::RollbackXmem)
            } else {
                rollback
            };
            body = body.push(
                container(row![play, update, rollback].spacing(10))
                    .padding(16)
                    .width(Length::Fill)
                    .style(theme::card),
            );
        } else {
            let install = button(text("Instalar Xmem").size(15))
                .padding([12, 18])
                .style(theme::purple_button);
            let install = if idle {
                install.on_press(Message::InstallXmem)
            } else {
                install
            };
            body = body.push(
                container(install)
                    .padding(16)
                    .width(Length::Fill)
                    .style(theme::card),
            );
        }

        let mut log_content =
            column![text("Status e log").size(14).color(theme::TEXT_PRIMARY)].spacing(8);
        if !self.xmem_status_line.is_empty() {
            log_content = log_content.push(
                text(&self.xmem_status_line)
                    .size(13)
                    .color(theme::TEXT_PRIMARY),
            );
        }
        let log_text = if self.xmem_logs.is_empty() {
            "Os detalhes das operações do Xmem aparecem aqui.".to_string()
        } else {
            self.xmem_logs
                .iter()
                .cloned()
                .collect::<Vec<_>>()
                .join("\n")
        };
        log_content = log_content.push(text(log_text).size(12).color(theme::TEXT_MUTED));
        body = body.push(
            container(column![log_content].spacing(8))
                .padding(16)
                .width(Length::Fill)
                .style(theme::card),
        );
        body
    }

    fn view_confirm_xmem_install<'a>(
        &self,
        packages: &[String],
        tools: &[String],
    ) -> Element<'a, Message> {
        let confirm = button(text("Autorizar e instalar").size(14))
            .padding([10, 16])
            .style(theme::purple_button)
            .on_press(Message::ConfirmXmemInstall);
        let cancel = button(text("Cancelar").size(14))
            .padding([10, 14])
            .style(theme::secondary_button)
            .on_press(Message::CancelXmemInstall);
        let mut content = column![
            text("O que falta instalar")
                .size(22)
                .color(theme::TEXT_PRIMARY),
            text("O sistema pedirá sua senha (Polkit) para instalar pacotes no host:")
                .size(14)
                .color(theme::TEXT_MUTED),
        ]
        .spacing(12);
        if !packages.is_empty() {
            content = content.push(
                text("Pacotes do sistema")
                    .size(15)
                    .color(theme::TEXT_PRIMARY),
            );
            content = content.push(
                text(packages.join(", "))
                    .size(12)
                    .color(theme::TEXT_PRIMARY),
            );
        }
        if !tools.is_empty() {
            content = content.push(text("Ferramentas").size(15).color(theme::TEXT_PRIMARY));
            content = content.push(text(tools.join(", ")).size(12).color(theme::TEXT_PRIMARY));
        }
        content = content.push(row![confirm, cancel].spacing(10));
        let modal = container(content)
            .padding(24)
            .max_width(700)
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

fn detail_card<'a>(title: String, items: &'a [String], item_color: Color) -> Element<'a, Message> {
    let mut content = column![text(title).size(15).color(theme::TEXT_PRIMARY)].spacing(8);
    for item in items {
        content = content.push(text(format!("• {item}")).size(12).color(item_color));
    }
    container(content)
        .padding(16)
        .width(Length::Fill)
        .style(theme::card)
        .into()
}

pub fn run() -> Result<(), String> {
    let _config = crate::config::load_or_init(&crate::paths::config_path())
        .map_err(|error| format!("Falha ao carregar configuração do Fusion: {error}"))?;
    iced::application(FusionApp::default, FusionApp::update, FusionApp::view)
        .title("Sen614 Fusion — Experimental")
        .theme(Theme::TokyoNight)
        .subscription(FusionApp::subscription)
        .window(iced::window::Settings {
            platform_specific: iced::window::settings::PlatformSpecific {
                application_id: "sen614-fusion".into(),
                ..Default::default()
            },
            icon: iced::window::icon::from_file_data(sen614_ui_kit::APP_ICON, None).ok(),
            ..Default::default()
        })
        .window_size((900, 760))
        .run()
        .map_err(|error| error.to_string())
}
