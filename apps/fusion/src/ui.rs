#[cfg(feature = "devtools")]
mod devtools;

use std::{
    collections::VecDeque,
    path::{Path, PathBuf},
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
        mpsc::{self, Receiver},
    },
    time::Duration,
};

use iced::{
    Alignment, Background, Border, Color, Element, Font, Length, Subscription, Task, Theme,
    widget::{Space, button, column, container, pick_list, row, scrollable, text, text_input},
};
use sen614_manager::ui::{ConfirmDialog, ManagerMessage, ManagerState};
use sen614_ui_kit::{cover, icons, input, music, progress, theme, transition};

use crate::{
    ports::{
        ConsoleProfile, larp_more_better as lmb, larp_xmem as larp,
        xmem::{self, RunMode, StatusInfo, XmemConfig},
    },
    preflight::{self, Check, Report, ReportStatus},
};

const MAX_LOG_LINES: usize = 200;
const MAX_TERMINAL_LINES: usize = 400;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Tab {
    Preflight,
    Xmem,
    LarpXmem,
    LarpMoreBetter,
}

impl Tab {
    const PORTS: [Self; 1] = [Self::LarpMoreBetter];

    fn is_port(self) -> bool {
        matches!(self, Self::LarpMoreBetter)
    }

    fn step(self, action: input::NavAction) -> Self {
        let Some(index) = Self::PORTS.iter().position(|tab| *tab == self) else {
            return self;
        };
        let next = match action {
            input::NavAction::Left | input::NavAction::Up => {
                (index + Self::PORTS.len() - 1) % Self::PORTS.len()
            }
            input::NavAction::Right | input::NavAction::Down => (index + 1) % Self::PORTS.len(),
            _ => return self,
        };
        Self::PORTS[next]
    }
}

struct FusionApp {
    music: music::Music,
    music_enabled: bool,
    language: crate::i18n::Language,
    transition: transition::Transition,
    tab: Tab,
    last_port: Tab,
    config_open: bool,
    log_open: bool,
    window_focused: bool,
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
    xmem_progress: progress::InstallProgress,
    xmem_rx: Option<Receiver<XmemEvent>>,
    xmem_confirm: Option<(Vec<String>, Vec<String>)>,
    game_directory: Option<PathBuf>,
    settings_open: bool,
    settings_busy: bool,
    game_legal_confirm: bool,
    settings_status: String,
    settings_rx: Option<Receiver<Result<(String, String), String>>>,
    larp_status: Option<larp::StatusInfo>,
    larp_manual_input: String,
    larp_save_input: String,
    larp_save_current: Option<PathBuf>,
    larp_console: ConsoleProfile,
    larp_advanced: bool,
    larp_busy: bool,
    larp_status_line: String,
    larp_logs: VecDeque<String>,
    larp_progress: progress::InstallProgress,
    larp_rx: Option<Receiver<LarpEvent>>,
    larp_confirm: Option<(Vec<String>, Vec<String>)>,
    larp_confirm_play: bool,
    lmb_status: Option<lmb::StatusInfo>,
    lmb_manual_input: String,
    lmb_save_input: String,
    lmb_save_current: Option<PathBuf>,
    lmb_console: ConsoleProfile,
    lmb_skip_intro: bool,
    lmb_advanced: bool,
    lmb_busy: bool,
    lmb_status_line: String,
    lmb_logs: VecDeque<String>,
    lmb_progress: progress::InstallProgress,
    lmb_rx: Option<Receiver<LmbEvent>>,
    lmb_confirm: Option<(Vec<String>, Vec<String>)>,
    lmb_confirm_play: bool,
    lmb_playing: bool,
    lmb_cancelling: bool,
    lmb_cancel: Option<Arc<AtomicBool>>,
    lmb_terminal_lines: VecDeque<String>,
    lmb_terminal_text: String,
    lmb_terminal_dirty: bool,
    picker_busy: bool,
    picker_rx: Option<Receiver<PickerEvent>>,
    manager: ManagerState,
    manager_rx: Option<Receiver<ManagerEvent>>,
}

enum ManagerEvent {
    Inventory(sen614_manager::inventory::Inventory),
    Picker(Result<Option<PathBuf>, String>),
    ActionDone(Result<String, String>),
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

enum LmbEvent {
    Playing,
    Line(String),
    NeedConfirm {
        packages: Vec<String>,
        tools: Vec<String>,
    },
    Done(Result<String, String>),
}

#[derive(Debug, Clone, Copy)]
enum PickerTarget {
    Game,
    LmbSave,
    LmbManual,
    LarpSave,
    LarpManual,
}

struct PickerEvent {
    target: PickerTarget,
    result: Result<Option<PathBuf>, String>,
}

#[derive(Debug, Clone)]
enum Message {
    Tick,
    AnimTick,
    RefreshPreflight,
    SelectTab(Tab),
    Nav(input::NavAction),
    WindowFocus(bool),
    ToggleConfig,
    ToggleLog,
    GameInput(String),
    SaveInput(String),
    ValidateGame,
    ConfirmGameLegal,
    CancelGameLegal,
    SaveSaveDirectory,
    InstallXmem,
    ConfirmXmemInstall,
    CancelXmemInstall,
    PlayXmem,
    RollbackXmem,
    XmemConsole(ConsoleProfile),
    LarpManualInput(String),
    LarpSaveInput(String),
    LarpBrowseSave,
    LarpBrowseManual,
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
    LmbManualInput(String),
    LmbSaveInput(String),
    LmbBrowseSave,
    LmbBrowseManual,
    LmbConsole(ConsoleProfile),
    LmbSkipIntro(bool),
    LmbUseManual,
    LmbSaveSaveDirectory,
    LmbClearSave,
    ToggleLmbAdvanced,
    InstallLmb,
    ConfirmLmbInstall,
    CancelLmbInstall,
    PlayLmb,
    StopLmbGame,
    UpdateLmb,
    RollbackLmb,
    CopyLmbLog,
    OpenLmbLogsFolder,
    Language(crate::i18n::Language),
    ToggleMusic,
    OpenSettings,
    CloseSettings,
    BrowseGame,
    OpenManager,
    Manager(ManagerMessage),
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
        let language = global_config.language;
        let game_directory = global_config.game_directory;
        let save_input = config
            .save_data_directory
            .as_ref()
            .map(|path| path.display().to_string())
            .unwrap_or_default();
        let mut app = Self {
            music: music::Music::default(),
            music_enabled: true,
            language,
            transition: transition::Transition::default(),
            tab: Tab::LarpMoreBetter,
            last_port: Tab::LarpMoreBetter,
            config_open: false,
            log_open: false,
            window_focused: true,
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
            xmem_progress: progress::InstallProgress::default(),
            xmem_rx: None,
            xmem_confirm: None,
            game_directory,
            settings_open: false,
            settings_busy: false,
            game_legal_confirm: false,
            settings_status: String::new(),
            settings_rx: None,
            larp_status: larp::status().ok(),
            larp_manual_input: String::new(),
            larp_save_input: String::new(),
            larp_save_current: None,
            larp_console: ConsoleProfile::SeriesX,
            larp_advanced: false,
            larp_busy: false,
            larp_status_line: String::new(),
            larp_logs: VecDeque::new(),
            larp_progress: progress::InstallProgress::default(),
            larp_rx: None,
            larp_confirm: None,
            larp_confirm_play: false,
            lmb_status: lmb::status().ok(),
            lmb_manual_input: String::new(),
            lmb_save_input: String::new(),
            lmb_save_current: None,
            lmb_console: ConsoleProfile::SeriesX,
            lmb_skip_intro: false,
            lmb_advanced: false,
            lmb_busy: false,
            lmb_status_line: String::new(),
            lmb_logs: VecDeque::new(),
            lmb_progress: progress::InstallProgress::default(),
            lmb_rx: None,
            lmb_confirm: None,
            lmb_confirm_play: false,
            lmb_playing: false,
            lmb_cancelling: false,
            lmb_cancel: None,
            lmb_terminal_lines: VecDeque::new(),
            lmb_terminal_text: String::new(),
            lmb_terminal_dirty: false,
            picker_busy: false,
            picker_rx: None,
            manager: ManagerState::default(),
            manager_rx: None,
        };
        app.refresh_larp();
        app.refresh_lmb();
        app.start_preflight();
        app
    }
}

