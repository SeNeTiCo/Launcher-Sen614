use std::{
    collections::VecDeque,
    path::{Path, PathBuf},
    sync::mpsc::{self, Receiver},
    time::Duration,
};

use iced::{
    Alignment, Background, Border, Color, Element, Font, Length, Subscription, Task, Theme,
    widget::{Space, button, column, container, pick_list, row, scrollable, text, text_input},
};
use sen614_ui_kit::{cover, icons, input, music, theme};

use crate::{
    ports::{
        ConsoleProfile, larp_xmem as larp,
        xmem::{self, RunMode, StatusInfo, XmemConfig},
    },
    preflight::{self, Check, Report, ReportStatus},
};

const MAX_LOG_LINES: usize = 200;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Tab {
    Preflight,
    Xmem,
    LarpXmem,
}

impl Tab {
    const ALL: [Self; 3] = [Self::Preflight, Self::Xmem, Self::LarpXmem];

    fn step(self, action: input::NavAction) -> Self {
        let index = Self::ALL.iter().position(|tab| *tab == self).unwrap_or(0);
        let next = match action {
            input::NavAction::Left | input::NavAction::Up => {
                (index + Self::ALL.len() - 1) % Self::ALL.len()
            }
            input::NavAction::Right | input::NavAction::Down => (index + 1) % Self::ALL.len(),
            _ => index,
        };
        Self::ALL[next]
    }
}

struct FusionApp {
    music: music::Music,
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
    game_directory: Option<PathBuf>,
    settings_open: bool,
    settings_busy: bool,
    settings_status: String,
    settings_rx: Option<Receiver<Result<(String, String), String>>>,
    larp_status: Option<larp::StatusInfo>,
    larp_manual_input: String,
    larp_save_input: String,
    larp_console: ConsoleProfile,
    larp_advanced: bool,
    larp_busy: bool,
    larp_status_line: String,
    larp_logs: VecDeque<String>,
    larp_rx: Option<Receiver<LarpEvent>>,
    larp_confirm: Option<(Vec<String>, Vec<String>)>,
}

enum XmemEvent {
    Line(String),
    NeedConfirm {
        packages: Vec<String>,
        tools: Vec<String>,
    },
    Done(Result<String, String>),
}

enum LarpEvent {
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
    Nav(input::NavAction),
    GameInput(String),
    SaveInput(String),
    ValidateGame,
    SaveSaveDirectory,
    InstallXmem,
    ConfirmXmemInstall,
    CancelXmemInstall,
    PlayXmem,
    RollbackXmem,
    XmemConsole(ConsoleProfile),
    LarpManualInput(String),
    LarpSaveInput(String),
    LarpConsole(ConsoleProfile),
    LarpUseManual,
    LarpSaveSaveDirectory,
    LarpClearSave,
    ToggleLarpAdvanced,
    InstallLarp,
    ConfirmLarpInstall,
    CancelLarpInstall,
    PlayLarp,
    RollbackLarp,
    ToggleMusic,
    OpenSettings,
    CloseSettings,
    Close,
}

