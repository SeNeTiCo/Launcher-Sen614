mod first_run;
mod icons;
mod legal;
mod music;
mod port_setup;
mod settings;
mod theme;
mod view;
mod worker;
use crate::{
    core::{
        execution::{self, RunMode},
        graphics_runtime::{self, Operation as RuntimeOperation},
        installation::Installer,
        versions,
    },
    models::{
        config::{LauncherConfig, SupportPreference},
        graphics::FrameGeneration,
    },
    services::{
        processes,
        session::{self, SessionEvent},
        storage::ConfigStore,
    },
};
use iced::{Subscription, Task, Theme};
use legal::{LegalLink, LegalPage};
use std::{
    collections::VecDeque,
    path::PathBuf,
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, Ordering},
        mpsc::{self, Receiver},
    },
    time::{Duration, Instant},
};

pub(super) const MAX_TERMINAL_LINES: usize = 100;
const MAX_LINE_CHARS: usize = 1000;

pub(super) struct TerminalBuffer {
    lines: VecDeque<String>,
    version: u64,
}
impl TerminalBuffer {
    fn new() -> Self {
        Self {
            lines: VecDeque::with_capacity(MAX_TERMINAL_LINES),
            version: 0,
        }
    }
    pub(super) fn push(&mut self, text: &str) {
        let clean = session::strip_ansi(text);
        for line in clean.lines() {
            if self.lines.len() >= MAX_TERMINAL_LINES {
                self.lines.pop_front();
            }
            self.lines
                .push_back(line.chars().take(MAX_LINE_CHARS).collect());
        }
        self.version = self.version.wrapping_add(1);
    }
    pub(super) fn clear(&mut self) {
        self.lines.clear();
        self.version = self.version.wrapping_add(1);
    }
    fn snapshot(&self) -> (u64, String) {
        let mut out = String::new();
        for (i, line) in self.lines.iter().enumerate() {
            if i > 0 {
                out.push('\n');
            }
            out.push_str(line);
        }
        (self.version, out)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Port {
    Xmem,
    LarpCity,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Action {
    Select,
    Confirm,
    Install,
    Reinstall,
    Uninstall,
    Prepare,
    Play,
    Update,
    UpdateTest,
    Rollback,
    Runtime(RuntimeOperation),
}
impl Port {
    fn supports(self, action: Action) -> bool {
        if self == Self::Xmem {
            return action != Action::UpdateTest
                && action != Action::Runtime(RuntimeOperation::FollowRadv);
        }
        matches!(
            action,
            Action::Select
                | Action::Confirm
                | Action::Install
                | Action::Play
                | Action::Update
                | Action::UpdateTest
                | Action::Rollback
                | Action::Runtime(_)
        )
    }
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
enum SettingsSection {
    #[default]
    Essentials,
    Advanced,
    Profiles,
}
#[derive(Debug, Clone)]
enum Message {
    Tick,
    LegalPage(Option<LegalPage>),
    LegalTextPage(usize),
    LegalLink(LegalLink),
    FirstInstall,
    ToggleMusic,
    Language(crate::i18n::Language),
    Game(String),
    OpenPortSetup,
    PortDirectory(String),
    SaveDirectory(String),
    BrowseSave,
    SavePicked(Result<String, String>),
    ValidateSave,
    SaveValidated(Result<String, String>),
    BrowsePort,
    PortPicked(Result<String, String>),
    ValidatePort,
    PortValidated(Result<String, String>),
    SettingsSection(SettingsSection),
    OpenSettings,
    CloseSettings,
    ApplySettings,
    MangoHudTotalFps(bool),
    Preset(crate::models::graphics::QualityPreset),
    Setting(String, String),
    ProfileName(String),
    SelectProfile(crate::models::profiles::Profile),
    CreateProfile,
    UpdateProfile,
    DeleteProfile,
    Packages(bool),
    Frame(FrameGeneration),
    Run(Action),
    SelectPort(Port),
    CopyLog,
    Copied(Result<(String, u64, bool), String>),
    OpenLogsFolder,
    WindowFocused(bool),
    Cancel,
    Browse,
    Star,
    AlreadyStarred,
    DismissStarPopup,
    Close,
}
enum Event {
    Line(String),
    Playing,
    Progress(u64, Option<u64>),
    Done(Result<String, String>),
    Selected(String),
}
pub struct App {
    legal_page: Option<LegalPage>,
    legal_text_page: usize,
    first_run: bool,
    first_install_attempted: bool,
    music: music::Music,
    port: Port,
    mangohud_available: bool,
    settings_section: SettingsSection,
    settings_open: bool,
    port_setup_open: bool,
    port_directory: String,
    save_directory: String,
    port_picking: bool,
    profiles: crate::models::profiles::Library,
    selected_profile: Option<crate::models::profiles::Profile>,
    profile_name: String,
    delete_armed: bool,
    root: String,
    game: String,
    config: LauncherConfig,
    status: String,
    logs: VecDeque<String>,
    terminal: Arc<Mutex<TerminalBuffer>>,
    terminal_text: String,
    terminal_version: u64,
    window_active: bool,
    cancelling: bool,
    busy: Option<Action>,
    rx: Option<Receiver<Event>>,
    cancel: Arc<AtomicBool>,
    packages: bool,
    started: Instant,
    show_star_popup: bool,
    progress: Option<(u64, u64)>,
    copying: bool,
}
fn store(root: &str) -> ConfigStore {
    ConfigStore::new(PathBuf::from(root).join("config.toml"))
}
fn needs_initial_setup(root: &std::path::Path, config: &LauncherConfig) -> bool {
    !config.initial_setup_complete
        && !crate::core::port::installed(root, config)
        && !root.join("version-state.toml").is_file()
}
impl Default for App {
    fn default() -> Self {
        let root = std::env::var_os("XDG_DATA_HOME")
            .map(PathBuf::from)
            .filter(|p| p.is_absolute())
            .unwrap_or_else(|| {
                PathBuf::from(std::env::var_os("HOME").unwrap_or_default()).join(".local/share")
            })
            .join("victory-xmem-launcher")
            .to_string_lossy()
            .into_owned();
        let loaded = store(&root).load();
        let status = loaded
            .as_ref()
            .err()
            .map(ToString::to_string)
            .unwrap_or_default();
        let mut config = loaded.unwrap_or_default();
        let already_installed = crate::core::port::installed(std::path::Path::new(&root), &config);
        let first_run = needs_initial_setup(std::path::Path::new(&root), &config);
        config.initial_setup_complete |= already_installed;

        let show_star_popup = config.support_preference != SupportPreference::AlreadyStarred;
        Self {
            legal_page: None,
            legal_text_page: 0,
            first_run,
            first_install_attempted: false,
            music: music::Music::default(),
            port: Port::Xmem,
            mangohud_available: crate::services::mangohud::available(),
            settings_section: SettingsSection::Essentials,
            settings_open: false,
            port_setup_open: false,
            port_directory: String::new(),
            save_directory: String::new(),
            port_picking: false,
            profiles: Default::default(),
            selected_profile: None,
            profile_name: String::new(),
            delete_armed: false,
            game: config
                .game_directory
                .as_ref()
                .map(|p| p.display().to_string())
                .unwrap_or_default(),
            root,
            config,
            status,
            logs: VecDeque::new(),
            terminal: Arc::new(Mutex::new(TerminalBuffer::new())),
            terminal_text: String::new(),
            terminal_version: 0,
            window_active: true,
            cancelling: false,
            busy: None,
            rx: None,
            cancel: Arc::new(AtomicBool::new(false)),
            packages: false,
            started: Instant::now(),
            show_star_popup,
            progress: None,
            copying: false,
        }
    }
}
impl App {
    fn translate(&self, value: impl ToString) -> String {
        self.config.language.translate(&value.to_string())
    }
    fn localized_text(&self, value: impl ToString) -> iced::widget::Text<'static> {
        iced::widget::text(self.translate(value))
    }
    fn localized_label(
        &self,
        name: &str,
        caption: impl ToString,
        size: u32,
    ) -> iced::Element<'static, Message> {
        icons::label(name, self.translate(caption), size)
    }
    fn line(&mut self, s: String) {
        let clean = session::strip_ansi(&s);
        for line in clean.lines() {
            self.logs
                .push_back(line.chars().take(MAX_LINE_CHARS).collect());
        }
        while self.logs.len() > MAX_TERMINAL_LINES {
            self.logs.pop_front();
        }
    }
    fn sync_terminal(&mut self) {
        if let Ok(buf) = self.terminal.lock()
            && buf.version != self.terminal_version
        {
            let (version, text) = buf.snapshot();
            self.terminal_version = version;
            self.terminal_text = text;
        }
    }
    fn release_terminal_view(&mut self) {
        if !self.terminal_text.is_empty() {
            self.terminal_text = String::new();
        }
        self.terminal_version = 0;
    }
    fn account(&mut self) {
        let seconds = self.started.elapsed().as_secs();
        self.config.support_elapsed_seconds =
            self.config.support_elapsed_seconds.saturating_add(seconds);
        self.started += Duration::from_secs(seconds);
    }
    fn log_root(&self) -> crate::error::Result<PathBuf> {
        match self.port {
            Port::Xmem => Ok(PathBuf::from(&self.root)),
            Port::LarpCity => crate::core::larpcity::log_root(std::path::Path::new(&self.root)),
        }
    }
    fn save(&mut self) -> Result<(), String> {
        self.account();
        self.config.validate().map_err(|e| e.to_string())?;
        Installer::new(self.root.clone().into()).map_err(|e| e.to_string())?; // claiming is performed by selecting/configuration, never by writing into arbitrary directories
        if versions::managed(std::path::Path::new(&self.root)).is_err() {
            Installer::new(self.root.clone().into())
                .map_err(|e| e.to_string())?
                .claim_root()
                .map_err(|e| e.to_string())?;
        }
        if versions::managed(std::path::Path::new(&self.root)).is_err() {
            return Err(
                "Selecione e confirme a pasta do jogo antes de salvar preferências.".into(),
            );
        }
        let lock = processes::exclusive_lock(&PathBuf::from(&self.root).join("install.lock"))
            .map_err(|e| e.to_string())?;
        store(&self.root).load().map_err(|e| e.to_string())?;
        let result = store(&self.root)
            .save(&self.config)
            .map_err(|e| e.to_string());
        // Release explicitly before closing: a concurrently spawned child may
        // briefly inherit the descriptor until exec closes it.
        lock.unlock().map_err(|e| e.to_string())?;
        drop(lock);
        result
    }
    fn update(&mut self, message: Message) -> Task<Message> {
        if matches!(
            message,
            Message::SaveDirectory(_)
                | Message::BrowseSave
                | Message::SavePicked(_)
                | Message::ValidateSave
                | Message::SaveValidated(_)
                | Message::OpenPortSetup
                | Message::PortDirectory(_)
                | Message::BrowsePort
                | Message::PortPicked(_)
                | Message::ValidatePort
                | Message::PortValidated(_)
        ) {
            if self.busy.is_none() && !self.copying {
                return self.port_setup_update(message);
            }
            return Task::none();
        }
        if matches!(
            message,
            Message::SettingsSection(_)
                | Message::OpenSettings
                | Message::CloseSettings
                | Message::ApplySettings
                | Message::MangoHudTotalFps(_)
                | Message::Preset(_)
                | Message::Setting(_, _)
                | Message::ProfileName(_)
                | Message::SelectProfile(_)
                | Message::CreateProfile
                | Message::UpdateProfile
                | Message::DeleteProfile
        ) {
            if self.busy.is_none() && !self.copying {
                self.settings_update(message);
            }
            return Task::none();
        }
        match message {
            Message::LegalPage(page) => {
                self.legal_page = page;
                self.legal_text_page = 0;
                return iced::widget::operation::snap_to(
                    iced::widget::Id::new("legal-document"),
                    iced::widget::operation::RelativeOffset::START,
                );
            }
            Message::LegalTextPage(page) => {
                if self.legal_page == Some(LegalPage::ThirdPartyFull) {
                    self.legal_text_page = page.min(legal::full_notice_pages().len() - 1);
                    return iced::widget::operation::snap_to(
                        iced::widget::Id::new("legal-document"),
                        iced::widget::operation::RelativeOffset::START,
                    );
                }
            }
            Message::LegalLink(link) => {
                std::thread::spawn(move || {
                    let _ = processes::command("/usr/bin/xdg-open")
                        .arg(link.url())
                        .status();
                });
            }
            Message::ToggleMusic => self.music.toggle(),
            Message::Language(language) => {
                if self.busy.is_none() && !self.port_picking && !self.copying {
                    let previous = self.config.language;
                    self.config.language = language;
                    if let Err(error) = self.save() {
                        self.config.language = previous;
                        self.status = format!("Falha ao salvar o idioma: {error}");
                    }
                }
            }
            Message::FirstInstall => {
                if self.first_run && self.busy.is_none() {
                    self.first_install_attempted = true;
                    // The single Install action authorizes the existing dependency
                    // installer; Fedora still performs system authentication.
                    self.packages = true;
                    self.run(Action::Install);
                }
            }

            Message::SaveDirectory(_)
            | Message::BrowseSave
            | Message::SavePicked(_)
            | Message::ValidateSave
            | Message::SaveValidated(_)
            | Message::OpenPortSetup
            | Message::PortDirectory(_)
            | Message::BrowsePort
            | Message::PortPicked(_)
            | Message::ValidatePort
            | Message::PortValidated(_) => {}
            Message::SettingsSection(_)
            | Message::OpenSettings
            | Message::CloseSettings
            | Message::ApplySettings
            | Message::MangoHudTotalFps(_)
            | Message::Preset(_)
            | Message::Setting(_, _)
            | Message::ProfileName(_)
            | Message::SelectProfile(_)
            | Message::CreateProfile
            | Message::UpdateProfile
            | Message::DeleteProfile => {}
            Message::CopyLog => {
                if self.copying {
                    return Task::none();
                }
                let root = match self.log_root() {
                    Ok(root) => root,
                    Err(error) => {
                        self.status = error.to_string();
                        return Task::none();
                    }
                };
                self.copying = true;
                let (tx, rx) = iced::futures::channel::oneshot::channel();
                std::thread::spawn(move || {
                    let result = crate::services::log_copy::copy_game_log_file(&root)
                        .map(|f| (f.path.display().to_string(), f.bytes, f.copied_as_file))
                        .map_err(|e| e.to_string());
                    let _ = tx.send(result);
                });
                return Task::perform(
                    async move {
                        rx.await
                            .unwrap_or_else(|_| Err("Falha ao preparar arquivo de log".into()))
                    },
                    Message::Copied,
                );
            }
            Message::Copied(result) => {
                self.copying = false;
                match result {
                    Ok((path, bytes, true)) => {
                        self.status = format!(
                            "Arquivo .txt copiado para colar (Ctrl+V): {} ({bytes} bytes).",
                            std::path::Path::new(&path)
                                .file_name()
                                .and_then(|n| n.to_str())
                                .unwrap_or("log-completo.txt")
                        );
                    }
                    Ok((path, bytes, false)) => {
                        self.status =
                            format!("Arquivo .txt salvo ({bytes} bytes). Caminho copiado: {path}");
                        return iced::clipboard::write(path);
                    }
                    Err(error) => self.status = format!("Não foi possível copiar o log: {error}"),
                }
            }
            Message::OpenLogsFolder => {
                let logs = match self.log_root() {
                    Ok(root) => root.join("logs"),
                    Err(error) => {
                        self.status = error.to_string();
                        return Task::none();
                    }
                };
                std::thread::spawn(move || {
                    let _ = std::fs::create_dir_all(&logs);
                    let _ = processes::command("/usr/bin/xdg-open").arg(logs).status();
                });
            }
            Message::WindowFocused(focused) => {
                self.window_active = focused;
                if self.busy == Some(Action::Play) {
                    if focused {
                        self.sync_terminal();
                    } else {
                        self.release_terminal_view();
                    }
                }
            }
            Message::Browse => self.run(Action::Select),
            Message::Game(s) => self.game = s,
            Message::Packages(v) => self.packages = v,
            Message::Frame(v) => {
                self.config.graphics.frame_generation = v;
                if let Err(e) = self.save() {
                    self.status = e;
                }
            }
            Message::SelectPort(port) => {
                if self.busy.is_none() && !self.copying && self.port != port {
                    self.port = port;
                    self.logs.clear();
                    self.status.clear();
                    self.progress = None;
                }
            }
            Message::Run(a) => {
                if self.busy.is_some() || self.copying || self.port_picking {
                    return Task::none();
                }
                self.run(if a == Action::Select && !self.game.is_empty() {
                    Action::Confirm
                } else {
                    a
                });
            }
            Message::Cancel => {
                self.cancelling = true;
                self.cancel.store(true, Ordering::Relaxed);
                self.status = "Solicitando encerramento do jogo…".into();
            }
            Message::DismissStarPopup => {
                self.show_star_popup = false;
            }
            Message::AlreadyStarred => {
                self.config.support_preference = SupportPreference::AlreadyStarred;
                self.show_star_popup = false;
                self.status = self
                    .save()
                    .map(|()| "Obrigado pelo apoio! Não mostraremos mais o aviso.".into())
                    .unwrap_or_else(|e| e);
            }
            Message::Star => {
                std::thread::spawn(|| {
                    let _ = processes::command("/usr/bin/xdg-open")
                        .arg("https://github.com/SeNeTiCo/launcher-Sen614")
                        .status();
                });
            }
            Message::Close => {
                if self.busy.is_some() || self.port_picking {
                    self.status = "Aguarde a operação ou encerre o jogo antes de fechar.".into();
                } else {
                    crate::services::log_copy::cleanup_temp_copy();
                    let _ = self.save();
                    return iced::exit();
                }
            }
            Message::Tick => {
                let mut minimize = None;
                let events: Vec<_> = self
                    .rx
                    .as_ref()
                    .map(|rx| rx.try_iter().take(128).collect())
                    .unwrap_or_default();
                for event in events {
                    match event {
                        Event::Line(s) => {
                            self.status =
                                s.lines().last().unwrap_or("").chars().take(240).collect();
                            self.line(s);
                        }
                        Event::Selected(s) => {
                            self.game = s;
                            self.config = store(&self.root).load().unwrap_or_default();
                        }
                        Event::Progress(n, total) => self.progress = total.map(|t| (n, t)),
                        Event::Playing => {
                            self.window_active = false;
                            self.release_terminal_view();
                            minimize = Some(true);
                        }
                        Event::Done(result) => {
                            let played = self.busy == Some(Action::Play);
                            if self.first_run
                                && self.busy == Some(Action::Install)
                                && result.is_ok()
                                && crate::core::port::installed(
                                    std::path::Path::new(&self.root),
                                    &self.config,
                                )
                            {
                                self.first_run = false;
                                self.config.initial_setup_complete = true;
                                self.show_star_popup = false;
                            }

                            self.busy = None;
                            self.cancelling = false;
                            self.status = result.unwrap_or_else(|e| format!("Erro: {e}"));
                            self.line(self.status.clone());
                            self.account();
                            if played {
                                self.music.start();
                                self.window_active = true;
                                self.release_terminal_view();
                                if let Ok(mut buf) = self.terminal.lock() {
                                    buf.clear();
                                }
                                minimize = Some(false);
                            }
                        }
                    }
                }
                if self.busy == Some(Action::Play) && self.window_active {
                    self.sync_terminal();
                }
                if self.busy.is_none() {
                    self.account();
                    let _ = self.save();
                }
                if let Some(minimized) = minimize {
                    return iced::window::latest().then(move |id| {
                        id.map(|id| iced::window::minimize(id, minimized))
                            .unwrap_or_else(Task::none)
                    });
                }
            }
        }
        Task::none()
    }
    fn subscription(&self) -> Subscription<Message> {
        let interval = if self.busy.is_some() {
            Duration::from_secs(1)
        } else {
            Duration::from_secs(60)
        };
        Subscription::batch([
            iced::time::every(interval).map(|_| Message::Tick),
            iced::window::close_requests().map(|_| Message::Close),
            iced::event::listen_with(|event, _status, _id| match event {
                iced::Event::Window(iced::window::Event::Focused) => {
                    Some(Message::WindowFocused(true))
                }
                iced::Event::Window(iced::window::Event::Unfocused) => {
                    Some(Message::WindowFocused(false))
                }
                _ => None,
            }),
        ])
    }
}
impl std::fmt::Display for FrameGeneration {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "{}",
            match self {
                Self::Off => "Desligado",
                Self::Standard => "Padrão",
                Self::MachineLearning => "Aprendizado de máquina",
            }
        )
    }
}
pub fn run() -> Result<(), String> {
    processes::require_regular_user().map_err(|e| e.to_string())?;
    iced::application(
        || {
            let mut app = App::default();
            app.music.start();
            app
        },
        App::update,
        App::view,
    )
    .title("Launcher Sen614")
    .theme(Theme::TokyoNight)
    .subscription(App::subscription)
    .window(iced::window::Settings {
        platform_specific: iced::window::settings::PlatformSpecific {
            application_id: "victory-xmem-launcher".into(),
            ..Default::default()
        },
        icon: iced::window::icon::from_file_data(
            include_bytes!("../assets/images/app-icon.png"),
            None,
        )
        .ok(),
        ..Default::default()
    })
    .exit_on_close_request(false)
    .window_size((1180, 900))
    .run()
    .map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn larp_enables_install_without_using_xmem_maintenance_actions() {
        for action in [
            Action::Play,
            Action::Select,
            Action::Confirm,
            Action::Install,
        ] {
            assert!(Port::LarpCity.supports(action));
        }
        for action in [Action::Reinstall, Action::Uninstall, Action::Prepare] {
            assert!(!Port::LarpCity.supports(action));
            assert!(Port::Xmem.supports(action));
        }
    }

    #[test]
    fn language_selection_changes_display_and_persists_without_a_game_folder() {
        let temp = crate::test_support::temporary();
        let mut app = App {
            root: temp.0.join("installation").display().to_string(),
            config: LauncherConfig::default(),
            ..App::default()
        };
        let _ = app.update(Message::Language(crate::i18n::Language::English));
        assert_eq!(app.config.language, crate::i18n::Language::English);
        assert_eq!(
            store(&app.root).load().unwrap().language,
            crate::i18n::Language::English
        );
        assert_eq!(app.translate("Verificar e atualizar"), "Check and update");
        let _ = app.update(Message::Language(crate::i18n::Language::Portuguese));
        assert_eq!(
            app.config.language,
            crate::i18n::Language::Portuguese,
            "{}",
            app.status
        );

        assert_eq!(
            app.translate("Verificar e atualizar"),
            "Verificar e atualizar"
        );
    }

    #[test]
    fn initial_screen_skips_existing_ports_and_completed_setups() {
        let temp = crate::test_support::temporary();
        let mut config = LauncherConfig::default();
        assert!(needs_initial_setup(&temp.0, &config));
        config.initial_setup_complete = true;
        assert!(!needs_initial_setup(&temp.0, &config));
        config.initial_setup_complete = false;
        let exe = temp
            .0
            .join("versions")
            .join(crate::models::version::INITIAL_XMEM_COMMIT)
            .join("target/x86_64-pc-windows-msvc/release/victory.exe");
        std::fs::create_dir_all(exe.parent().unwrap()).unwrap();
        std::fs::write(&exe, "fixture").unwrap();
        assert!(!needs_initial_setup(&temp.0, &config));
        std::fs::remove_file(exe).unwrap();
        std::fs::write(temp.0.join("version-state.toml"), "retained").unwrap();
        assert!(!needs_initial_setup(&temp.0, &config));
    }

    #[test]
    fn failed_first_install_keeps_the_initial_screen() {
        let temp = crate::test_support::temporary();
        let (tx, rx) = mpsc::sync_channel(1);
        tx.send(Event::Done(Err("Falha de instalação".into())))
            .unwrap();
        let mut app = App {
            root: temp.0.display().to_string(),
            config: LauncherConfig::default(),
            first_run: true,
            busy: Some(Action::Install),
            rx: Some(rx),
            ..App::default()
        };
        let _ = app.update(Message::Tick);
        assert!(app.first_run);
        assert!(!app.config.initial_setup_complete);
        assert!(app.busy.is_none());
        assert!(app.status.contains("Falha de instalação"));
    }
    #[test]
    fn port_setup_and_graphics_have_distinct_navigation() {
        let temp = crate::test_support::temporary();
        let mut app = App {
            root: temp.0.display().to_string(),
            ..App::default()
        };
        let _ = app.update(Message::OpenPortSetup);
        assert!(app.port_setup_open);
        assert!(!app.settings_open);
        let _ = app.update(Message::CloseSettings);
        assert!(!app.port_setup_open && !app.settings_open);
        let _ = app.update(Message::OpenSettings);
        assert!(app.settings_open);
        assert!(!app.port_setup_open);
        let _ = app.update(Message::SettingsSection(SettingsSection::Advanced));
        assert_eq!(app.settings_section, SettingsSection::Advanced);
        let _ = app.update(Message::CloseSettings);
        let _ = app.update(Message::OpenSettings);
        assert_eq!(app.settings_section, SettingsSection::Essentials);
    }
    #[test]
    fn ui_log_memory_is_bounded() {
        let mut app = App::default();
        for _ in 0..2500 {
            app.line(format!("\u{1b}[32m{}\u{1b}[0m", "x".repeat(3000)));
        }
        assert_eq!(app.logs.len(), MAX_TERMINAL_LINES);
        assert!(app.logs.iter().all(|s| s.len() <= MAX_LINE_CHARS));
        assert!(app.logs.iter().all(|s| !s.contains('\u{1b}')));
    }
    #[test]
    fn terminal_buffer_keeps_last_100_clean_lines() {
        let mut buf = TerminalBuffer::new();
        for i in 0..250 {
            buf.push(&format!("\u{1b}[32mlinha {i}\u{1b}[0m\n"));
        }
        assert_eq!(buf.lines.len(), MAX_TERMINAL_LINES);
        assert_eq!(buf.lines.front().map(String::as_str), Some("linha 150"));
        assert_eq!(buf.lines.back().map(String::as_str), Some("linha 249"));
    }
    #[test]
    fn github_settings_reject_credentials_and_extra_paths() {
        let mut config = LauncherConfig::default();
        for url in [
            "http://github.com/a/b",
            "https://github.com/a/b?token=secret",
            "https://github.com/a/b/extra",
        ] {
            config.github_url = Some(url.into());
            assert!(config.validate().is_err());
        }
        config.github_url = Some("https://github.com/example/launcher".into());
        assert!(config.validate().is_ok());
    }
}