fn picker_start_dir(input: &str) -> Option<PathBuf> {
    let trimmed = input.trim();
    if !trimmed.is_empty() {
        let path = PathBuf::from(trimmed);
        if path.is_dir() {
            return Some(path);
        }
        if let Some(parent) = path.parent().filter(|parent| parent.is_dir()) {
            return Some(parent.to_path_buf());
        }
    }
    let home = std::env::var_os("HOME").map(PathBuf::from)?;
    let downloads = home.join("Downloads");
    Some(if downloads.is_dir() { downloads } else { home })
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
    fn translate(&self, value: impl ToString) -> String {
        self.language.translate(&value.to_string())
    }

    fn localized_text<'a>(&self, value: impl ToString) -> iced::widget::Text<'a> {
        iced::widget::text(self.translate(value))
    }

    fn localized_label<'a>(
        &self,
        name: &str,
        caption: impl ToString,
        size: u32,
    ) -> Element<'a, Message> {
        icons::label(name, self.translate(caption), size)
    }

    fn with_music(music_enabled: bool) -> Self {
        let mut app = Self {
            music_enabled,
            ..Self::default()
        };
        if !music_enabled {
            app.music.disable();
        }
        app
    }

    fn select_tab(&mut self, tab: Tab) {
        if self.tab.is_port() {
            self.last_port = self.tab;
        }
        if self.tab != tab {
            self.config_open = false;
            self.log_open = false;
            self.larp_advanced = false;
            self.lmb_advanced = false;
        }
        self.tab = tab;
        if tab == Tab::Xmem {
            self.refresh_xmem();
        } else if tab == Tab::LarpXmem {
            self.refresh_larp();
        } else if tab == Tab::LarpMoreBetter {
            self.refresh_lmb();
        }
    }

    fn handle_nav(&mut self, action: input::NavAction) -> Task<Message> {
        use input::NavAction;
        if !self.window_focused {
            return Task::none();
        }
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
        if self.lmb_confirm.is_some() {
            return match action {
                NavAction::Back => self.update(Message::CancelLmbInstall),
                NavAction::Confirm => self.update(Message::ConfirmLmbInstall),
                _ => Task::none(),
            };
        }
        if self.game_legal_confirm {
            return match action {
                NavAction::Back => self.update(Message::CancelGameLegal),
                NavAction::Confirm => self.update(Message::ConfirmGameLegal),
                _ => Task::none(),
            };
        }
        if self.settings_open {
            return match action {
                NavAction::Back => self.update(Message::CloseSettings),
                _ => Task::none(),
            };
        }
        if self.tab == Tab::Preflight {
            return match action {
                NavAction::Back => {
                    self.select_tab(self.last_port);
                    Task::none()
                }
                NavAction::Confirm => {
                    if !self.busy {
                        self.start_preflight();
                    }
                    Task::none()
                }
                _ => Task::none(),
            };
        }
        if self.log_open && action == NavAction::Back {
            self.log_open = false;
            return Task::none();
        }
        if self.config_open && action == NavAction::Back {
            self.config_open = false;
            return Task::none();
        }
        match action {
            NavAction::Left | NavAction::Up | NavAction::Right | NavAction::Down => {
                let next = self.tab.step(action);
                if next != self.tab {
                    let direction = match action {
                        NavAction::Left | NavAction::Up => -1,
                        _ => 1,
                    };
                    self.select_tab(next);
                    self.transition.start(direction);
                }
                Task::none()
            }
            NavAction::Back => Task::none(),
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
            Tab::LarpMoreBetter => {
                if self.lmb_busy {
                    return Task::none();
                }
                let Some(status) = &self.lmb_status else {
                    return Task::none();
                };
                let installed = status.installed;
                let xmem_available = status.xmem_available();
                if !xmem_available {
                    return Task::none();
                }
                if installed {
                    if self.game_directory.is_some() {
                        self.update(Message::PlayLmb)
                    } else {
                        Task::none()
                    }
                } else {
                    self.update(Message::InstallLmb)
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
        self.xmem_progress.start(busy_label);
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
                    self.larp_save_current = config.save_directory.clone();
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
        self.larp_progress.start(busy_label);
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

    fn refresh_lmb(&mut self) {
        match lmb::status() {
            Ok(status) => {
                let home = lmb::home(&crate::paths::data_root());
                if let Ok(config) = lmb::contract::load_configuration(&home) {
                    self.lmb_manual_input = config
                        .directory
                        .as_ref()
                        .map(|path| path.display().to_string())
                        .unwrap_or_default();
                    self.lmb_save_input = config
                        .save_directory
                        .as_ref()
                        .map(|path| path.display().to_string())
                        .unwrap_or_default();
                    self.lmb_save_current = config.save_directory.clone();
                    self.lmb_console = config.console;
                    self.lmb_skip_intro = config.skip_intro;
                }
                self.lmb_status = Some(status);
            }
            Err(error) => {
                self.lmb_status_line = format!("Erro ao consultar larp-more-better: {error}");
            }
        }
    }

    fn push_lmb_log(&mut self, line: String) {
        for part in line.lines() {
            if self.lmb_logs.len() >= MAX_LOG_LINES {
                self.lmb_logs.pop_front();
            }
            self.lmb_logs.push_back(part.chars().take(500).collect());
        }
    }

    fn start_lmb_task<F>(&mut self, busy_label: &str, job: F)
    where
        F: FnOnce(&dyn Fn(&str), &mpsc::Sender<LmbEvent>) + Send + 'static,
    {
        if self.lmb_busy {
            return;
        }
        let (tx, rx) = mpsc::channel();
        self.lmb_rx = Some(rx);
        self.lmb_busy = true;
        self.lmb_status_line = busy_label.to_string();
        self.lmb_logs.clear();
        self.lmb_progress.start(busy_label);
        std::thread::spawn(move || {
            let report = |line: &str| {
                let _ = tx.send(LmbEvent::Line(line.to_string()));
            };
            job(&report, &tx);
        });
    }

    fn start_lmb_install(&mut self, authorized: bool) {
        self.start_lmb_task(
            if authorized {
                "Instalando larp-more-better…"
            } else {
                "Verificando dependências do larp-more-better…"
            },
            move |report, tx| {
                if authorized {
                    let result = lmb::install(true, report).map_err(|error| error.to_string());
                    let _ = tx.send(LmbEvent::Done(result));
                    return;
                }
                match lmb::dependency_plan() {
                    Ok(plan) if !plan.supported => {
                        let _ = tx.send(LmbEvent::Done(Err(
                            "Distro não suportada para instalação automática de pacotes.".into(),
                        )));
                    }
                    Ok(plan)
                        if !plan.missing_packages.is_empty() || !plan.missing_tools.is_empty() =>
                    {
                        let _ = tx.send(LmbEvent::NeedConfirm {
                            packages: plan.missing_packages,
                            tools: plan.missing_tools,
                        });
                    }
                    Ok(_) => {
                        let result = lmb::install(false, report).map_err(|error| error.to_string());
                        let _ = tx.send(LmbEvent::Done(result));
                    }
                    Err(error) => {
                        let _ = tx.send(LmbEvent::Done(Err(error.to_string())));
                    }
                }
            },
        );
    }

    fn start_picker(&mut self, target: PickerTarget, title: &str, start: Option<PathBuf>) {
        if self.picker_busy {
            return;
        }
        let (tx, rx) = mpsc::channel();
        self.picker_rx = Some(rx);
        self.picker_busy = true;
        let title = title.to_string();
        std::thread::spawn(move || {
            let result = crate::folder_picker::pick_folder(&title, start.as_deref())
                .map_err(|error| error.to_string());
            let _ = tx.send(PickerEvent { target, result });
        });
    }

    fn handle_picker_result(
        &mut self,
        target: PickerTarget,
        result: Result<Option<PathBuf>, String>,
    ) -> Task<Message> {
        match result {
            Ok(Some(path)) => match target {
                PickerTarget::Game => {
                    self.game_input = path.display().to_string();
                    self.update(Message::ValidateGame)
                }
                PickerTarget::LmbSave => {
                    self.lmb_save_input = path.display().to_string();
                    self.update(Message::LmbSaveSaveDirectory)
                }
                PickerTarget::LmbManual => {
                    self.lmb_manual_input = path.display().to_string();
                    self.update(Message::LmbUseManual)
                }
                PickerTarget::LarpSave => {
                    self.larp_save_input = path.display().to_string();
                    self.update(Message::LarpSaveSaveDirectory)
                }
                PickerTarget::LarpManual => {
                    self.larp_manual_input = path.display().to_string();
                    self.update(Message::LarpUseManual)
                }
            },
            Ok(None) => {
                match target {
                    PickerTarget::Game => {
                        self.settings_status = "Seleção de pasta cancelada.".into();
                    }
                    PickerTarget::LmbSave | PickerTarget::LmbManual => {
                        self.lmb_status_line = "Seleção de pasta cancelada.".into();
                    }
                    PickerTarget::LarpSave | PickerTarget::LarpManual => {
                        self.larp_status_line = "Seleção de pasta cancelada.".into();
                    }
                }
                Task::none()
            }
            Err(error) => {
                let message = format!("Erro no seletor de pastas: {error}");
                match target {
                    PickerTarget::Game => {
                        self.settings_status = message;
                    }
                    PickerTarget::LmbSave | PickerTarget::LmbManual => {
                        self.lmb_status_line = message.clone();
                        self.push_lmb_log(message);
                        self.log_open = true;
                    }
                    PickerTarget::LarpSave | PickerTarget::LarpManual => {
                        self.larp_status_line = message.clone();
                        self.push_larp_log(message);
                        self.log_open = true;
                    }
                }
                Task::none()
            }
        }
    }

    fn start_validate_game(&mut self) {
        if self.settings_busy {
            return;
        }
        let input = self.game_input.trim().to_string();
        if input.is_empty() {
            self.settings_status = "Informe a pasta do jogo.".into();
            return;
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
    }

    fn update(&mut self, message: Message) -> Task<Message> {
        #[cfg(feature = "devtools")]
        devtools::message(&message, self);
        let task = self.handle_message(message);
        #[cfg(feature = "devtools")]
        devtools::message_done(self);
        task
    }

    fn handle_message(&mut self, message: Message) -> Task<Message> {
        match message {
            Message::Tick => {
                self.xmem_progress.tick();
                self.larp_progress.tick();
                self.lmb_progress.tick();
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
                            self.refresh_lmb();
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
                            self.xmem_progress.advance_from_line(&line);
                            self.push_xmem_log(line);
                        }
                        XmemEvent::NeedConfirm { packages, tools } => {
                            self.xmem_rx = None;
                            self.xmem_busy = false;
                            self.xmem_status_line =
                                "Autorize a instalação dos pacotes necessários.".into();
                            self.xmem_progress
                                .pause_for_confirm(self.xmem_status_line.clone());
                            self.xmem_confirm = Some((packages, tools));
                        }
                        XmemEvent::Done(result) => {
                            self.xmem_rx = None;
                            self.xmem_busy = false;
                            match result {
                                Ok(message) => {
                                    self.xmem_status_line = message.clone();
                                    self.xmem_progress.finish(true, message.clone());
                                    self.push_xmem_log(message);
                                }
                                Err(error) => {
                                    self.log_open = true;
                                    self.xmem_status_line = format!("Erro: {error}");
                                    self.xmem_progress
                                        .finish(false, self.xmem_status_line.clone());
                                    self.push_xmem_log(format!("Erro: {error}"));
                                }
                            }
                            self.refresh_xmem();
                            self.refresh_larp();
                            self.refresh_lmb();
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
                            self.larp_progress.advance_from_line(&line);
                            self.push_larp_log(line);
                        }
                        LarpEvent::NeedConfirm { packages, tools } => {
                            self.larp_rx = None;
                            self.larp_busy = false;
                            self.larp_status_line =
                                "Autorize a instalação dos pacotes necessários.".into();
                            self.larp_progress
                                .pause_for_confirm(self.larp_status_line.clone());
                            self.larp_confirm = Some((packages, tools));
                        }
                        LarpEvent::Done(result) => {
                            self.larp_rx = None;
                            self.larp_busy = false;
                            match result {
                                Ok(message) => {
                                    self.larp_status_line = message.clone();
                                    self.larp_progress.finish(true, message.clone());
                                    self.push_larp_log(message);
                                }
                                Err(error) => {
                                    self.log_open = true;
                                    self.larp_status_line = format!("Erro: {error}");
                                    self.larp_progress
                                        .finish(false, self.larp_status_line.clone());
                                    self.push_larp_log(format!("Erro: {error}"));
                                }
                            }
                            self.refresh_larp();
                            self.refresh_lmb();
                        }
                    }
                }
                let mut lmb_events = Vec::new();
                if let Some(rx) = &self.lmb_rx {
                    while let Ok(event) = rx.try_recv() {
                        lmb_events.push(event);
                    }
                }
                for event in lmb_events {
                    match event {
                        LmbEvent::Playing => {
                            self.lmb_playing = true;
                            self.lmb_cancelling = false;
                            self.lmb_terminal_lines.clear();
                            self.lmb_terminal_text.clear();
                            self.lmb_terminal_dirty = false;
                        }
                        LmbEvent::Line(line) => {
                            if self.lmb_playing {
                                for part in line.lines() {
                                    if self.lmb_terminal_lines.len() >= MAX_TERMINAL_LINES {
                                        self.lmb_terminal_lines.pop_front();
                                    }
                                    self.lmb_terminal_lines
                                        .push_back(part.chars().take(400).collect());
                                }
                                self.lmb_terminal_dirty = true;
                            } else {
                                self.lmb_status_line = line.clone();
                                self.lmb_progress.advance_from_line(&line);
                                self.push_lmb_log(line);
                            }
                        }
                        LmbEvent::NeedConfirm { packages, tools } => {
                            self.lmb_rx = None;
                            self.lmb_busy = false;
                            self.lmb_playing = false;
                            self.lmb_cancel = None;
                            self.lmb_status_line =
                                "Autorize a instalação dos pacotes necessários.".into();
                            self.lmb_progress
                                .pause_for_confirm(self.lmb_status_line.clone());
                            self.lmb_confirm = Some((packages, tools));
                        }
                        LmbEvent::Done(result) => {
                            let was_playing = self.lmb_playing;
                            let was_cancelling = self.lmb_cancelling;
                            self.lmb_rx = None;
                            self.lmb_busy = false;
                            self.lmb_playing = false;
                            self.lmb_cancelling = false;
                            self.lmb_cancel = None;
                            if was_playing && (result.is_ok() || was_cancelling) {
                                self.music.shutdown();
                                return iced::exit();
                            }
                            match result {
                                Ok(message) => {
                                    self.lmb_status_line = message.clone();
                                    self.lmb_progress.finish(true, message.clone());
                                    self.push_lmb_log(message);
                                }
                                Err(error) => {
                                    self.log_open = true;
                                    self.lmb_status_line = format!("Erro: {error}");
                                    self.lmb_progress
                                        .finish(false, self.lmb_status_line.clone());
                                    self.push_lmb_log(format!("Erro: {error}"));
                                }
                            }
                            self.refresh_lmb();
                        }
                    }
                }
                if self.lmb_playing && self.window_focused && self.lmb_terminal_dirty {
                    self.lmb_terminal_text = self
                        .lmb_terminal_lines
                        .iter()
                        .cloned()
                        .collect::<Vec<_>>()
                        .join("\n");
                    self.lmb_terminal_dirty = false;
                }
                let picker_result = self.picker_rx.as_ref().and_then(|rx| rx.try_recv().ok());
                if let Some(event) = picker_result {
                    self.picker_rx = None;
                    self.picker_busy = false;
                    let _ = self.handle_picker_result(event.target, event.result);
                }
                let mut manager_events = Vec::new();
                if let Some(rx) = &self.manager_rx {
                    while let Ok(ev) = rx.try_recv() {
                        manager_events.push(ev);
                    }
                }
                for ev in manager_events {
                    match ev {
                        ManagerEvent::Inventory(inv) => {
                            self.manager_rx = None;
                            self.manager.busy = false;
                            self.manager.inventory = Some(inv);
                        }
                        ManagerEvent::Picker(result) => {
                            self.manager_rx = None;
                            self.manager.busy = false;
                            match result {
                                Ok(Some(path)) => {
                                    self.manager.set_prompt_path(path.display().to_string());
                                }
                                Ok(None) => {}
                                Err(err) => self.manager.set_prompt_error(err),
                            }
                        }
                        ManagerEvent::ActionDone(result) => {
                            self.manager_rx = None;
                            self.manager.busy = false;
                            match result {
                                Ok(msg) => {
                                    self.manager.status = msg;
                                    self.manager.close_data_prompt();
                                    if let Ok(cfg) = crate::settings::load() {
                                        crate::settings::apply_runtime_paths(&cfg);
                                    }
                                    self.refresh_xmem();
                                    self.refresh_larp();
                                    self.refresh_lmb();
                                    self.start_manager_refresh();
                                }
                                Err(err) => {
                                    if self.manager.data_prompt.is_some() {
                                        self.manager.set_prompt_error(err);
                                    } else {
                                        let prefix =
                                            if self.language == crate::i18n::Language::English {
                                                "Error"
                                            } else {
                                                "Erro"
                                            };
                                        self.manager.status = format!("{prefix}: {err}");
                                    }
                                }
                            }
                        }
                    }
                }
                Task::none()
            }
            Message::AnimTick => Task::none(),
            Message::WindowFocus(focused) => {
                self.window_focused = focused;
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
            Message::ToggleConfig => {
                self.config_open = !self.config_open;
                Task::none()
            }
            Message::ToggleLog => {
                self.log_open = !self.log_open;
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
                if self.settings_busy {
                    return Task::none();
                }
                if self.game_input.trim().is_empty() {
                    self.settings_status = "Informe a pasta do jogo.".into();
                    return Task::none();
                }
                self.game_legal_confirm = true;
                Task::none()
            }
            Message::ConfirmGameLegal => {
                if !self.game_legal_confirm {
                    return Task::none();
                }
                self.game_legal_confirm = false;
                self.start_validate_game();
                Task::none()
            }
            Message::CancelGameLegal => {
                if self.game_legal_confirm {
                    self.game_legal_confirm = false;
                    self.settings_status =
                        "Validação cancelada. Você pode tentar novamente quando quiser.".into();
                }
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
                if self.xmem_confirm.is_none()
                    && self.larp_confirm.is_none()
                    && self.lmb_confirm.is_none()
                {
                    self.settings_open = true;
                    self.game_legal_confirm = false;
                    self.settings_status.clear();
                }
                Task::none()
            }
            Message::CloseSettings => {
                if !self.settings_busy {
                    self.game_legal_confirm = false;
                    self.settings_open = false;
                }
                Task::none()
            }
            Message::BrowseGame => {
                if !self.settings_busy && !self.picker_busy {
                    self.settings_status = "Escolha a pasta do jogo na janela do sistema…".into();
                    self.start_picker(
                        PickerTarget::Game,
                        &self.translate("Escolher pasta do jogo"),
                        picker_start_dir(&self.game_input),
                    );
                }
                Task::none()
            }
            Message::OpenManager => {
                if !self.xmem_busy && !self.larp_busy && !self.lmb_busy {
                    self.manager.open = true;
                    self.manager.status.clear();
                    self.start_manager_refresh();
                }
                Task::none()
            }
            Message::Manager(msg) => {
                self.handle_manager_message(msg);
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
            Message::LarpBrowseSave => {
                if !self.larp_busy && !self.picker_busy {
                    self.larp_status_line = "Escolha a pasta de saves na janela do sistema…".into();
                    let start = picker_start_dir(&self.larp_save_input);
                    self.start_picker(
                        PickerTarget::LarpSave,
                        &self.translate("Selecionar pasta de saves do larp-xmem"),
                        start,
                    );
                }
                Task::none()
            }
            Message::LarpBrowseManual => {
                if !self.larp_busy && !self.picker_busy {
                    self.larp_status_line =
                        "Escolha a pasta da instalação na janela do sistema…".into();
                    let start = picker_start_dir(&self.larp_manual_input);
                    self.start_picker(
                        PickerTarget::LarpManual,
                        &self.translate("Selecionar instalação do larp-xmem"),
                        start,
                    );
                }
                Task::none()
            }
            Message::LarpUseManual => {
                if self.larp_busy || self.picker_busy {
                    return Task::none();
                }
                let input = self.larp_manual_input.trim().to_string();
                if input.is_empty() {
                    self.larp_status_line =
                        "Informe a pasta que contém o bin/larp.exe ou use “Escolher pasta…”."
                            .into();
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
                if self.larp_busy || self.picker_busy {
                    return Task::none();
                }
                let input = self.larp_save_input.trim().to_string();
                if input.is_empty() {
                    self.larp_status_line =
                        "Informe uma pasta de saves, use “Escolher pasta…” ou “Usar padrão”."
                            .into();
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
                self.larp_confirm_play = false;
                self.start_larp_install(false);
                Task::none()
            }
            Message::ConfirmLarpInstall => {
                self.larp_confirm = None;
                let play = std::mem::take(&mut self.larp_confirm_play);
                if play {
                    self.start_larp_play(true);
                } else {
                    self.start_larp_install(true);
                }
                Task::none()
            }
            Message::CancelLarpInstall => {
                self.larp_confirm = None;
                self.larp_confirm_play = false;
                self.larp_status_line = "Operação do larp-xmem cancelada.".into();
                Task::none()
            }
            Message::PlayLarp => {
                self.larp_confirm_play = true;
                self.start_larp_play(false);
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
            Message::LmbManualInput(value) => {
                self.lmb_manual_input = value;
                Task::none()
            }
            Message::LmbSaveInput(value) => {
                self.lmb_save_input = value;
                Task::none()
            }
            Message::LmbBrowseSave => {
                if !self.lmb_busy && !self.picker_busy {
                    self.lmb_status_line = "Escolha a pasta de saves na janela do sistema…".into();
                    let start = picker_start_dir(&self.lmb_save_input);
                    self.start_picker(
                        PickerTarget::LmbSave,
                        &self.translate("Selecionar pasta de saves do larp-more-better"),
                        start,
                    );
                }
                Task::none()
            }
            Message::LmbBrowseManual => {
                if !self.lmb_busy && !self.picker_busy {
                    self.lmb_status_line =
                        "Escolha a pasta da instalação na janela do sistema…".into();
                    let start = picker_start_dir(&self.lmb_manual_input);
                    self.start_picker(
                        PickerTarget::LmbManual,
                        &self.translate("Selecionar instalação do larp-more-better"),
                        start,
                    );
                }
                Task::none()
            }
            Message::LmbUseManual => {
                if self.lmb_busy || self.picker_busy {
                    return Task::none();
                }
                let input = self.lmb_manual_input.trim().to_string();
                if input.is_empty() {
                    self.lmb_status_line =
                        "Informe a pasta que contém o bin/larp.exe ou use “Escolher pasta…”."
                            .into();
                    return Task::none();
                }
                self.start_lmb_task(
                    "Validando instalação manual do larp-more-better…",
                    move |_r, tx| {
                        let result = lmb::select_manual(Path::new(&input))
                            .map(|package| {
                                format!("Instalação manual selecionada: {}", package.display())
                            })
                            .map_err(|error| error.to_string());
                        let _ = tx.send(LmbEvent::Done(result));
                    },
                );
                Task::none()
            }
            Message::LmbSaveSaveDirectory => {
                if self.lmb_busy || self.picker_busy {
                    return Task::none();
                }
                let input = self.lmb_save_input.trim().to_string();
                if input.is_empty() {
                    self.lmb_status_line =
                        "Informe uma pasta de saves, use “Escolher pasta…” ou “Usar padrão”."
                            .into();
                    return Task::none();
                }
                self.start_lmb_task(
                    "Validando pasta de saves do larp-more-better…",
                    move |_r, tx| {
                        let result = lmb::select_save(Path::new(&input))
                            .map(|path| {
                                format!(
                                    "Pasta de saves do larp-more-better salva: {}",
                                    path.display()
                                )
                            })
                            .map_err(|error| error.to_string());
                        let _ = tx.send(LmbEvent::Done(result));
                    },
                );
                Task::none()
            }
            Message::LmbClearSave => {
                self.start_lmb_task(
                    "Restaurando saves padrão do larp-more-better…",
                    |_r, tx| {
                        let result = lmb::clear_save()
                            .map(|_| "Saves do larp-more-better voltaram ao padrão.".to_string())
                            .map_err(|error| error.to_string());
                        let _ = tx.send(LmbEvent::Done(result));
                    },
                );
                Task::none()
            }
            Message::ToggleLmbAdvanced => {
                self.lmb_advanced = !self.lmb_advanced;
                Task::none()
            }
            Message::LmbConsole(profile) => {
                if !self.lmb_busy {
                    match lmb::set_console(profile) {
                        Ok(_) => {
                            self.lmb_console = profile;
                            self.lmb_status_line =
                                format!("Perfil do console salvo: {}.", profile.label());
                        }
                        Err(error) => {
                            self.lmb_status_line =
                                format!("Não foi possível salvar o perfil: {error}");
                        }
                    }
                }
                Task::none()
            }
            Message::LmbSkipIntro(enabled) => {
                if !self.lmb_busy {
                    match lmb::set_skip_intro(enabled) {
                        Ok(_) => {
                            self.lmb_skip_intro = enabled;
                            self.lmb_status_line = if enabled {
                                "Pular abertura do jogo ativado.".into()
                            } else {
                                "Pular abertura do jogo desativado.".into()
                            };
                        }
                        Err(error) => {
                            self.lmb_status_line =
                                format!("Não foi possível salvar a opção: {error}");
                        }
                    }
                }
                Task::none()
            }
            Message::InstallLmb => {
                self.lmb_confirm_play = false;
                self.start_lmb_install(false);
                Task::none()
            }
            Message::ConfirmLmbInstall => {
                self.lmb_confirm = None;
                let play = std::mem::take(&mut self.lmb_confirm_play);
                if play {
                    self.start_lmb_play(true);
                } else {
                    self.start_lmb_install(true);
                }
                Task::none()
            }
            Message::CancelLmbInstall => {
                self.lmb_confirm = None;
                self.lmb_confirm_play = false;
                self.lmb_status_line = "Operação do larp-more-better cancelada.".into();
                Task::none()
            }
            Message::PlayLmb => {
                self.lmb_confirm_play = true;
                self.start_lmb_play(false);
                Task::none()
            }
            Message::StopLmbGame => {
                if let Some(cancel) = &self.lmb_cancel {
                    cancel.store(true, Ordering::Relaxed);
                    self.lmb_cancelling = true;
                }
                Task::none()
            }
            Message::UpdateLmb => {
                self.start_lmb_task(
                    "Verificando atualizações do larp-more-better…",
                    |report, tx| {
                        let result = lmb::update(report).map_err(|error| error.to_string());
                        let _ = tx.send(LmbEvent::Done(result));
                    },
                );
                Task::none()
            }
            Message::RollbackLmb => {
                self.start_lmb_task(
                    "Restaurando versão anterior do larp-more-better…",
                    |report, tx| {
                        let result = lmb::rollback(report).map_err(|error| error.to_string());
                        let _ = tx.send(LmbEvent::Done(result));
                    },
                );
                Task::none()
            }
            Message::CopyLmbLog => {
                match crate::diagnostics::latest_lmb_log_sanitized(
                    self.game_directory.as_deref(),
                    self.lmb_save_current.as_deref(),
                ) {
                    Ok((path, sanitized)) => {
                        self.lmb_status_line = format!(
                            "Log sanitizado copiado para a área de transferência ({}).",
                            path.file_name()
                                .and_then(|n| n.to_str())
                                .unwrap_or("play.log")
                        );
                        iced::clipboard::write(sanitized)
                    }
                    Err(error) => {
                        self.lmb_status_line = error.to_string();
                        Task::none()
                    }
                }
            }
            Message::OpenLmbLogsFolder => {
                if let Err(error) = crate::diagnostics::open_lmb_logs_folder() {
                    self.lmb_status_line = error.to_string();
                }
                Task::none()
            }
            Message::Language(language) => {
                if self.language != language {
                    let previous = self.language;
                    match crate::settings::set_language(language) {
                        Ok(_) => self.language = language,
                        Err(error) => {
                            self.language = previous;
                            self.settings_status = format!("Falha ao salvar o idioma: {error}");
                            self.settings_open = true;
                        }
                    }
                }
                Task::none()
            }
            Message::ToggleMusic => {
                if self.music_enabled {
                    self.music.toggle();
                }
                Task::none()
            }
            Message::Close => {
                if self.lmb_playing
                    && !self.lmb_cancelling
                    && let Some(cancel) = &self.lmb_cancel
                {
                    cancel.store(true, Ordering::Relaxed);
                    self.lmb_cancelling = true;
                    return Task::none();
                }
                if let Some(cancel) = &self.lmb_cancel {
                    cancel.store(true, Ordering::Relaxed);
                }
                self.music.shutdown();
                iced::exit()
            }
        }
    }

    fn subscription(&self) -> Subscription<Message> {
        let mut subscriptions = vec![
            iced::time::every(Duration::from_millis(150)).map(|_| Message::Tick),
            input::keyboard_subscription().map(Message::Nav),
            input::gamepad_subscription().map(Message::Nav),
            iced::window::close_requests().map(|_| Message::Close),
            input::focus_subscription()
                .map(|event| Message::WindowFocus(event == input::FocusEvent::Focused)),
        ];
        if self.transition.is_active() {
            subscriptions.push(transition::tick_subscription().map(|_| Message::AnimTick));
        }
        #[cfg(feature = "devtools")]
        subscriptions.push(devtools::subscription());
        Subscription::batch(subscriptions)
    }

    fn view(&self) -> Element<'_, Message> {
        if self.lmb_playing {
            return self.view_lmb_terminal();
        }
        if let Some((packages, tools)) = &self.xmem_confirm {
            return self.view_confirm_xmem_install(packages, tools);
        }
        if let Some((packages, tools)) = &self.larp_confirm {
            return self.view_confirm_larp_install(packages, tools);
        }
        if let Some((packages, tools)) = &self.lmb_confirm {
            return self.view_confirm_lmb_install(packages, tools);
        }
        if self.game_legal_confirm {
            return self.view_confirm_game_legal();
        }
        if self.settings_open {
            return self.view_settings();
        }
        if self.manager.open {
            let english = self.language == crate::i18n::Language::English;
            return sen614_manager::ui::view_manager(&self.manager, english).map(Message::Manager);
        }
        let controls = self.view_top_bar();
        let content: Element<'_, Message> = match self.tab {
            Tab::Preflight => self.view_preflight_page(),
            Tab::Xmem => self.view_xmem(),
            Tab::LarpXmem => self.view_larp(),
            Tab::LarpMoreBetter => self.view_lmb(),
        };
        container(
            column![controls, content]
                .width(Length::Fill)
                .height(Length::Fill),
        )
        .width(Length::Fill)
        .height(Length::Fill)
        .style(theme::app_root)
        .into()
    }

    fn start_larp_play(&mut self, authorized: bool) {
        self.start_larp_task(
            if authorized {
                "Instalando dependências e iniciando larp-xmem…"
            } else {
                "Verificando dependências do larp-xmem…"
            },
            move |report, tx| {
                if !authorized {
                    match larp::dependency_plan() {
                        Ok(plan)
                            if plan.supported
                                && (!plan.missing_packages.is_empty()
                                    || !plan.missing_tools.is_empty()) =>
                        {
                            let _ = tx.send(LarpEvent::NeedConfirm {
                                packages: plan.missing_packages,
                                tools: plan.missing_tools,
                            });
                            return;
                        }
                        Err(error) => {
                            let _ = tx.send(LarpEvent::Done(Err(error.to_string())));
                            return;
                        }
                        _ => {}
                    }
                } else if let Err(error) = larp::install::ensure_dependencies(true, report) {
                    let _ = tx.send(LarpEvent::Done(Err(error.to_string())));
                    return;
                }
                let result = match larp::launch(report) {
                    Ok(outcome) if outcome.success => Ok(format!(
                        "larp-xmem terminou (sucesso=true). Log: {}",
                        outcome.log.display()
                    )),
                    Ok(outcome) => Err(format!(
                        "larp-xmem terminou com erro (código {:?}). Log: {}",
                        outcome.code,
                        outcome.log.display()
                    )),
                    Err(error) => Err(error.to_string()),
                };
                let _ = tx.send(LarpEvent::Done(result));
            },
        );
    }

    fn start_lmb_play(&mut self, authorized: bool) {
        let cancel = Arc::new(AtomicBool::new(false));
        self.lmb_cancel = Some(Arc::clone(&cancel));
        self.lmb_cancelling = false;
        self.start_lmb_task(
            if authorized {
                "Instalando dependências e iniciando larp-more-better…"
            } else {
                "Verificando dependências do larp-more-better…"
            },
            move |report, tx| {
                if !authorized {
                    match lmb::dependency_plan() {
                        Ok(plan)
                            if plan.supported
                                && (!plan.missing_packages.is_empty()
                                    || !plan.missing_tools.is_empty()) =>
                        {
                            let _ = tx.send(LmbEvent::NeedConfirm {
                                packages: plan.missing_packages,
                                tools: plan.missing_tools,
                            });
                            return;
                        }
                        Err(error) => {
                            let _ = tx.send(LmbEvent::Done(Err(error.to_string())));
                            return;
                        }
                        _ => {}
                    }
                } else if let Err(error) = lmb::install::ensure_dependencies(true, report) {
                    let _ = tx.send(LmbEvent::Done(Err(error.to_string())));
                    return;
                }
                let _ = tx.send(LmbEvent::Playing);
                let result = match lmb::launch_streaming(cancel, report) {
                    Ok(outcome) if outcome.success => Ok(format!(
                        "larp-more-better terminou (sucesso=true). Log compactado em {}.",
                        outcome
                            .log
                            .parent()
                            .map(|p| p.display().to_string())
                            .unwrap_or_else(|| outcome.log.display().to_string())
                    )),
                    Ok(outcome) => Err(format!(
                        "larp-more-better terminou com erro (código {:?}). Log em {}.",
                        outcome.code,
                        outcome
                            .log
                            .parent()
                            .map(|p| p.display().to_string())
                            .unwrap_or_else(|| outcome.log.display().to_string())
                    )),
                    Err(error) => Err(error.to_string()),
                };
                let _ = tx.send(LmbEvent::Done(result));
            },
        );
    }

    fn start_manager_refresh(&mut self) {
        if self.manager.busy {
            return;
        }
        let (tx, rx) = mpsc::channel();
        self.manager_rx = Some(rx);
        self.manager.busy = true;
        std::thread::spawn(move || {
            let inv = sen614_manager::inventory::load_inventory();
            let _ = tx.send(ManagerEvent::Inventory(inv));
        });
    }

    fn start_manager_action<F>(&mut self, job: F)
    where
        F: FnOnce() -> Result<String, String> + Send + 'static,
    {
        if self.manager.busy {
            return;
        }
        let (tx, rx) = mpsc::channel();
        self.manager_rx = Some(rx);
        self.manager.busy = true;
        std::thread::spawn(move || {
            let _ = tx.send(ManagerEvent::ActionDone(job()));
        });
    }

    fn handle_manager_message(&mut self, msg: ManagerMessage) {
        let english = self.language == crate::i18n::Language::English;
        match msg {
            ManagerMessage::Close => {
                if !self.manager.busy {
                    self.manager.open = false;
                    self.manager.close_data_prompt();
                    self.manager.take_confirm();
                }
            }
            ManagerMessage::Refresh => self.start_manager_refresh(),
            ManagerMessage::OpenDataPrompt(app) => {
                let current = sen614_manager::config::effective_root(app)
                    .display()
                    .to_string();
                self.manager.open_data_prompt(app, current);
            }
            ManagerMessage::DataPromptInput(text) => self.manager.set_prompt_path(text),
            ManagerMessage::BrowseDataDir => {
                if self.manager.busy {
                    return;
                }
                let start = self
                    .manager
                    .data_prompt
                    .as_ref()
                    .map(|p| PathBuf::from(p.input.trim()))
                    .filter(|p| p.is_dir());
                let title = if english {
                    "Choose data folder"
                } else {
                    "Escolher pasta de dados"
                };
                let (tx, rx) = mpsc::channel();
                self.manager_rx = Some(rx);
                self.manager.busy = true;
                std::thread::spawn(move || {
                    let result = crate::folder_picker::pick_folder(
                        title,
                        start.as_deref(),
                    )
                    .map_err(|e| e.to_string());
                    let _ = tx.send(ManagerEvent::Picker(result));
                });
            }
            ManagerMessage::ConfirmDataPrompt => {
                let Some(prompt) = self.manager.data_prompt.clone() else {
                    return;
                };
                let trimmed = prompt.input.trim().to_string();
                if trimmed.is_empty() {
                    self.manager.set_prompt_error(if english {
                        "Enter the full path to the data folder."
                    } else {
                        "Informe o caminho completo da pasta de dados."
                    });
                    return;
                }
                self.start_manager_action(move || {
                    let path = PathBuf::from(&trimmed);
                    let root = sen614_manager::config::set_data_directory(prompt.app, Some(&path))
                        .map_err(|e| e.to_string())?;
                    Ok(if english {
                        format!("Data folder changed to {}", root.display())
                    } else {
                        format!("Pasta de dados alterada para {}", root.display())
                    })
                });
            }
            ManagerMessage::ResetDataDir => {
                let Some(prompt) = self.manager.data_prompt.clone() else {
                    return;
                };
                self.start_manager_action(move || {
                    let root = sen614_manager::config::set_data_directory(prompt.app, None)
                        .map_err(|e| e.to_string())?;
                    Ok(if english {
                        format!("Data folder reset to {}", root.display())
                    } else {
                        format!("Pasta de dados restaurada para {}", root.display())
                    })
                });
            }
            ManagerMessage::CancelDataPrompt => self.manager.close_data_prompt(),
            ManagerMessage::RequestRemove(app, item_id) => {
                let label = self
                    .manager
                    .inventory
                    .as_ref()
                    .and_then(|inv| inv.find_item(app, &item_id))
                    .map(|item| {
                        if english {
                            item.label_en.to_string()
                        } else {
                            item.label_pt.to_string()
                        }
                    })
                    .unwrap_or_else(|| item_id.clone());
                self.manager.request_remove(app, item_id, label);
            }
            ManagerMessage::RequestEmptyTrash(app) => {
                let count = self
                    .manager
                    .inventory
                    .as_ref()
                    .map(|inv| match app {
                        sen614_manager::config::AppKind::Hermes => inv.hermes.trash.len(),
                        sen614_manager::config::AppKind::Fusion => inv.fusion.trash.len(),
                    })
                    .unwrap_or(0);
                self.manager.request_empty_trash(app, count);
            }
            ManagerMessage::CancelConfirm => {
                self.manager.take_confirm();
            }
            ManagerMessage::ConfirmAction => {
                let Some(confirm) = self.manager.take_confirm() else {
                    return;
                };
                match confirm {
                    ConfirmDialog::Remove { app, item_id, .. } => {
                        self.start_manager_action(move || {
                            sen614_manager::inventory::trash_item(app, &item_id, english)
                                .map_err(|e| e.to_string())
                        });
                    }
                    ConfirmDialog::EmptyTrash { app, .. } => {
                        self.start_manager_action(move || {
                            sen614_manager::inventory::empty_trash(app, english)
                                .map_err(|e| e.to_string())
                        });
                    }
                }
            }
        }
    }

    fn view_top_bar(&self) -> Element<'_, Message> {
        let mute: Element<'_, Message> = if self.music_enabled {
            button(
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
            })
            .into()
        } else {
            Space::new().width(44).height(44).into()
        };
        let compatibility = button(self.localized_label("check", "Compatibilidade", 12))
            .padding([8, 14])
            .style(move |theme, status| {
                let mut style = theme::secondary_button(theme, status);
                if self.tab == Tab::Preflight {
                    style.border.color = theme::ACCENT_PURPLE;
                    style.border.width = 1.5;
                }
                style
            })
            .on_press(Message::SelectTab(Tab::Preflight));
        let settings = button(self.localized_label("settings", "Configurações", 12))
            .padding([8, 14])
            .style(theme::secondary_button)
            .on_press(Message::OpenSettings);
        let manager_btn = button(self.localized_text("Gerenciador").size(12))
            .padding([8, 14])
            .style(theme::secondary_button)
            .on_press(Message::OpenManager);
        let close = button(self.localized_text("Fechar").size(12))
            .padding([8, 14])
            .style(theme::secondary_button)
            .on_press(Message::Close);
        let language_menu = pick_list(
            crate::i18n::Language::ALL,
            Some(self.language),
            Message::Language,
        )
        .font(Font::DEFAULT)
        .text_size(13)
        .padding([8, 12])
        .width(130)
        .style(theme::language_picker)
        .menu_style(theme::language_menu);
        let left = row![sen614_ui_kit::app_icon(30.0), Space::new().width(8), mute]
            .align_y(Alignment::Center)
            .width(Length::Fixed(360.0));
        let right = row![
            Space::new().width(Length::Fill),
            language_menu,
            Space::new().width(8),
            manager_btn,
            Space::new().width(8),
            settings,
            Space::new().width(8),
            close,
        ]
        .align_y(Alignment::Center)
        .width(Length::Fixed(460.0));
        container(
            row![
                left,
                Space::new().width(Length::Fill),
                compatibility,
                Space::new().width(Length::Fill),
                right,
            ]
            .align_y(Alignment::Center),
        )
        .padding([14, 16])
        .width(Length::Fill)
        .into()
    }

    fn view_preflight_page(&self) -> Element<'_, Message> {
        let back = button(self.localized_text("Voltar").size(13))
            .padding([8, 12])
            .style(theme::secondary_button)
            .on_press(Message::SelectTab(self.last_port));
        let (status_label, status_color) = if self.busy {
            ("Verificando…", theme::TEXT_MUTED)
        } else if self.error.is_some() {
            ("Erro", Color::from_rgb(0.95, 0.38, 0.38))
        } else if let Some(report) = &self.report {
            let color = match report.status {
                ReportStatus::Compatible => theme::ACCENT_LIME,
                ReportStatus::Missing => theme::ACCENT_PURPLE,
                ReportStatus::Unsupported => Color::from_rgb(0.95, 0.38, 0.38),
            };
            (report.status.label(), color)
        } else {
            ("Aguardando", theme::TEXT_MUTED)
        };
        let mut body = column![
            row![
                self.localized_text("Compatibilidade")
                    .size(22)
                    .color(theme::TEXT_PRIMARY),
                self.localized_text(status_label)
                    .size(12)
                    .color(status_color),
                Space::new().width(Length::Fill),
                back,
            ]
            .spacing(12)
            .align_y(Alignment::Center)
        ]
        .spacing(14)
        .width(Length::Fill);
        body = self.view_preflight(body);
        container(scrollable(body).width(Length::Fill).height(Length::Fill))
            .padding([12, 24])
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
                    self.localized_text("Verificando compatibilidade do sistema no host…")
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
                    self.localized_text(format!("Não foi possível concluir o preflight: {error}"))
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
        let refresh = button(self.localized_text("Verificar novamente").size(14))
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
                    self.localized_text(format!("Sistema: {}", report.distro))
                        .size(15)
                        .color(theme::TEXT_PRIMARY),
                    self.localized_text(
                        "Esta tela apenas verifica o ambiente. Nada foi instalado ou alterado."
                    )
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
                        self.localized_text(label)
                            .size(14)
                            .color(theme::TEXT_PRIMARY),
                        self.localized_text(detail)
                            .size(12)
                            .color(theme::TEXT_MUTED),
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
            let items = report
                .unsupported
                .iter()
                .map(|item| self.translate(item))
                .collect::<Vec<_>>();
            body = body.push(detail_card(
                self.translate("Não suportado"),
                &items,
                Color::from_rgb(0.95, 0.45, 0.45),
            ));
        }
        if !report.missing_packages.is_empty() {
            body = body.push(detail_card(
                self.translate(format!(
                    "Pacotes ausentes ({})",
                    report.missing_packages.len()
                )),
                &report.missing_packages,
                theme::TEXT_PRIMARY,
            ));
        }
        if !report.missing_commands.is_empty() {
            body = body.push(detail_card(
                self.translate("Comandos ausentes no host"),
                &report.missing_commands,
                theme::TEXT_PRIMARY,
            ));
        }
        if !report.missing_pkg_config.is_empty() {
            let items = report
                .missing_pkg_config
                .iter()
                .map(|item| self.translate(item))
                .collect::<Vec<_>>();
            body = body.push(detail_card(
                self.translate("Bibliotecas/versões mínimas ausentes"),
                &items,
                theme::TEXT_PRIMARY,
            ));
        }
        if !report.warnings.is_empty() {
            let items = report
                .warnings
                .iter()
                .map(|item| self.translate(item))
                .collect::<Vec<_>>();
            body = body.push(detail_card(
                self.translate("Avisos"),
                &items,
                theme::TEXT_MUTED,
            ));
        }
        body
    }

    fn view_port_cover(&self, idle: bool, frame: transition::Frame) -> Element<'_, Message> {
        let cover = cover::cover_image_animated(Length::Fixed(315.0), Length::Fixed(420.0), frame);
        if Tab::PORTS.len() <= 1 {
            return cover;
        }
        row![
            nav_arrow("chevron-left", input::NavAction::Left, idle),
            Space::new().width(26),
            cover,
            Space::new().width(26),
            nav_arrow("chevron-right", input::NavAction::Right, idle),
        ]
        .align_y(Alignment::Center)
        .into()
    }

    fn config_toggle(&self, name: &str) -> Element<'_, Message> {
        let label = if self.config_open {
            self.translate("Ocultar configuração")
        } else {
            self.translate(format!("Configurar {name}"))
        };
        button(
            container(text(label).size(13))
                .width(Length::Fill)
                .align_x(Alignment::Center),
        )
        .padding([10, 14])
        .width(Length::Fixed(360.0))
        .style(theme::secondary_button)
        .on_press(Message::ToggleConfig)
        .into()
    }

    fn log_toggle(&self) -> Element<'_, Message> {
        button(self.localized_label(
            "terminal",
            if self.log_open {
                "Ocultar log"
            } else {
                "Mostrar log"
            },
            12,
        ))
        .padding([8, 14])
        .style(theme::secondary_button)
        .on_press(Message::ToggleLog)
        .into()
    }

    fn view_xmem(&self) -> Element<'_, Message> {
        let status = self.xmem_status.clone().unwrap_or_else(fallback_status);
        let installed = status.installed();
        let idle = !self.xmem_busy;
        let game_configured = self.game_directory.is_some();
        let (status_label, status_color) = if self.xmem_busy {
            ("Trabalhando…", theme::ACCENT_PURPLE)
        } else if installed {
            ("Pronto", theme::ACCENT_LIME)
        } else {
            ("Não instalado", theme::TEXT_MUTED)
        };
        let note = if installed && !game_configured {
            Some("Configure a pasta do jogo em Configurações para liberar o botão Jogar.")
        } else {
            None
        };
        let primary = if installed {
            let b = button(
                container(self.localized_text("Jogar (Xmem)").size(15))
                    .width(Length::Fill)
                    .align_x(Alignment::Center),
            )
            .padding([14, 18])
            .width(Length::Fixed(360.0))
            .style(theme::play_button);
            let b = if idle && game_configured {
                b.on_press(Message::PlayXmem)
            } else {
                b
            };
            primary_with_lock(b, self.translate("Abandonado"))
        } else {
            let b = button(
                container(self.localized_text("Instalar Xmem").size(15))
                    .width(Length::Fill)
                    .align_x(Alignment::Center),
            )
            .padding([14, 18])
            .width(Length::Fixed(360.0))
            .style(theme::purple_button);
            let b = if idle {
                b.on_press(Message::InstallXmem)
            } else {
                b
            };
            primary_with_lock(b, self.translate("Abandonado"))
        };
        let frame = self.transition.frame();
        let mut center = port_center(PortHero {
            cover: self.view_port_cover(idle, frame),
            name: "Xmem",
            status: self.translate(status_label),
            status_color,
            note: note.map(|note| self.translate(note)),
            detail_alpha: frame.detail_alpha(),
            primary,
            configure: self.config_toggle("Xmem"),
            log_toggle: self.log_toggle(),
        });
        if self.config_open {
            center = center.push(self.view_xmem_config(&status));
        }
        let expanded = self.config_open || self.log_open || self.xmem_busy;
        if self.log_open || self.xmem_busy {
            center = center.push(self.view_xmem_log());
        }
        centered_or_scroll(center, expanded)
    }

    fn view_xmem_config(&self, status: &StatusInfo) -> Element<'_, Message> {
        let installed = status.installed();
        let idle = !self.xmem_busy;
        let mut config = column![
            self.localized_text("Configuração do Xmem")
                .size(15)
                .color(theme::TEXT_PRIMARY)
        ]
        .spacing(8);
        if installed {
            config = config
                .push(
                    self.localized_text(format!(
                        "Xmem pronto — {}",
                        status.source.map(|source| source.label()).unwrap_or("")
                    ))
                    .size(13)
                    .color(theme::ACCENT_LIME),
                )
                .push(
                    self.localized_text(self.game_path_text())
                        .size(11)
                        .color(theme::TEXT_MUTED),
                )
                .push(
                    self.localized_text(
                        "Resolução, qualidade e demais gráficos continuam no menu do próprio Xmem.",
                    )
                    .size(11)
                    .color(theme::TEXT_MUTED),
                );
            let save_input = text_input(
                self.language
                    .translate_static("Automático (padrão do Xmem)"),
                &self.save_input,
            )
            .padding(10)
            .on_input(Message::SaveInput);
            let save_saves = button(self.localized_text("Salvar").size(13))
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
                    self.localized_text("Perfil do console")
                        .size(14)
                        .color(theme::TEXT_PRIMARY),
                    self.localized_text(
                        "Series X é o padrão. Series S usa menos memória (6–12 GB de VRAM)."
                    )
                    .size(11)
                    .color(theme::TEXT_MUTED),
                ]
                .spacing(3)
                .width(Length::Fill),
                console,
            ]
            .spacing(12)
            .align_y(Alignment::Center);
            config = config
                .push(
                    self.localized_text("Pasta de saves (opcional — vazio usa o padrão do Xmem)")
                        .size(13)
                        .color(theme::TEXT_PRIMARY),
                )
                .push(save_input)
                .push(save_saves)
                .push(console_row);
            if status.previous_commit.is_some() {
                let rollback = button(self.localized_text("Restaurar versão anterior").size(13))
                    .padding([10, 14])
                    .style(theme::secondary_button);
                let rollback = if idle {
                    rollback.on_press(Message::RollbackXmem)
                } else {
                    rollback
                };
                config = config.push(rollback);
            }
        } else {
            config = config.push(
                self.localized_text("A instalação nova usa a pasta própria do Fusion. Se existir uma instalação v1 válida, ela é adotada no lugar sem mover arquivos.")
                    .size(12)
                    .color(theme::TEXT_MUTED),
            );
        }
        container(config)
            .padding(16)
            .width(Length::Fixed(620.0))
            .style(theme::card)
            .into()
    }

    fn view_xmem_log(&self) -> Element<'_, Message> {
        let mut log_content = column![
            self.localized_text("Status e log")
                .size(14)
                .color(theme::TEXT_PRIMARY)
        ]
        .spacing(8);
        if self.xmem_progress.is_visible() {
            log_content = log_content.push(
                self.xmem_progress
                    .view(self.language.translate(self.xmem_progress.label())),
            );
        } else if !self.xmem_status_line.is_empty() {
            log_content = log_content.push(
                self.localized_text(&self.xmem_status_line)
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
        log_content = log_content.push(
            scrollable(
                text(log_text)
                    .font(Font::MONOSPACE)
                    .size(12)
                    .color(theme::TEXT_PRIMARY),
            )
            .height(Length::Fixed(200.0))
            .width(Length::Fill),
        );
        container(log_content)
            .padding(14)
            .width(Length::Fixed(620.0))
            .style(theme::terminal_box)
            .into()
    }

    fn view_larp(&self) -> Element<'_, Message> {
        let idle = !self.larp_busy;
        let game_configured = self.game_directory.is_some();
        let (xmem_available, installed) = self
            .larp_status
            .as_ref()
            .map(|status| (status.xmem_available(), status.installed))
            .unwrap_or((false, false));
        let (status_label, status_color) = if self.larp_busy {
            ("Trabalhando…", theme::ACCENT_PURPLE)
        } else if !xmem_available {
            ("Xmem ausente", theme::TEXT_MUTED)
        } else if installed {
            ("Pronto", theme::ACCENT_LIME)
        } else {
            ("Não instalado", theme::TEXT_MUTED)
        };
        let note = if !xmem_available {
            Some("Instale ou adote o Xmem primeiro.")
        } else if installed && !game_configured {
            Some("Configure a pasta do jogo em Configurações para liberar o botão Jogar.")
        } else {
            None
        };
        let primary = if !xmem_available {
            let b = button(
                container(self.localized_text("Instalar larp-xmem").size(15))
                    .width(Length::Fill)
                    .align_x(Alignment::Center),
            )
            .padding([14, 18])
            .width(Length::Fixed(360.0))
            .style(theme::purple_button);
            primary_with_lock(b, self.translate("Abandonado"))
        } else if installed {
            let b = button(
                container(self.localized_text("Jogar (larp-xmem)").size(15))
                    .width(Length::Fill)
                    .align_x(Alignment::Center),
            )
            .padding([14, 18])
            .width(Length::Fixed(360.0))
            .style(theme::play_button);
            let b = if idle && game_configured {
                b.on_press(Message::PlayLarp)
            } else {
                b
            };
            primary_with_lock(b, self.translate("Abandonado"))
        } else {
            let b = button(
                container(self.localized_text("Instalar larp-xmem").size(15))
                    .width(Length::Fill)
                    .align_x(Alignment::Center),
            )
            .padding([14, 18])
            .width(Length::Fixed(360.0))
            .style(theme::purple_button);
            let b = if idle {
                b.on_press(Message::InstallLarp)
            } else {
                b
            };
            primary_with_lock(b, self.translate("Abandonado"))
        };
        let frame = self.transition.frame();
        let mut center = port_center(PortHero {
            cover: self.view_port_cover(idle, frame),
            name: "larp-xmem",
            status: self.translate(status_label),
            status_color,
            note: note.map(|note| self.translate(note)),
            detail_alpha: frame.detail_alpha(),
            primary,
            configure: self.config_toggle("larp-xmem"),
            log_toggle: self.log_toggle(),
        });
        if self.config_open {
            center = center.push(self.view_larp_config());
        }
        let expanded = self.config_open || self.log_open || self.larp_busy;
        if self.log_open || self.larp_busy {
            center = center.push(self.view_larp_log());
        }
        centered_or_scroll(center, expanded)
    }

    fn view_larp_config(&self) -> Element<'_, Message> {
        let idle = !self.larp_busy;
        let mut config = column![
            self.localized_text("Configuração do larp-xmem")
                .size(15)
                .color(theme::TEXT_PRIMARY)
        ]
        .spacing(8);
        if !self.larp_status_line.is_empty() {
            config = config.push(
                self.localized_text(self.larp_status_line.clone())
                    .size(12)
                    .color(theme::TEXT_PRIMARY),
            );
        }
        if let Some(status) = &self.larp_status {
            if !status.xmem_available() {
                config = config.push(
                    self.localized_text("Instale ou adote o Xmem primeiro. O larp-xmem reutiliza o runtime e os componentes gráficos do Xmem.")
                        .size(12)
                        .color(theme::TEXT_MUTED),
                );
            } else if status.installed {
                let source_text = if status.manual {
                    "Usando uma instalação manual do larp-xmem."
                } else if status.source == Some(xmem::Source::LegacyV1) {
                    "Usando a instalação já encontrada no computador."
                } else {
                    "Usando a instalação do Fusion."
                };
                config = config
                    .push(self.localized_text(source_text).size(12).color(theme::TEXT_MUTED))
                    .push(self.localized_text(self.game_path_text()).size(11).color(theme::TEXT_MUTED))
                    .push(
                        self.localized_text(
                            "Resolução, qualidade e demais gráficos continuam no menu do próprio larp-xmem.",
                        )
                        .size(11)
                        .color(theme::TEXT_MUTED),
                    );
                let save_input = text_input(
                    self.language
                        .translate_static("Automático (padrão do larp-xmem)"),
                    &self.larp_save_input,
                )
                .padding(10)
                .on_input(Message::LarpSaveInput)
                .on_submit(Message::LarpSaveSaveDirectory);
                let choose_saves = button(self.localized_text("Escolher pasta…").size(13))
                    .padding([10, 14])
                    .style(theme::secondary_button);
                let choose_saves = if idle && !self.picker_busy {
                    choose_saves.on_press(Message::LarpBrowseSave)
                } else {
                    choose_saves
                };
                let save_saves = button(self.localized_text("Salvar").size(13))
                    .padding([10, 14])
                    .style(theme::secondary_button);
                let save_saves =
                    if idle && !self.picker_busy && !self.larp_save_input.trim().is_empty() {
                        save_saves.on_press(Message::LarpSaveSaveDirectory)
                    } else {
                        save_saves
                    };
                let clear_saves = button(self.localized_text("Usar padrão").size(13))
                    .padding([10, 14])
                    .style(theme::secondary_button);
                let clear_saves = if idle && !self.picker_busy {
                    clear_saves.on_press(Message::LarpClearSave)
                } else {
                    clear_saves
                };
                let current_save = self
                    .larp_save_current
                    .as_ref()
                    .map(|path| path.display().to_string())
                    .unwrap_or_else(|| "Automático (padrão do larp-xmem)".into());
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
                config = config
                    .push(
                        self.localized_text("Pasta de saves (opcional)")
                            .size(13)
                            .color(theme::TEXT_PRIMARY),
                    )
                    .push(
                        self.localized_text(format!("Pasta de saves em uso: {current_save}"))
                            .size(11)
                            .color(theme::TEXT_MUTED),
                    )
                    .push(
                        self.localized_text("Escolha a pasta do jogo, a pasta saves ou a pasta 0009000000000001.")
                            .size(11)
                            .color(theme::TEXT_MUTED),
                    )
                    .push(save_input)
                    .push(row![choose_saves, save_saves, clear_saves].spacing(8))
                    .push(
                        row![
                            column![
                                self.localized_text("Perfil do console")
                                    .size(14)
                                    .color(theme::TEXT_PRIMARY),
                                self.localized_text("Series X é o padrão. Series S usa menos memória (6–12 GB de VRAM).")
                                    .size(11)
                                    .color(theme::TEXT_MUTED),
                            ]
                            .spacing(3)
                            .width(Length::Fill),
                            console,
                        ]
                        .spacing(12)
                        .align_y(Alignment::Center),
                    );
                let advanced_toggle = button(
                    self.localized_text(if self.larp_advanced {
                        "▾ Opções avançadas"
                    } else {
                        "▸ Opções avançadas"
                    })
                    .size(13),
                )
                .padding([8, 12])
                .style(theme::secondary_button)
                .on_press(Message::ToggleLarpAdvanced);
                config = config.push(advanced_toggle);
                if self.larp_advanced {
                    let manual_input = text_input(
                        self.language
                            .translate_static("Pasta que contém bin/larp.exe"),
                        &self.larp_manual_input,
                    )
                    .padding(10)
                    .on_input(Message::LarpManualInput)
                    .on_submit(Message::LarpUseManual);
                    let choose_manual = button(self.localized_text("Escolher pasta…").size(13))
                        .padding([10, 14])
                        .style(theme::secondary_button);
                    let choose_manual = if idle && !self.picker_busy {
                        choose_manual.on_press(Message::LarpBrowseManual)
                    } else {
                        choose_manual
                    };
                    let use_manual = button(self.localized_text("Usar esta instalação").size(13))
                        .padding([10, 14])
                        .style(theme::secondary_button);
                    let use_manual =
                        if idle && !self.picker_busy && !self.larp_manual_input.trim().is_empty() {
                            use_manual.on_press(Message::LarpUseManual)
                        } else {
                            use_manual
                        };
                    config = config
                        .push(
                            self.localized_text("Outra instalação do larp-xmem (avançado)")
                                .size(14)
                                .color(theme::TEXT_PRIMARY),
                        )
                        .push(
                            self.localized_text(
                                "Normalmente não é necessário: o Sen614 já encontrou o larp-xmem.",
                            )
                            .size(11)
                            .color(theme::TEXT_MUTED),
                        )
                        .push(manual_input)
                        .push(row![choose_manual, use_manual].spacing(8));
                    if !status.manual && status.previous_version.is_some() {
                        let rollback =
                            button(self.localized_text("Restaurar versão anterior").size(13))
                                .padding([10, 14])
                                .style(theme::secondary_button);
                        let rollback = if idle {
                            rollback.on_press(Message::RollbackLarp)
                        } else {
                            rollback
                        };
                        config = config.push(rollback);
                    }
                    config = config
                        .push(
                            self.localized_text("Detalhes técnicos")
                                .size(14)
                                .color(theme::TEXT_PRIMARY),
                        )
                        .push(
                            self.localized_text(format!(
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
                            self.localized_text(format!(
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
                            self.localized_text(format!(
                                "Logs: {}",
                                xmem::logs_dir()
                                    .parent()
                                    .map(|path| path.join("larp_xmem").display().to_string())
                                    .unwrap_or_default()
                            ))
                            .size(11)
                            .color(theme::TEXT_MUTED),
                        );
                }
            } else {
                config = config.push(
                    self.localized_text("O pacote oficial RC.4 será baixado, verificado (SHA-256), extraído e validado. A pasta do jogo é configurada em Configurações.")
                        .size(12)
                        .color(theme::TEXT_MUTED),
                );
            }
        }
        container(config)
            .padding(16)
            .width(Length::Fixed(620.0))
            .style(theme::card)
            .into()
    }

    fn view_larp_log(&self) -> Element<'_, Message> {
        let status_text = if !self.larp_status_line.is_empty() {
            self.larp_status_line.clone()
        } else if self.game_directory.is_some() {
            "Tudo certo. Clique em Jogar para iniciar.".to_string()
        } else {
            "Configure a pasta do jogo em Configurações para liberar o botão Jogar.".to_string()
        };
        let log_text = if self.larp_logs.is_empty() {
            "Sem linhas de log nesta sessão.".to_string()
        } else {
            self.larp_logs
                .iter()
                .cloned()
                .collect::<Vec<_>>()
                .join("\n")
        };
        let copy_log = button(self.localized_label("copy", "Copiar log (sanitizado)", 12))
            .padding([6, 10])
            .style(theme::secondary_button)
            .on_press(Message::CopyLmbLog);
        let open_logs = button(self.localized_label("folder", "Pasta de logs", 12))
            .padding([6, 10])
            .style(theme::secondary_button)
            .on_press(Message::OpenLmbLogsFolder);
        let mut log_content = column![
            row![
                self.localized_text("Status e log")
                    .size(14)
                    .color(theme::TEXT_PRIMARY),
                Space::new().width(Length::Fill),
                copy_log,
                open_logs,
            ]
            .spacing(8)
            .align_y(Alignment::Center),
        ]
        .spacing(8);
        if self.larp_progress.is_visible() {
            log_content = log_content.push(
                self.larp_progress
                    .view(self.language.translate(self.larp_progress.label())),
            );
        } else {
            log_content = log_content.push(
                self.localized_text(&status_text)
                    .size(13)
                    .color(theme::TEXT_PRIMARY),
            );
        }
        log_content = log_content.push(
            scrollable(
                text(log_text)
                    .font(Font::MONOSPACE)
                    .size(12)
                    .color(theme::TEXT_PRIMARY),
            )
            .height(Length::Fixed(200.0))
            .width(Length::Fill),
        );
        container(log_content)
            .padding(14)
            .width(Length::Fixed(620.0))
            .style(theme::terminal_box)
            .into()
    }

    fn view_lmb(&self) -> Element<'_, Message> {
        let idle = !self.lmb_busy;
        let game_configured = self.game_directory.is_some();
        let (xmem_available, installed, manual) = self
            .lmb_status
            .as_ref()
            .map(|status| (status.xmem_available(), status.installed, status.manual))
            .unwrap_or((false, false, false));
        let (status_label, status_color) = if self.lmb_busy {
            ("Trabalhando…", theme::ACCENT_PURPLE)
        } else if !xmem_available {
            ("Xmem ausente", theme::TEXT_MUTED)
        } else if installed {
            ("Pronto", theme::ACCENT_LIME)
        } else {
            ("Não instalado", theme::TEXT_MUTED)
        };
        let note = if !xmem_available {
            Some("Instale ou adote o Xmem primeiro.")
        } else if installed && !game_configured {
            Some("Configure a pasta do jogo em Configurações para liberar o botão Jogar.")
        } else {
            None
        };
        let primary = if !xmem_available {
            let b = button(
                container(self.localized_text("Instalar larp-more-better").size(15))
                    .width(Length::Fill)
                    .align_x(Alignment::Center),
            )
            .padding([14, 18])
            .width(Length::Fixed(360.0))
            .style(theme::purple_button);
            Element::from(b)
        } else if installed {
            let b = button(
                container(self.localized_text("Jogar (larp-more-better)").size(15))
                    .width(Length::Fill)
                    .align_x(Alignment::Center),
            )
            .padding([14, 18])
            .width(Length::Fixed(360.0))
            .style(theme::play_button);
            let b = if idle && game_configured {
                b.on_press(Message::PlayLmb)
            } else {
                b
            };
            if !manual {
                primary_with_update(
                    b,
                    self.translate("Verificar atualização agora"),
                    idle,
                    Message::UpdateLmb,
                )
            } else {
                Element::from(b)
            }
        } else {
            let b = button(
                container(self.localized_text("Instalar larp-more-better").size(15))
                    .width(Length::Fill)
                    .align_x(Alignment::Center),
            )
            .padding([14, 18])
            .width(Length::Fixed(360.0))
            .style(theme::purple_button);
            let b = if idle {
                b.on_press(Message::InstallLmb)
            } else {
                b
            };
            Element::from(b)
        };
        let frame = self.transition.frame();
        let mut center = port_center(PortHero {
            cover: self.view_port_cover(idle, frame),
            name: "larp-more-better",
            status: self.translate(status_label),
            status_color,
            note: note.map(|note| self.translate(note)),
            detail_alpha: frame.detail_alpha(),
            primary,
            configure: self.config_toggle("larp-more-better"),
            log_toggle: self.log_toggle(),
        });
        if self.config_open {
            center = center.push(self.view_lmb_config());
        }
        let expanded = self.config_open || self.log_open || self.lmb_busy;
        if self.log_open || self.lmb_busy {
            center = center.push(self.view_lmb_log());
        }
        centered_or_scroll(center, expanded)
    }

    fn view_lmb_config(&self) -> Element<'_, Message> {
        let idle = !self.lmb_busy;
        let mut config = column![
            self.localized_text("Configuração do larp-more-better")
                .size(15)
                .color(theme::TEXT_PRIMARY)
        ]
        .spacing(8);
        if !self.lmb_status_line.is_empty() {
            config = config.push(
                self.localized_text(self.lmb_status_line.clone())
                    .size(12)
                    .color(theme::TEXT_PRIMARY),
            );
        }
        if let Some(status) = &self.lmb_status {
            if !status.xmem_available() {
                config = config.push(
                    self.localized_text("Instale ou adote o Xmem primeiro. O larp-more-better reutiliza o runtime e os componentes gráficos do Xmem.")
                        .size(12)
                        .color(theme::TEXT_MUTED),
                );
            } else {
                if status.installed {
                    let source_text = if status.manual {
                        "Usando uma instalação manual do larp-more-better."
                    } else {
                        "Usando a instalação do Fusion."
                    };
                    config = config
                        .push(self.localized_text(source_text).size(12).color(theme::TEXT_MUTED))
                        .push(self.localized_text(self.game_path_text()).size(11).color(theme::TEXT_MUTED))
                        .push(
                            self.localized_text(
                                "Resolução, qualidade, gráficos e ajustes continuam no menu F10 do próprio larp-more-better.",
                            )
                            .size(11)
                            .color(theme::TEXT_MUTED),
                        );
                    let save_input = text_input(
                        self.language
                            .translate_static("Automático (padrão do larp-more-better)"),
                        &self.lmb_save_input,
                    )
                    .padding(10)
                    .on_input(Message::LmbSaveInput)
                    .on_submit(Message::LmbSaveSaveDirectory);
                    let choose_saves = button(self.localized_text("Escolher pasta…").size(13))
                        .padding([10, 14])
                        .style(theme::secondary_button);
                    let choose_saves = if idle && !self.picker_busy {
                        choose_saves.on_press(Message::LmbBrowseSave)
                    } else {
                        choose_saves
                    };
                    let save_saves = button(self.localized_text("Salvar").size(13))
                        .padding([10, 14])
                        .style(theme::secondary_button);
                    let save_saves =
                        if idle && !self.picker_busy && !self.lmb_save_input.trim().is_empty() {
                            save_saves.on_press(Message::LmbSaveSaveDirectory)
                        } else {
                            save_saves
                        };
                    let clear_saves = button(self.localized_text("Usar padrão").size(13))
                        .padding([10, 14])
                        .style(theme::secondary_button);
                    let clear_saves = if idle && !self.picker_busy {
                        clear_saves.on_press(Message::LmbClearSave)
                    } else {
                        clear_saves
                    };
                    let current_save = self
                        .lmb_save_current
                        .as_ref()
                        .map(|path| path.display().to_string())
                        .unwrap_or_else(|| {
                            format!(
                                "Automático ({})",
                                lmb::home(&crate::paths::data_root())
                                    .join("state/data")
                                    .display()
                            )
                        });
                    let console = pick_list(
                        ConsoleProfile::ALL,
                        Some(self.lmb_console),
                        Message::LmbConsole,
                    )
                    .font(Font::DEFAULT)
                    .text_size(13)
                    .padding([8, 12])
                    .width(170)
                    .style(theme::language_picker)
                    .menu_style(theme::language_menu);
                    config = config
                        .push(
                            self.localized_text("Pasta de saves (opcional)")
                                .size(13)
                                .color(theme::TEXT_PRIMARY),
                        )
                        .push(
                            self.localized_text(format!("Pasta de saves em uso: {current_save}"))
                                .size(11)
                                .color(theme::TEXT_MUTED),
                        )
                        .push(
                            self.localized_text(
                                "Escolha a pasta do jogo, a pasta saves ou a pasta 0009000000000001.",
                            )
                            .size(11)
                            .color(theme::TEXT_MUTED),
                        )
                        .push(save_input)
                        .push(row![choose_saves, save_saves, clear_saves].spacing(8))
                        .push(
                            row![
                                column![
                                    self.localized_text("Perfil do console")
                                        .size(14)
                                        .color(theme::TEXT_PRIMARY),
                                    self.localized_text("Series X é o padrão. Series S usa menos memória (6–12 GB de VRAM).")
                                        .size(11)
                                        .color(theme::TEXT_MUTED),
                                ]
                                .spacing(3)
                                .width(Length::Fill),
                                console,
                            ]
                            .spacing(12)
                            .align_y(Alignment::Center),
                        )
                        .push({
                            let toggle = button(
                                self.localized_text(if self.lmb_skip_intro {
                                    "Ativado"
                                } else {
                                    "Desativado"
                                })
                                .size(13),
                            )
                            .padding([8, 16])
                            .style(if self.lmb_skip_intro {
                                theme::purple_button
                            } else {
                                theme::secondary_button
                            });
                            let toggle = if idle {
                                toggle.on_press(Message::LmbSkipIntro(!self.lmb_skip_intro))
                            } else {
                                toggle
                            };
                            row![
                                column![
                                    self.localized_text("Pular abertura do jogo")
                                        .size(14)
                                        .color(theme::TEXT_PRIMARY),
                                    self.localized_text(
                                        "Pula os vídeos iniciais de abertura ao iniciar o larp-more-better."
                                    )
                                    .size(11)
                                    .color(theme::TEXT_MUTED),
                                ]
                                .spacing(3)
                                .width(Length::Fill),
                                toggle,
                            ]
                            .spacing(12)
                            .align_y(Alignment::Center)
                        });
                } else {
                    config = config.push(
                        self.localized_text("O pacote oficial v0.8.1 será baixado, verificado (SHA-256), extraído e validado. A pasta do jogo é configurada em Configurações.")
                            .size(12)
                            .color(theme::TEXT_MUTED),
                    );
                }
                let advanced_toggle = button(
                    self.localized_text(if self.lmb_advanced {
                        "▾ Opções avançadas"
                    } else {
                        "▸ Opções avançadas"
                    })
                    .size(13),
                )
                .padding([8, 12])
                .style(theme::secondary_button)
                .on_press(Message::ToggleLmbAdvanced);
                config = config.push(advanced_toggle);
                if self.lmb_advanced {
                    let manual_input = text_input(
                        self.language.translate_static(
                            "Pasta extraída do larp-more-better (contém bin/larp.exe)",
                        ),
                        &self.lmb_manual_input,
                    )
                    .padding(10)
                    .on_input(Message::LmbManualInput)
                    .on_submit(Message::LmbUseManual);
                    let choose_manual = button(self.localized_text("Escolher pasta…").size(13))
                        .padding([10, 14])
                        .style(theme::secondary_button);
                    let choose_manual = if idle && !self.picker_busy {
                        choose_manual.on_press(Message::LmbBrowseManual)
                    } else {
                        choose_manual
                    };
                    let use_manual = button(self.localized_text("Usar esta instalação").size(13))
                        .padding([10, 14])
                        .style(theme::secondary_button);
                    let use_manual =
                        if idle && !self.picker_busy && !self.lmb_manual_input.trim().is_empty() {
                            use_manual.on_press(Message::LmbUseManual)
                        } else {
                            use_manual
                        };
                    config = config
                        .push(
                            self.localized_text("Outra instalação do larp-more-better (avançado)")
                                .size(14)
                                .color(theme::TEXT_PRIMARY),
                        )
                        .push(
                            self.localized_text(
                                "Selecione uma pasta oficial v0.8.1 já extraída, contendo bin/larp.exe. Nada é movido ou alterado nela.",
                            )
                            .size(11)
                            .color(theme::TEXT_MUTED),
                        )
                        .push(manual_input)
                        .push(row![choose_manual, use_manual].spacing(8));
                    if status.installed && !status.manual {
                        let mut version_actions = row![].spacing(8);
                        let update_btn =
                            button(self.localized_text("Verificar atualização agora").size(13))
                                .padding([10, 14])
                                .style(theme::purple_button);
                        let update_btn = if idle {
                            update_btn.on_press(Message::UpdateLmb)
                        } else {
                            update_btn
                        };
                        version_actions = version_actions.push(update_btn);
                        if status.previous_version.is_some() {
                            let rollback =
                                button(self.localized_text("Restaurar versão anterior").size(13))
                                    .padding([10, 14])
                                    .style(theme::secondary_button);
                            let rollback = if idle {
                                rollback.on_press(Message::RollbackLmb)
                            } else {
                                rollback
                            };
                            version_actions = version_actions.push(rollback);
                        }
                        config = config.push(version_actions);
                    }
                    if status.installed {
                        let port_home = lmb::home(&crate::paths::data_root());
                        let logs = crate::paths::data_root()
                            .join("logs")
                            .join(lmb::contract::PORT_ID);
                        config = config
                            .push(
                                self.localized_text("Detalhes técnicos")
                                    .size(14)
                                    .color(theme::TEXT_PRIMARY),
                            )
                            .push(
                                self.localized_text(format!(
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
                                self.localized_text(format!(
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
                                self.localized_text(format!(
                                    "Configuração: {}",
                                    port_home.join("state/lmb.toml").display()
                                ))
                                .size(11)
                                .color(theme::TEXT_MUTED),
                            )
                            .push(
                                self.localized_text(format!("Logs: {}", logs.display()))
                                    .size(11)
                                    .color(theme::TEXT_MUTED),
                            );
                    }
                }
            }
        } else {
            config = config.push(
                self.localized_text("Não foi possível consultar o estado do larp-more-better.")
                    .size(12)
                    .color(theme::TEXT_MUTED),
            );
        }
        container(config)
            .padding(16)
            .width(Length::Fixed(620.0))
            .style(theme::card)
            .into()
    }

    fn view_lmb_terminal(&self) -> Element<'_, Message> {
        let close_game = button(self.localized_label(
            "stop",
            if self.lmb_cancelling {
                "Fechando jogo…"
            } else {
                "Fechar jogo"
            },
            14,
        ))
        .padding([10, 18])
        .style(theme::danger_button);
        let close_game = if self.lmb_cancelling {
            close_game
        } else {
            close_game.on_press(Message::StopLmbGame)
        };

        let copy_log = button(self.localized_label("copy", "Copiar log", 14))
            .padding([10, 18])
            .style(theme::purple_button)
            .on_press(Message::CopyLmbLog);

        let mut header = row![close_game, copy_log]
            .spacing(12)
            .align_y(Alignment::Center);
        if self.lmb_status_line.starts_with("Log sanitizado copiado") {
            header = header.push(
                self.localized_text(&self.lmb_status_line)
                    .size(12)
                    .color(theme::ACCENT_LIME),
            );
        }

        let body: Element<'_, Message> = if !self.window_focused {
            container(text(""))
                .height(Length::Fill)
                .width(Length::Fill)
                .into()
        } else {
            let content = if self.lmb_terminal_text.is_empty() {
                "Aguardando saída do jogo…"
            } else {
                &self.lmb_terminal_text
            };
            container(
                scrollable(
                    text(content)
                        .font(Font::MONOSPACE)
                        .size(12)
                        .color(theme::TEXT_PRIMARY),
                )
                .anchor_bottom()
                .height(Length::Fill)
                .width(Length::Fill),
            )
            .padding(14)
            .height(Length::Fill)
            .width(Length::Fill)
            .style(theme::terminal_box)
            .into()
        };

        container(column![header, body].spacing(12).height(Length::Fill))
            .padding(16)
            .width(Length::Fill)
            .height(Length::Fill)
            .style(theme::app_root)
            .into()
    }

    fn view_lmb_log(&self) -> Element<'_, Message> {
        let status_text = if !self.lmb_status_line.is_empty() {
            self.lmb_status_line.clone()
        } else if self.game_directory.is_some() {
            "Tudo certo. Clique em Jogar para iniciar.".to_string()
        } else {
            "Configure a pasta do jogo em Configurações para liberar o botão Jogar.".to_string()
        };
        let log_text = if self.lmb_logs.is_empty() {
            "Os detalhes das operações do larp-more-better aparecem aqui.".to_string()
        } else {
            self.lmb_logs.iter().cloned().collect::<Vec<_>>().join("\n")
        };
        let copy_log = button(self.localized_label("copy", "Copiar log (sanitizado)", 12))
            .padding([6, 10])
            .style(theme::secondary_button)
            .on_press(Message::CopyLmbLog);
        let open_logs = button(self.localized_label("folder", "Pasta de logs", 12))
            .padding([6, 10])
            .style(theme::secondary_button)
            .on_press(Message::OpenLmbLogsFolder);
        let mut log_content = column![
            row![
                self.localized_text("Status e log")
                    .size(14)
                    .color(theme::TEXT_PRIMARY),
                Space::new().width(Length::Fill),
                copy_log,
                open_logs,
            ]
            .spacing(8)
            .align_y(Alignment::Center),
        ]
        .spacing(8);
        if self.lmb_progress.is_visible() {
            log_content = log_content.push(
                self.lmb_progress
                    .view(self.language.translate(self.lmb_progress.label())),
            );
        } else {
            log_content = log_content.push(
                self.localized_text(&status_text)
                    .size(13)
                    .color(theme::TEXT_PRIMARY),
            );
        }
        log_content = log_content.push(
            scrollable(
                text(log_text)
                    .font(Font::MONOSPACE)
                    .size(12)
                    .color(theme::TEXT_PRIMARY),
            )
            .height(Length::Fixed(200.0))
            .width(Length::Fill),
        );
        container(log_content)
            .padding(14)
            .width(Length::Fixed(620.0))
            .style(theme::terminal_box)
            .into()
    }

    fn view_settings<'a>(&'a self) -> Element<'a, Message> {
        let choose_game = button(self.localized_text("Escolher pasta…").size(14))
            .padding([10, 16])
            .style(theme::secondary_button);
        let choose_game = if !self.settings_busy && !self.picker_busy {
            choose_game.on_press(Message::BrowseGame)
        } else {
            choose_game
        };
        let validate = button(self.localized_text("Validar e salvar").size(14))
            .padding([10, 16])
            .style(theme::purple_button);
        let validate = if !self.settings_busy && !self.game_input.trim().is_empty() {
            validate.on_press(Message::ValidateGame)
        } else {
            validate
        };
        let close = button(self.localized_text("Fechar").size(14))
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
                self.localized_text("Configurações").size(22).color(theme::TEXT_PRIMARY),
                Space::new().width(Length::Fill),
                close,
            ]
            .align_y(Alignment::Center),
            self.localized_text("Pasta do jogo").size(15).color(theme::TEXT_PRIMARY),
            self.localized_text("Configuração global usada pelo larp-more-better e futuros ports.")
                .size(12)
                .color(theme::TEXT_MUTED),
            text_input(self.language.translate_static("Caminho da pasta do jogo"), &self.game_input)
                .padding(10)
                .on_input(Message::GameInput),
            row![choose_game, validate].spacing(8),
            self.localized_text(&status).size(13).color(theme::TEXT_PRIMARY),
            self.localized_text("Cada port mantém a própria pasta de saves para evitar corrupção. Configure os saves em Configurar no port.")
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

    fn view_confirm_game_legal(&self) -> Element<'_, Message> {
        let confirm = button(self.localized_text("Sim, confirmo").size(14))
            .padding([10, 16])
            .style(theme::purple_button)
            .on_press(Message::ConfirmGameLegal);
        let cancel = button(self.localized_text("Não").size(14))
            .padding([10, 14])
            .style(theme::secondary_button)
            .on_press(Message::CancelGameLegal);
        let content = column![
            self.localized_text("Confirmação de cópia legal")
                .size(22)
                .color(theme::TEXT_PRIMARY),
            self.localized_text("Você confirma que obteve uma cópia legal do jogo e tem direito de usá-lo neste computador?")
                .size(14)
                .color(theme::TEXT_MUTED),
            self.localized_text("Sem essa confirmação, a pasta do jogo não será validada nem salva.")
                .size(12)
                .color(theme::TEXT_MUTED),
            row![confirm, cancel].spacing(10),
        ]
        .spacing(12);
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

    fn view_confirm_lmb_install<'a>(
        &self,
        packages: &[String],
        tools: &[String],
    ) -> Element<'a, Message> {
        let confirm = button(self.localized_text("Autorizar e instalar").size(14))
            .padding([10, 16])
            .style(theme::purple_button)
            .on_press(Message::ConfirmLmbInstall);
        let cancel = button(self.localized_text("Cancelar").size(14))
            .padding([10, 14])
            .style(theme::secondary_button)
            .on_press(Message::CancelLmbInstall);
        let mut content = column![
            self.localized_text("O que falta instalar")
                .size(22)
                .color(theme::TEXT_PRIMARY),
            self.localized_text(
                "O sistema pedirá sua senha (Polkit) para instalar pacotes no host:"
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
                text(packages.join(", "))
                    .size(12)
                    .color(theme::TEXT_PRIMARY),
            );
        }
        if !tools.is_empty() {
            content = content.push(
                self.localized_text("Ferramentas")
                    .size(15)
                    .color(theme::TEXT_PRIMARY),
            );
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

    fn view_confirm_larp_install<'a>(
        &self,
        packages: &[String],
        tools: &[String],
    ) -> Element<'a, Message> {
        let confirm = button(self.localized_text("Autorizar e instalar").size(14))
            .padding([10, 16])
            .style(theme::purple_button)
            .on_press(Message::ConfirmLarpInstall);
        let cancel = button(self.localized_text("Cancelar").size(14))
            .padding([10, 14])
            .style(theme::secondary_button)
            .on_press(Message::CancelLarpInstall);
        let mut content = column![
            self.localized_text("O que falta instalar")
                .size(22)
                .color(theme::TEXT_PRIMARY),
            self.localized_text(
                "O sistema pedirá sua senha (Polkit) para instalar pacotes no host:"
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
                text(packages.join(", "))
                    .size(12)
                    .color(theme::TEXT_PRIMARY),
            );
        }
        if !tools.is_empty() {
            content = content.push(
                self.localized_text("Ferramentas")
                    .size(15)
                    .color(theme::TEXT_PRIMARY),
            );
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
        let confirm = button(self.localized_text("Autorizar e instalar").size(14))
            .padding([10, 16])
            .style(theme::purple_button)
            .on_press(Message::ConfirmXmemInstall);
        let cancel = button(self.localized_text("Cancelar").size(14))
            .padding([10, 14])
            .style(theme::secondary_button)
            .on_press(Message::CancelXmemInstall);
        let mut content = column![
            self.localized_text("O que falta instalar")
                .size(22)
                .color(theme::TEXT_PRIMARY),
            self.localized_text(
                "O sistema pedirá sua senha (Polkit) para instalar pacotes no host:"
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
                text(packages.join(", "))
                    .size(12)
                    .color(theme::TEXT_PRIMARY),
            );
        }
        if !tools.is_empty() {
            content = content.push(
                self.localized_text("Ferramentas")
                    .size(15)
                    .color(theme::TEXT_PRIMARY),
            );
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

struct PortHero<'a> {
    cover: Element<'a, Message>,
    name: &'static str,
    status: String,
    status_color: Color,
    note: Option<String>,
    detail_alpha: f32,
    primary: Element<'a, Message>,
    configure: Element<'a, Message>,
    log_toggle: Element<'a, Message>,
}

fn port_center<'a>(hero: PortHero<'a>) -> iced::widget::Column<'a, Message> {
    let mut center = column![
        hero.cover,
        text(hero.name).size(30).color(transition::with_alpha(
            theme::TEXT_PRIMARY,
            hero.detail_alpha
        )),
        text(hero.status)
            .size(14)
            .color(transition::with_alpha(hero.status_color, hero.detail_alpha)),
    ]
    .spacing(10)
    .align_x(Alignment::Center)
    .width(Length::Fill);
    if let Some(note) = hero.note {
        center = center.push(text(note).size(12).color(transition::with_alpha(
            theme::ACCENT_PURPLE,
            hero.detail_alpha,
        )));
    }
    center
        .push(hero.primary)
        .push(hero.configure)
        .push(hero.log_toggle)
}