impl Default for FusionApp {
    fn default() -> Self {
        let status = xmem::status().ok();
        let config = status
            .as_ref()
            .and_then(|status| xmem::load_config(status).ok())
            .unwrap_or_default();
        let global_config = crate::settings::load().unwrap_or_default();
        let game_input = global_config
            .game_directory
            .as_ref()
            .map(|path| path.display().to_string())
            .unwrap_or_default();
        let game_directory = global_config.game_directory;
        let save_input = config
            .save_data_directory
            .as_ref()
            .map(|path| path.display().to_string())
            .unwrap_or_default();
        let mut app = Self {
            music: music::Music::default(),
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
            game_directory,
            settings_open: false,
            settings_busy: false,
            settings_status: String::new(),
            settings_rx: None,
            larp_status: larp::status().ok(),
            larp_manual_input: String::new(),
            larp_save_input: String::new(),
            larp_console: ConsoleProfile::SeriesX,
            larp_advanced: false,
            larp_busy: false,
            larp_status_line: String::new(),
            larp_logs: VecDeque::new(),
            larp_rx: None,
            larp_confirm: None,
        };
        app.refresh_larp();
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
    fn select_tab(&mut self, tab: Tab) {
        self.tab = tab;
        if tab == Tab::Xmem {
            self.refresh_xmem();
        } else if tab == Tab::LarpXmem {
            self.refresh_larp();
        }
    }

    fn handle_nav(&mut self, action: input::NavAction) -> Task<Message> {
        use input::NavAction;
        if self.xmem_confirm.is_some() {
            return match action {
                NavAction::Back => self.update(Message::CancelXmemInstall),
                NavAction::Confirm => self.update(Message::ConfirmXmemInstall),
                _ => Task::none(),
            };
        }
        if self.larp_confirm.is_some() {
            return match action {
                NavAction::Back => self.update(Message::CancelLarpInstall),
                NavAction::Confirm => self.update(Message::ConfirmLarpInstall),
                _ => Task::none(),
            };
        }
        if self.settings_open {
            return match action {
                NavAction::Back => self.update(Message::CloseSettings),
                _ => Task::none(),
            };
        }
        match action {
            NavAction::Left | NavAction::Up | NavAction::Right | NavAction::Down => {
                let next = self.tab.step(action);
                if next != self.tab {
                    self.select_tab(next);
                }
                Task::none()
            }
            NavAction::Back => {
                if self.tab != Tab::Preflight {
                    self.select_tab(Tab::Preflight);
                }
                Task::none()
            }
            NavAction::Confirm => self.confirm_selected_tab(),
        }
    }

    fn confirm_selected_tab(&mut self) -> Task<Message> {
        match self.tab {
            Tab::Preflight => {
                if !self.busy {
                    self.start_preflight();
                }
                Task::none()
            }
            Tab::Xmem => {
                if self.xmem_busy {
                    return Task::none();
                }
                if self.xmem_status.as_ref().is_some_and(StatusInfo::installed) {
                    if self.game_directory.is_some() {
                        self.update(Message::PlayXmem)
                    } else {
                        Task::none()
                    }
                } else {
                    self.update(Message::InstallXmem)
                }
            }
            Tab::LarpXmem => {
                if self.larp_busy {
                    return Task::none();
                }
                let Some(status) = &self.larp_status else {
                    return Task::none();
                };
                let installed = status.installed;
                let xmem_available = status.xmem_available();
                if !xmem_available {
                    return Task::none();
                }
                if installed {
                    if self.game_directory.is_some() {
                        self.update(Message::PlayLarp)
                    } else {
                        Task::none()
                    }
                } else {
                    self.update(Message::InstallLarp)
                }
            }
        }
    }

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

    fn game_path_text(&self) -> String {
        match &self.game_directory {
            Some(path) => format!("Pasta do jogo: {}", path.display()),
            None => "Pasta do jogo não configurada — abra Configurações no canto superior direito."
                .into(),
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

    fn refresh_larp(&mut self) {
        match larp::status() {
            Ok(status) => {
                if let Some(root) = &status.xmem_root
                    && let Ok(config) = larp::contract::load_configuration(root)
                {
                    self.larp_manual_input = config
                        .directory
                        .as_ref()
                        .map(|path| path.display().to_string())
                        .unwrap_or_default();
                    self.larp_save_input = config
                        .save_directory
                        .as_ref()
                        .map(|path| path.display().to_string())
                        .unwrap_or_default();
                    self.larp_console = config.console;
                }
                self.larp_status = Some(status);
            }
            Err(error) => {
                self.larp_status_line = format!("Erro ao consultar larp-xmem: {error}");
            }
        }
    }

    fn push_larp_log(&mut self, line: String) {
        for part in line.lines() {
            if self.larp_logs.len() >= MAX_LOG_LINES {
                self.larp_logs.pop_front();
            }
            self.larp_logs.push_back(part.chars().take(500).collect());
        }
    }

    fn start_larp_task<F>(&mut self, busy_label: &str, job: F)
    where
        F: FnOnce(&dyn Fn(&str), &mpsc::Sender<LarpEvent>) + Send + 'static,
    {
        if self.larp_busy {
            return;
        }
        let (tx, rx) = mpsc::channel();
        self.larp_rx = Some(rx);
        self.larp_busy = true;
        self.larp_status_line = busy_label.to_string();
        self.larp_logs.clear();
        std::thread::spawn(move || {
            let report = |line: &str| {
                let _ = tx.send(LarpEvent::Line(line.to_string()));
            };
            job(&report, &tx);
        });
    }

    fn start_larp_install(&mut self, authorized: bool) {
        self.start_larp_task(
            if authorized {
                "Instalando larp-xmem…"
            } else {
                "Verificando dependências do larp-xmem…"
            },
            move |report, tx| {
                if authorized {
                    let result = larp::install(true, report).map_err(|error| error.to_string());
                    let _ = tx.send(LarpEvent::Done(result));
                    return;
                }
                match larp::dependency_plan() {
                    Ok(plan) if !plan.supported => {
                        let _ = tx.send(LarpEvent::Done(Err(
                            "Distro não suportada para instalação automática de pacotes.".into(),
                        )));
                    }
                    Ok(plan)
                        if !plan.missing_packages.is_empty() || !plan.missing_tools.is_empty() =>
                    {
                        let _ = tx.send(LarpEvent::NeedConfirm {
                            packages: plan.missing_packages,
                            tools: plan.missing_tools,
                        });
                    }
                    Ok(_) => {
                        let result =
                            larp::install(false, report).map_err(|error| error.to_string());
                        let _ = tx.send(LarpEvent::Done(result));
                    }
                    Err(error) => {
                        let _ = tx.send(LarpEvent::Done(Err(error.to_string())));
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
                let settings_result = self.settings_rx.as_ref().and_then(|rx| rx.try_recv().ok());
                if let Some(result) = settings_result {
                    self.settings_rx = None;
                    self.settings_busy = false;
                    match result {
                        Ok((message, path)) => {
                            self.settings_status = message;
                            self.game_input = path;
                            self.game_directory = crate::settings::game_directory().ok().flatten();
                            self.refresh_xmem();
                            self.refresh_larp();
                        }
                        Err(error) => {
                            self.settings_status = format!("Erro: {error}");
                        }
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
                            self.refresh_larp();
                        }
                    }
                }
                let mut larp_events = Vec::new();
                if let Some(rx) = &self.larp_rx {
                    while let Ok(event) = rx.try_recv() {
                        larp_events.push(event);
                    }
                }
                for event in larp_events {
                    match event {
                        LarpEvent::Line(line) => {
                            self.larp_status_line = line.clone();
                            self.push_larp_log(line);
                        }
                        LarpEvent::NeedConfirm { packages, tools } => {
                            self.larp_rx = None;
                            self.larp_busy = false;
                            self.larp_status_line =
                                "Autorize a instalação dos pacotes necessários.".into();
                            self.larp_confirm = Some((packages, tools));
                        }
                        LarpEvent::Done(result) => {
                            self.larp_rx = None;
                            self.larp_busy = false;
                            match result {
                                Ok(message) => {
                                    self.larp_status_line = message.clone();
                                    self.push_larp_log(message);
                                }
                                Err(error) => {
                                    self.larp_status_line = format!("Erro: {error}");
                                    self.push_larp_log(format!("Erro: {error}"));
                                }
                            }
                            self.refresh_larp();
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
                self.select_tab(tab);
                Task::none()
            }
            Message::Nav(action) => self.handle_nav(action),
            Message::GameInput(value) => {
                self.game_input = value;
                Task::none()
            }
            Message::SaveInput(value) => {
                self.save_input = value;
                Task::none()
            }
            Message::ValidateGame => {
                if self.settings_busy {
                    return Task::none();
                }
                let input = self.game_input.trim().to_string();
                if input.is_empty() {
                    self.settings_status = "Informe a pasta do jogo.".into();
                    return Task::none();
                }
                let (tx, rx) = mpsc::channel();
                self.settings_rx = Some(rx);
                self.settings_busy = true;
                self.settings_status = "Validando pasta do jogo…".into();
                std::thread::spawn(move || {
                    let result = crate::settings::set_game_directory(Path::new(&input))
                        .map(|(game, _)| {
                            (
                                format!("Pasta do jogo validada (TitleId {:08X}).", game.title_id),
                                input.clone(),
                            )
                        })
                        .map_err(|error| error.to_string());
                    let _ = tx.send(result);
                });
                Task::none()
            }
            Message::SaveSaveDirectory => {
                let input = self.save_input.trim().to_string();
                let status = self.xmem_status.clone().unwrap_or_else(fallback_status);
                let global_game = self.game_directory.clone();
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
                            let game_dir = global_game.as_ref().ok_or_else(|| {
                                "Configure a pasta do jogo em Configurações antes de salvar os saves."
                                    .to_string()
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
            Message::OpenSettings => {
                if self.xmem_confirm.is_none() && self.larp_confirm.is_none() {
                    self.settings_open = true;
                    self.settings_status.clear();
                }
                Task::none()
            }
            Message::CloseSettings => {
                if !self.settings_busy {
                    self.settings_open = false;
                }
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
            Message::RollbackXmem => {
                self.start_xmem_task("Restaurando versão anterior do Xmem…", |report, tx| {
                    let result = xmem::rollback(report).map_err(|error| error.to_string());
                    let _ = tx.send(XmemEvent::Done(result));
                });
                Task::none()
            }
            Message::LarpManualInput(value) => {
                self.larp_manual_input = value;
                Task::none()
            }
            Message::LarpSaveInput(value) => {
                self.larp_save_input = value;
                Task::none()
            }
            Message::LarpUseManual => {
                let input = self.larp_manual_input.trim().to_string();
                if input.is_empty() {
                    self.larp_status_line = "Informe a pasta que contém o bin/larp.exe.".into();
                    return Task::none();
                }
                self.start_larp_task(
                    "Validando instalação manual do larp-xmem…",
                    move |_r, tx| {
                        let result = larp::select_manual(Path::new(&input))
                            .map(|package| {
                                format!("Instalação manual selecionada: {}", package.display())
                            })
                            .map_err(|error| error.to_string());
                        let _ = tx.send(LarpEvent::Done(result));
                    },
                );
                Task::none()
            }
            Message::LarpSaveSaveDirectory => {
                let input = self.larp_save_input.trim().to_string();
                if input.is_empty() {
                    self.larp_status_line =
                        "Informe uma pasta de saves ou use “Usar padrão”.".into();
                    return Task::none();
                }
                self.start_larp_task("Validando pasta de saves do larp-xmem…", move |_r, tx| {
                    let result = larp::select_save(Path::new(&input))
                        .map(|path| {
                            format!("Pasta de saves do larp-xmem salva: {}", path.display())
                        })
                        .map_err(|error| error.to_string());
                    let _ = tx.send(LarpEvent::Done(result));
                });
                Task::none()
            }
            Message::LarpClearSave => {
                self.start_larp_task("Restaurando saves padrão do larp-xmem…", |_r, tx| {
                    let result = larp::clear_save()
                        .map(|_| "Saves do larp-xmem voltaram ao padrão.".to_string())
                        .map_err(|error| error.to_string());
                    let _ = tx.send(LarpEvent::Done(result));
                });
                Task::none()
            }
            Message::ToggleLarpAdvanced => {
                self.larp_advanced = !self.larp_advanced;
                Task::none()
            }
            Message::XmemConsole(profile) => {
                if !self.xmem_busy {
                    match xmem::set_console(profile) {
                        Ok(config) => {
                            self.xmem_config = config;
                            self.xmem_status_line =
                                format!("Perfil do console salvo: {}.", profile.label());
                        }
                        Err(error) => {
                            self.xmem_status_line =
                                format!("Não foi possível salvar o perfil: {error}");
                        }
                    }
                }
                Task::none()
            }
            Message::LarpConsole(profile) => {
                if !self.larp_busy {
                    match larp::set_console(profile) {
                        Ok(_) => {
                            self.larp_console = profile;
                            self.larp_status_line =
                                format!("Perfil do console salvo: {}.", profile.label());
                        }
                        Err(error) => {
                            self.larp_status_line =
                                format!("Não foi possível salvar o perfil: {error}");
                        }
                    }
                }
                Task::none()
            }
            Message::InstallLarp => {
                self.start_larp_install(false);
                Task::none()
            }
            Message::ConfirmLarpInstall => {
                self.larp_confirm = None;
                self.start_larp_install(true);
                Task::none()
            }
            Message::CancelLarpInstall => {
                self.larp_confirm = None;
                self.larp_status_line = "Instalação do larp-xmem cancelada.".into();
                Task::none()
            }
            Message::PlayLarp => {
                self.start_larp_task(
                    "larp-xmem em execução (o Fusion aguarda o término)…",
                    |report, tx| {
                        let result = match larp::launch(report) {
                            Ok(outcome) => Ok(format!(
                                "larp-xmem terminou (sucesso={}). Log: {}",
                                outcome.success,
                                outcome.log.display()
                            )),
                            Err(error) => Err(error.to_string()),
                        };
                        let _ = tx.send(LarpEvent::Done(result));
                    },
                );
                Task::none()
            }
            Message::RollbackLarp => {
                self.start_larp_task(
                    "Restaurando versão anterior do larp-xmem…",
                    |report, tx| {
                        let result = larp::rollback(report).map_err(|error| error.to_string());
                        let _ = tx.send(LarpEvent::Done(result));
                    },
                );
                Task::none()
            }
            Message::ToggleMusic => {
                self.music.toggle();
                Task::none()
            }
            Message::Close => iced::exit(),
        }
    }

    fn subscription(&self) -> Subscription<Message> {
        Subscription::batch([
            iced::time::every(Duration::from_millis(150)).map(|_| Message::Tick),
            input::keyboard_subscription().map(Message::Nav),
            input::gamepad_subscription().map(Message::Nav),
        ])
    }

    fn view(&self) -> Element<'_, Message> {
        if let Some((packages, tools)) = &self.xmem_confirm {
            return self.view_confirm_xmem_install(packages, tools);
        }
        if let Some((packages, tools)) = &self.larp_confirm {
            return self.view_confirm_larp_install(packages, tools);
        }
        if self.settings_open {
            return self.view_settings();
        }
        let status = if self.tab == Tab::Preflight {
            self.report.as_ref().map(|report| report.status)
        } else {
            None
        };
        let status_label = match self.tab {
            Tab::Preflight => {
                if self.busy {
                    "VERIFICANDO"
                } else if let Some(status) = status {
                    status.label()
                } else {
                    "ERRO"
                }
            }
            Tab::Xmem => {
                if self.xmem_busy {
                    "TRABALHANDO"
                } else if self.xmem_status.as_ref().is_some_and(StatusInfo::installed) {
                    "XMEM PRONTO"
                } else {
                    "XMEM NÃO INSTALADO"
                }
            }
            Tab::LarpXmem => {
                if self.larp_busy {
                    "TRABALHANDO"
                } else if self
                    .larp_status
                    .as_ref()
                    .is_some_and(|status| status.installed)
                {
                    "LARP-XMEM PRONTO"
                } else if self
                    .larp_status
                    .as_ref()
                    .is_some_and(|status| !status.xmem_available())
                {
                    "XMEM AUSENTE"
                } else {
                    "LARP-XMEM NÃO INSTALADO"
                }
            }
        };
        let status_color = match status {
            Some(ReportStatus::Compatible) => theme::ACCENT_LIME,
            Some(ReportStatus::Missing) => theme::ACCENT_PURPLE,
            Some(ReportStatus::Unsupported) => Color::from_rgb(0.95, 0.38, 0.38),
            None => match self.tab {
                Tab::Xmem if self.xmem_status.as_ref().is_some_and(StatusInfo::installed) => {
                    theme::ACCENT_LIME
                }
                Tab::LarpXmem
                    if self
                        .larp_status
                        .as_ref()
                        .is_some_and(|status| status.installed) =>
                {
                    theme::ACCENT_LIME
                }
                _ => theme::TEXT_MUTED,
            },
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

        let settings_button = button(icons::label::<Message>(
            "settings",
            "Configurações".into(),
            12,
        ))
        .padding([8, 14])
        .style(theme::secondary_button)
        .on_press(Message::OpenSettings);
        let mute = button(
            container(icons::icon(if self.music.muted {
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
        let header = row![
            column![
                text("Sen614 Fusion").size(28).color(theme::TEXT_PRIMARY),
                text("Ports antigos e novos executados pelo modo adaptado do Sen614")
                    .size(13)
                    .color(theme::TEXT_MUTED),
            ]
            .spacing(4),
            Space::new().width(Length::Fill),
            mute,
            Space::new().width(8),
            badge,
            Space::new().width(8),
            settings_button,
        ]
        .align_y(Alignment::Center);
        let shelf = self.view_cover_rail();
        let mut content = column![].spacing(14).width(Length::Fill);
        content = match self.tab {
            Tab::Preflight => self.view_preflight(content),
            Tab::Xmem => self.view_xmem(content),
            Tab::LarpXmem => self.view_larp(content),
        };
        let close = button(text("Fechar").size(14))
            .padding([10, 16])
            .style(theme::secondary_button)
            .on_press(Message::Close);
        content = content.push(close);
        let layout = column![
            header,
            shelf,
            scrollable(content).width(Length::Fill).height(Length::Fill),
        ]
        .spacing(12)
        .width(Length::Fill)
        .height(Length::Fill);
        container(layout)
            .padding(24)
            .width(Length::Fill)
            .height(Length::Fill)
            .style(theme::app_root)
            .into()
    }

    fn view_cover_rail(&self) -> Element<'_, Message> {
        let system_visual: Element<'_, Message> = container(
            container(icons::icon_sized::<Message>("check", 42.0))
                .padding(18)
                .style(|_theme| container::Style {
                    border: Border {
                        color: theme::BORDER_SUBTLE,
                        width: 1.0,
                        radius: 36.0.into(),
                    },
                    ..Default::default()
                }),
        )
        .center_x(Length::Fixed(126.0))
        .center_y(Length::Fixed(168.0))
        .style(theme::terminal_box)
        .into();

        let xmem_installed = self.xmem_status.as_ref().is_some_and(StatusInfo::installed);
        let (xmem_subtitle, xmem_color) = if self.xmem_busy {
            ("Trabalhando…", theme::ACCENT_PURPLE)
        } else if xmem_installed {
            ("Pronto", theme::ACCENT_LIME)
        } else {
            ("Não instalado", theme::TEXT_MUTED)
        };
        let (larp_subtitle, larp_color) = if self.larp_busy {
            ("Trabalhando…", theme::ACCENT_PURPLE)
        } else if let Some(status) = &self.larp_status {
            if status.installed {
                ("Pronto", theme::ACCENT_LIME)
            } else if !status.xmem_available() {
                ("Xmem ausente", theme::TEXT_MUTED)
            } else {
                ("Não instalado", theme::TEXT_MUTED)
            }
        } else {
            ("Indisponível", theme::TEXT_MUTED)
        };

        let covers = row![
            nav_cover_card(
                Tab::Preflight,
                self.tab == Tab::Preflight,
                "Sistema",
                "Compatibilidade",
                theme::TEXT_MUTED,
                system_visual,
            ),
            nav_cover_card(
                Tab::Xmem,
                self.tab == Tab::Xmem,
                "Xmem",
                xmem_subtitle,
                xmem_color,
                cover::cover_image(Length::Fixed(126.0), Length::Fixed(168.0)),
            ),
            nav_cover_card(
                Tab::LarpXmem,
                self.tab == Tab::LarpXmem,
                "larp-xmem",
                larp_subtitle,
                larp_color,
                cover::cover_image(Length::Fixed(126.0), Length::Fixed(168.0)),
            ),
        ]
        .spacing(12);

        row![
            covers,
            Space::new().width(Length::Fill),
            column![
                text("Setas, mouse ou controle selecionam.")
                    .size(11)
                    .color(theme::TEXT_MUTED),
                text("Enter/A abre ou instala o port selecionado.")
                    .size(11)
                    .color(theme::TEXT_MUTED),
                text("Esc/B volta para Compatibilidade.")
                    .size(11)
                    .color(theme::TEXT_MUTED),
            ]
            .spacing(3)
            .align_x(Alignment::End),
        ]
        .align_y(Alignment::End)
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
        let game_configured = self.game_directory.is_some();

        let info = if installed {
            let game_color = if game_configured {
                theme::TEXT_PRIMARY
            } else {
                theme::ACCENT_PURPLE
            };
            column![
                text(format!(
                    "Xmem pronto — {}",
                    status.source.map(|source| source.label()).unwrap_or("")
                ))
                .size(17)
                .color(theme::ACCENT_LIME),
                text(self.game_path_text()).size(12).color(game_color),
                text("Resolução, qualidade e demais gráficos continuam no menu do próprio Xmem.")
                    .size(12)
                    .color(theme::TEXT_MUTED),
            ]
            .spacing(5)
        } else {
            column![
                text("Xmem não instalado").size(17).color(theme::TEXT_PRIMARY),
                text("A instalação nova usa a pasta própria do Fusion. Se existir uma instalação v1 válida, ela é adotada no lugar sem mover arquivos.")
                    .size(12)
                    .color(theme::TEXT_MUTED),
            ]
            .spacing(5)
        };
        body = body.push(
            container(info)
                .padding(16)
                .width(Length::Fill)
                .style(theme::card),
        );

        if installed {
            let save_input = text_input("Automático (padrão do Xmem)", &self.save_input)
                .padding(10)
                .on_input(Message::SaveInput);
            let save_saves = button(text("Salvar").size(13))
                .padding([10, 14])
                .style(theme::secondary_button);
            let save_saves = if idle {
                save_saves.on_press(Message::SaveSaveDirectory)
            } else {
                save_saves
            };
            let console = pick_list(
                ConsoleProfile::ALL,
                Some(self.xmem_config.console_profile()),
                Message::XmemConsole,
            )
            .font(Font::DEFAULT)
            .text_size(13)
            .padding([8, 12])
            .width(170)
            .style(theme::language_picker)
            .menu_style(theme::language_menu);
            let console_row = row![
                column![
                    text("Perfil do console")
                        .size(14)
                        .color(theme::TEXT_PRIMARY),
                    text("Series X é o padrão. Series S usa menos memória (6–12 GB de VRAM).")
                        .size(11)
                        .color(theme::TEXT_MUTED),
                ]
                .spacing(3)
                .width(Length::Fill),
                console,
            ]
            .spacing(12)
            .align_y(Alignment::Center);

            body = body.push(
                container(
                    column![
                        text("Configuração do Xmem")
                            .size(15)
                            .color(theme::TEXT_PRIMARY),
                        text("Pasta de saves (opcional — vazio usa o padrão do Xmem)")
                            .size(13)
                            .color(theme::TEXT_PRIMARY),
                        save_input,
                        save_saves,
                        console_row,
                    ]
                    .spacing(8),
                )
                .padding(16)
                .width(Length::Fill)
                .style(theme::card),
            );

            let play = button(text("Jogar (Xmem)").size(15))
                .padding([12, 18])
                .style(theme::play_button);
            let play = if idle && game_configured {
                play.on_press(Message::PlayXmem)
            } else {
                play
            };
            let rollback = button(text("Restaurar versão anterior").size(13))
                .padding([10, 14])
                .style(theme::secondary_button);
            let rollback = if idle && status.previous_commit.is_some() {
                rollback.on_press(Message::RollbackXmem)
            } else {
                rollback
            };
            let mut actions =
                column![row![play, abandoned_lock(), rollback].spacing(10)].spacing(6);
            if !game_configured {
                actions = actions.push(
                    text("Abra Configurações no canto superior direito e valide a pasta do jogo para liberar o botão Jogar.")
                        .size(12)
                        .color(theme::ACCENT_PURPLE),
                );
            }
            body = body.push(
                container(actions)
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
        body.push(
            container(column![log_content].spacing(8))
                .padding(16)
                .width(Length::Fill)
                .style(theme::card),
        )
    }

    fn view_larp<'a>(
        &'a self,
        mut body: iced::widget::Column<'a, Message>,
    ) -> iced::widget::Column<'a, Message> {
        let idle = !self.larp_busy;
        let game_configured = self.game_directory.is_some();
        if let Some(status) = &self.larp_status {
            if !status.xmem_available() {
                body = body.push(
                    container(
                        text("Instale ou adote o Xmem primeiro. O larp-xmem reutiliza o runtime e os componentes gráficos do Xmem.")
                            .size(14)
                            .color(theme::TEXT_PRIMARY),
                    )
                    .padding(16)
                    .width(Length::Fill)
                    .style(theme::card),
                );
            } else if status.installed {
                let source_text = if status.manual {
                    "Usando uma instalação manual do larp-xmem."
                } else if status.source == Some(xmem::Source::LegacyV1) {
                    "Usando a instalação já encontrada no computador."
                } else {
                    "Usando a instalação do Fusion."
                };
                let game_color = if game_configured {
                    theme::TEXT_PRIMARY
                } else {
                    theme::ACCENT_PURPLE
                };
                body = body.push(
                    container(
                        column![
                            text("larp-xmem pronto para jogar")
                                .size(17)
                                .color(theme::ACCENT_LIME),
                            text(source_text).size(12).color(theme::TEXT_MUTED),
                            text(self.game_path_text()).size(12).color(game_color),
                            text("Resolução, qualidade e demais gráficos continuam no menu do próprio larp-xmem.")
                                .size(12)
                                .color(theme::TEXT_MUTED),
                        ]
                        .spacing(5),
                    )
                    .padding(16)
                    .width(Length::Fill)
                    .style(theme::card),
                );

                let save_input =
                    text_input("Automático (padrão do larp-xmem)", &self.larp_save_input)
                        .padding(10)
                        .on_input(Message::LarpSaveInput);
                let save_saves = button(text("Salvar").size(13))
                    .padding([10, 14])
                    .style(theme::secondary_button);
                let save_saves = if idle && !self.larp_save_input.trim().is_empty() {
                    save_saves.on_press(Message::LarpSaveSaveDirectory)
                } else {
                    save_saves
                };
                let clear_saves = button(text("Usar padrão").size(13))
                    .padding([10, 14])
                    .style(theme::secondary_button);
                let clear_saves = if idle {
                    clear_saves.on_press(Message::LarpClearSave)
                } else {
                    clear_saves
                };

                let console = pick_list(
                    ConsoleProfile::ALL,
                    Some(self.larp_console),
                    Message::LarpConsole,
                )
                .font(Font::DEFAULT)
                .text_size(13)
                .padding([8, 12])
                .width(170)
                .style(theme::language_picker)
                .menu_style(theme::language_menu);

                body = body.push(
                    container(
                        column![
                            text("Configuração do larp-xmem")
                                .size(15)
                                .color(theme::TEXT_PRIMARY),
                            text("Pasta de saves (opcional)").size(13).color(theme::TEXT_PRIMARY),
                            save_input,
                            row![save_saves, clear_saves].spacing(8),
                            row![
                                column![
                                    text("Perfil do console")
                                        .size(14)
                                        .color(theme::TEXT_PRIMARY),
                                    text("Series X é o padrão. Series S usa menos memória (6–12 GB de VRAM).")
                                        .size(11)
                                        .color(theme::TEXT_MUTED),
                                ]
                                .spacing(3)
                                .width(Length::Fill),
                                console,
                            ]
                            .spacing(12)
                            .align_y(Alignment::Center),
                        ]
                        .spacing(8),
                    )
                    .padding(16)
                    .width(Length::Fill)
                    .style(theme::card),
                );

                let play = button(text("Jogar (larp-xmem)").size(15))
                    .padding([12, 18])
                    .style(theme::play_button);
                let play = if idle && game_configured {
                    play.on_press(Message::PlayLarp)
                } else {
                    play
                };
                let mut actions = column![row![play, abandoned_lock()].spacing(10)].spacing(6);
                if !game_configured {
                    actions = actions.push(
                        text("Abra Configurações no canto superior direito e valide a pasta do jogo para liberar o botão Jogar.")
                            .size(12)
                            .color(theme::ACCENT_PURPLE),
                    );
                }
                body = body.push(
                    container(actions)
                        .padding(16)
                        .width(Length::Fill)
                        .style(theme::card),
                );

                let advanced_toggle = button(
                    text(if self.larp_advanced {
                        "▾ Opções avançadas"
                    } else {
                        "▸ Opções avançadas"
                    })
                    .size(13),
                )
                .padding([8, 12])
                .style(theme::secondary_button)
                .on_press(Message::ToggleLarpAdvanced);
                body = body.push(container(advanced_toggle).width(Length::Fill));

                if self.larp_advanced {
                    let manual_input =
                        text_input("Pasta que contém bin/larp.exe", &self.larp_manual_input)
                            .padding(10)
                            .on_input(Message::LarpManualInput);
                    let use_manual = button(text("Usar esta instalação").size(13))
                        .padding([10, 14])
                        .style(theme::secondary_button);
                    let use_manual = if idle && !self.larp_manual_input.trim().is_empty() {
                        use_manual.on_press(Message::LarpUseManual)
                    } else {
                        use_manual
                    };
                    let mut advanced = column![
                        text("Outra instalação do larp-xmem (avançado)")
                            .size(14)
                            .color(theme::TEXT_PRIMARY),
                        text("Normalmente não é necessário: o Sen614 já encontrou o larp-xmem.")
                            .size(11)
                            .color(theme::TEXT_MUTED),
                        manual_input,
                        use_manual,
                    ]
                    .spacing(8);
                    if !status.manual && status.previous_version.is_some() {
                        let rollback = button(text("Restaurar versão anterior").size(13))
                            .padding([10, 14])
                            .style(theme::secondary_button);
                        let rollback = if idle {
                            rollback.on_press(Message::RollbackLarp)
                        } else {
                            rollback
                        };
                        advanced = advanced.push(rollback);
                    }
                    advanced = advanced
                        .push(
                            text("Detalhes técnicos")
                                .size(14)
                                .color(theme::TEXT_PRIMARY),
                        )
                        .push(
                            text(format!(
                                "Versão ativa: {} | Versão anterior: {}",
                                status.active_version.clone().unwrap_or_default(),
                                status
                                    .previous_version
                                    .clone()
                                    .unwrap_or_else(|| "nenhuma".into())
                            ))
                            .size(11)
                            .color(theme::TEXT_MUTED),
                        )
                        .push(
                            text(format!(
                                "Pacote: {}",
                                status
                                    .package
                                    .as_ref()
                                    .map(|path| path.display().to_string())
                                    .unwrap_or_default()
                            ))
                            .size(11)
                            .color(theme::TEXT_MUTED),
                        )
                        .push(
                            text(format!(
                                "Logs: {}",
                                xmem::logs_dir()
                                    .parent()
                                    .map(|path| path.join("larp_xmem").display().to_string())
                                    .unwrap_or_default()
                            ))
                            .size(11)
                            .color(theme::TEXT_MUTED),
                        );
                    body = body.push(
                        container(advanced)
                            .padding(16)
                            .width(Length::Fill)
                            .style(theme::card),
                    );
                }
            } else {
                let install = button(text("Instalar larp-xmem").size(15))
                    .padding([12, 18])
                    .style(theme::purple_button);
                let install = if idle {
                    install.on_press(Message::InstallLarp)
                } else {
                    install
                };
                body = body.push(
                    container(
                        column![
                            text("larp-xmem não instalado")
                                .size(17)
                                .color(theme::TEXT_PRIMARY),
                            text("O pacote oficial RC.4 será baixado, verificado (SHA-256), extraído e validado. A pasta do jogo é configurada em Configurações.")
                                .size(12)
                                .color(theme::TEXT_MUTED),
                            install,
                        ]
                        .spacing(10),
                    )
                    .padding(16)
                    .width(Length::Fill)
                    .style(theme::card),
                );
            }
        }

        let mut status_card =
            column![text("Status").size(14).color(theme::TEXT_PRIMARY)].spacing(6);
        let status_text = if !self.larp_status_line.is_empty() {
            self.larp_status_line.clone()
        } else if game_configured {
            "Tudo certo. Clique em Jogar para iniciar.".to_string()
        } else {
            "Configure a pasta do jogo em Configurações para liberar o botão Jogar.".to_string()
        };
        status_card = status_card.push(text(status_text).size(13).color(theme::TEXT_PRIMARY));
        if self.larp_advanced {
            let log_text = if self.larp_logs.is_empty() {
                "Sem linhas de log nesta sessão.".to_string()
            } else {
                self.larp_logs
                    .iter()
                    .cloned()
                    .collect::<Vec<_>>()
                    .join("\n")
            };
            status_card = status_card.push(text(log_text).size(12).color(theme::TEXT_MUTED));
        }
        body.push(
            container(status_card)
                .padding(16)
                .width(Length::Fill)
                .style(theme::card),
        )
    }

    fn view_settings<'a>(&'a self) -> Element<'a, Message> {
        let validate = button(text("Validar e salvar").size(14))
            .padding([10, 16])
            .style(theme::purple_button);
        let validate = if !self.settings_busy && !self.game_input.trim().is_empty() {
            validate.on_press(Message::ValidateGame)
        } else {
            validate
        };
        let close = button(text("Fechar").size(14))
            .padding([10, 14])
            .style(theme::secondary_button);
        let close = if self.settings_busy {
            close
        } else {
            close.on_press(Message::CloseSettings)
        };
        let status = if self.settings_status.is_empty() {
            "Informe a pasta que contém o jogo e clique em Validar e salvar.".to_string()
        } else {
            self.settings_status.clone()
        };
        let content = column![
            row![
                text("Configurações").size(22).color(theme::TEXT_PRIMARY),
                Space::new().width(Length::Fill),
                close,
            ]
            .align_y(Alignment::Center),
            text("Pasta do jogo").size(15).color(theme::TEXT_PRIMARY),
            text("Configuração global usada por todos os ports: Xmem, larp-xmem e futuros.")
                .size(12)
                .color(theme::TEXT_MUTED),
            text_input("Caminho da pasta do jogo", &self.game_input)
                .padding(10)
                .on_input(Message::GameInput),
            validate,
            text(status).size(13).color(theme::TEXT_PRIMARY),
            text("Cada port mantém a própria pasta de saves para evitar corrupção. Configure os saves na aba de cada port.")
                .size(11)
                .color(theme::TEXT_MUTED),
        ]
        .spacing(10);
        let modal = container(content)
            .padding(24)
            .max_width(720)
            .style(theme::modal_card);
        container(modal)
            .width(Length::Fill)
            .height(Length::Fill)
            .center_x(Length::Fill)
            .center_y(Length::Fill)
            .style(theme::app_root)
            .into()
    }

    fn view_confirm_larp_install<'a>(
        &self,
        packages: &[String],
        tools: &[String],
    ) -> Element<'a, Message> {
        let confirm = button(text("Autorizar e instalar").size(14))
            .padding([10, 16])
            .style(theme::purple_button)
            .on_press(Message::ConfirmLarpInstall);
        let cancel = button(text("Cancelar").size(14))
            .padding([10, 14])
            .style(theme::secondary_button)
            .on_press(Message::CancelLarpInstall);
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

fn nav_cover_card<'a>(
    tab: Tab,
    selected: bool,
    title: &'static str,
    subtitle: &'static str,
    subtitle_color: Color,
    visual: Element<'a, Message>,
) -> Element<'a, Message> {
    let title_color = if selected {
        theme::ACCENT_LIME
    } else {
        theme::TEXT_PRIMARY
    };
    button(
        column![
            visual,
            column![
                text(title).size(14).color(title_color),
                text(subtitle).size(10).color(subtitle_color),
            ]
            .spacing(2)
            .padding([5, 4])
            .width(Length::Fixed(126.0)),
        ]
        .spacing(2)
        .width(Length::Fixed(126.0)),
    )
    .padding(6)
    .style(theme::cover_card(selected))
    .on_press(Message::SelectTab(tab))
    .into()
}

fn abandoned_lock<'a>() -> Element<'a, Message> {
    let lock = container(icons::icon::<Message>("lock"))
        .padding(10)
        .style(|_theme| container::Style {
            background: Some(Background::Color(theme::BG_CARD_ALT)),
            border: Border {
                color: theme::BORDER_SUBTLE,
                width: 1.0,
                radius: 9.0.into(),
            },
            ..Default::default()
        });
    iced::widget::tooltip(
        lock,
        text("Abandonado").size(12).color(theme::TEXT_PRIMARY),
        iced::widget::tooltip::Position::Top,
    )
    .gap(6)
    .padding(8)
    .style(|_theme| container::Style {
        background: Some(Background::Color(theme::BG_CARD)),
        text_color: Some(theme::TEXT_PRIMARY),
        border: Border {
            color: theme::ACCENT_PURPLE,
            width: 1.0,
            radius: 8.0.into(),
        },
        ..Default::default()
    })
    .into()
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
    let _config = crate::settings::load()
        .map_err(|error| format!("Falha ao carregar configuração do Fusion: {error}"))?;
    iced::application(
        || {
            let mut app = FusionApp::default();
            app.music.start();
            app
        },
        FusionApp::update,
        FusionApp::view,
    )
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tabs_cycle_with_wraparound() {
        assert_eq!(Tab::Preflight.step(input::NavAction::Right), Tab::Xmem);
        assert_eq!(Tab::Xmem.step(input::NavAction::Right), Tab::LarpXmem);
        assert_eq!(Tab::LarpXmem.step(input::NavAction::Right), Tab::Preflight);
        assert_eq!(Tab::Preflight.step(input::NavAction::Left), Tab::LarpXmem);
        assert_eq!(
            Tab::Preflight.step(input::NavAction::Confirm),
            Tab::Preflight
        );
    }

    #[test]
    fn navigation_switches_cover_tabs_and_back_returns_to_system() {
        let mut app = FusionApp::default();
        let _ = app.update(Message::Nav(input::NavAction::Right));
        assert_eq!(app.tab, Tab::Xmem);
        let _ = app.update(Message::Nav(input::NavAction::Right));
        assert_eq!(app.tab, Tab::LarpXmem);
        let _ = app.update(Message::Nav(input::NavAction::Back));
        assert_eq!(app.tab, Tab::Preflight);
    }
}