fn centered_or_scroll<'a>(
    center: iced::widget::Column<'a, Message>,
    expanded: bool,
) -> Element<'a, Message> {
    if expanded {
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

fn primary_with_lock<'a>(
    button: iced::widget::Button<'a, Message>,
    label: String,
) -> Element<'a, Message> {
    row![Space::new().width(38), button, abandoned_lock(label),]
        .spacing(10)
        .align_y(Alignment::Center)
        .into()
}

fn primary_with_update<'a>(
    play: iced::widget::Button<'a, Message>,
    label: String,
    enabled: bool,
    on_press: Message,
) -> Element<'a, Message> {
    let refresh = button(icons::icon::<Message>("refresh"))
        .padding(10)
        .style(theme::secondary_button);
    let refresh = if enabled {
        refresh.on_press(on_press)
    } else {
        refresh
    };
    let tipped = iced::widget::tooltip(
        refresh,
        text(label).size(12).color(theme::TEXT_PRIMARY),
        iced::widget::tooltip::Position::Top,
    )
    .style(theme::card);
    row![Space::new().width(38), play, tipped]
        .spacing(10)
        .align_y(Alignment::Center)
        .into()
}

fn abandoned_lock<'a>(label: String) -> Element<'a, Message> {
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
        text(label).size(12).color(theme::TEXT_PRIMARY),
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

fn detail_card<'a>(title: String, items: &[String], item_color: Color) -> Element<'a, Message> {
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
    run_with_music(true)
}

pub fn run_without_music() -> Result<(), String> {
    run_with_music(false)
}

fn run_with_music(play_music: bool) -> Result<(), String> {
    #[cfg(feature = "devtools")]
    devtools::init();
    sen614_ui_kit::desktop::ensure_local_integration();
    let _config = crate::settings::load()
        .map_err(|error| format!("Falha ao carregar configuração do Fusion: {error}"))?;
    let result = iced::application(
        move || {
            let mut app = FusionApp::with_music(play_music);
            if play_music {
                app.music.start();
            }
            app
        },
        FusionApp::update,
        FusionApp::view,
    )
    .title(crate::DISPLAY_NAME)
    .theme(Theme::TokyoNight)
    .subscription(FusionApp::subscription)
    .window(iced::window::Settings {
        platform_specific: iced::window::settings::PlatformSpecific {
            application_id: "io.github.senetico.Sen614".into(),
            ..Default::default()
        },
        icon: iced::window::icon::from_file_data(sen614_ui_kit::APP_ICON, None).ok(),
        ..Default::default()
    })
    .exit_on_close_request(false)
    .window_size((900, 760))
    .run()
    .map_err(|error| error.to_string());
    #[cfg(feature = "devtools")]
    devtools::finish();
    result
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn background_window_ignores_controller_navigation() {
        let mut app = FusionApp {
            window_focused: false,
            config_open: true,
            ..FusionApp::default()
        };
        let _ = app.update(Message::Nav(input::NavAction::Back));
        assert!(app.config_open);
        let _ = app.update(Message::WindowFocus(true));
        let _ = app.update(Message::Nav(input::NavAction::Back));
        assert!(!app.config_open);
    }

    #[test]
    fn launched_from_hermes_keeps_fusion_music_disabled() {
        let mut app = FusionApp::with_music(false);
        assert!(!app.music_enabled);
        assert!(app.music.muted);
        let _ = app.update(Message::ToggleMusic);
        assert!(app.music.muted);
    }

    #[test]
    fn standalone_fusion_keeps_music_enabled() {
        let app = FusionApp::with_music(true);
        assert!(app.music_enabled);
        assert!(!app.music.muted);
    }

    #[test]
    fn ports_cycle_with_wraparound() {
        assert_eq!(
            Tab::LarpMoreBetter.step(input::NavAction::Right),
            Tab::LarpMoreBetter
        );
        assert_eq!(
            Tab::LarpMoreBetter.step(input::NavAction::Left),
            Tab::LarpMoreBetter
        );
        assert_eq!(Tab::Preflight.step(input::NavAction::Right), Tab::Preflight);
        assert_eq!(
            Tab::LarpMoreBetter.step(input::NavAction::Confirm),
            Tab::LarpMoreBetter
        );
    }

    #[test]
    fn navigation_switches_ports_and_back_closes_panels_and_preflight() {
        let mut app = FusionApp::default();
        assert_eq!(app.tab, Tab::LarpMoreBetter);
        let _ = app.update(Message::Nav(input::NavAction::Right));
        assert_eq!(app.tab, Tab::LarpMoreBetter);
        assert!(!app.transition.is_active());
        let _ = app.update(Message::ToggleConfig);
        assert!(app.config_open);
        let _ = app.update(Message::Nav(input::NavAction::Back));
        assert!(!app.config_open);
        assert_eq!(app.tab, Tab::LarpMoreBetter);
        let _ = app.update(Message::ToggleLog);
        assert!(app.log_open);
        let _ = app.update(Message::Nav(input::NavAction::Back));
        assert!(!app.log_open);
        let _ = app.update(Message::SelectTab(Tab::Preflight));
        assert_eq!(app.tab, Tab::Preflight);
        let _ = app.update(Message::Nav(input::NavAction::Back));
        assert_eq!(app.tab, Tab::LarpMoreBetter);
    }

    #[test]
    fn game_folder_validation_requires_legal_confirmation_and_can_retry() {
        let mut app = FusionApp {
            settings_open: true,
            game_input: "/tmp/jogo-exemplo".into(),
            ..FusionApp::default()
        };
        let _ = app.update(Message::ValidateGame);
        assert!(app.game_legal_confirm);
        assert!(!app.settings_busy);
        let _ = app.update(Message::Nav(input::NavAction::Back));
        assert!(!app.game_legal_confirm);
        assert!(app.settings_open);
        assert!(!app.settings_busy);
        assert!(app.settings_status.contains("cancelada"));
        let _ = app.update(Message::ValidateGame);
        assert!(app.game_legal_confirm);
    }

    #[test]
    fn language_helper_translates_fusion_ui_text() {
        let app = FusionApp {
            language: crate::i18n::Language::English,
            ..FusionApp::default()
        };
        assert_eq!(app.translate("Pasta do jogo"), "Game folder");
        assert_eq!(
            app.language.translate_static("Validar e salvar"),
            "Validate and save"
        );
        let app = FusionApp {
            language: crate::i18n::Language::Portuguese,
            ..FusionApp::default()
        };
        assert_eq!(app.translate("Pasta do jogo"), "Pasta do jogo");
    }

    #[test]
    fn empty_game_folder_does_not_open_legal_confirmation() {
        let mut app = FusionApp {
            settings_open: true,
            game_input: String::new(),
            ..FusionApp::default()
        };
        let _ = app.update(Message::ValidateGame);
        assert!(!app.game_legal_confirm);
        assert_eq!(app.settings_status, "Informe a pasta do jogo.");
    }
}
