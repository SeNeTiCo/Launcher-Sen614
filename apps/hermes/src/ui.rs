#[cfg(feature = "devtools")]
mod devtools;
mod legal;
mod view;
mod worker;

use crate::{
    config::{ConfigStore, LauncherConfig},
    core::ports::{self, PortAdapter, PortStatus},
    fusion,
    services::{
        host, paths,
        updater::{self, UpdateInfo},
    },
};
use iced::{Subscription, Task, Theme};
use legal::{LegalLink, LegalPage};
use sen614_manager::ui::{ConfirmDialog, ManagerMessage, ManagerState};
use sen614_ui_kit::{icons, input, music, progress, transition};
use std::{
    collections::VecDeque,
    sync::mpsc::{self, Receiver},
    time::Duration,
};

pub(super) const MAX_TERMINAL_LINES: usize = 200;
const MAX_LINE_CHARS: usize = 1000;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Action {
    Install,
    Dependencies,
    Open,
    UpdateCheck,
    UpdateInstall,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum AfterAction {
    InstallPort,
    RepairDependencies,
    OpenPort,
}

#[derive(Debug, Clone)]
enum Message {
    Tick,
    AnimTick,
    LegalPage(Option<LegalPage>),
    LegalTextPage(usize),
    LegalLink(LegalLink),
    Language(crate::i18n::Language),
    ToggleMusic,
    ToggleLog,
    Nav(input::NavAction),
    WindowFocus(bool),
    Install,
    InstallDependencies,
    ConfirmInstall,
    CancelInstall,
    Open,
    OpenUpdates,
    CloseUpdates,
    OpenFusionPrompt,
    ConfirmOpenFusion,
    CancelOpenFusion,
    ToggleAutoUpdate(bool),
    CheckUpdates,
    InstallUpdate,
    RestartUpdate,
    OpenManager,
    Manager(ManagerMessage),
    CopyLog,
    Close,
}

#[derive(Debug)]
enum ManagerEvent {
    Inventory(sen614_manager::inventory::Inventory),
    Picker(Result<Option<std::path::PathBuf>, String>),
    ActionDone(Result<String, String>),
}

#[derive(Debug)]
enum Event {
    Line(String),
    ConfirmPackages(Vec<String>, Vec<String>, AfterAction),
    UpdateAvailable(UpdateInfo),
    Done(Result<String, String>),
}

struct PendingInstall {
    packages: Vec<String>,
    tools: Vec<String>,
    after: AfterAction,
}

pub struct App {
    legal_page: Option<LegalPage>,
    legal_text_page: usize,
    music: music::Music,
    transition: transition::Transition,
    ports: Vec<Box<dyn PortAdapter>>,
    selected_port: usize,
    config: LauncherConfig,
    status: String,
    logs: VecDeque<String>,
    progress: progress::InstallProgress,
    busy: Option<Action>,
    rx: Option<Receiver<Event>>,
    confirm_packages: Option<PendingInstall>,
    port_status: Option<PortStatus>,
    missing_packages: Vec<String>,
    missing_tools: Vec<String>,
    deps_supported: bool,
    updates_open: bool,
    fusion_prompt_open: bool,
    show_log: bool,
    window_focused: bool,
    available_update: Option<UpdateInfo>,
    update_installed: bool,
    manager: ManagerState,
    manager_rx: Option<Receiver<ManagerEvent>>,
}

fn store() -> ConfigStore {
    ConfigStore::new(paths::config_path())
}

impl Default for App {
    fn default() -> Self {
        let ports = ports::catalog();
        let config = store().load().unwrap_or_default();
        crate::config::apply_runtime_paths(&config);
        let port_status = ports.first().and_then(|port| port.status().ok());
        let mut app = Self {
            legal_page: None,
            legal_text_page: 0,
            music: music::Music::default(),
            transition: transition::Transition::default(),
            ports,
            selected_port: 0,
            config,
            status: String::new(),
            logs: VecDeque::new(),
            progress: progress::InstallProgress::default(),
            busy: None,
            rx: None,
            confirm_packages: None,
            port_status,
            missing_packages: Vec::new(),
            missing_tools: Vec::new(),
            deps_supported: true,
            updates_open: false,
            fusion_prompt_open: false,
            show_log: false,
            window_focused: true,
            available_update: None,
            update_installed: false,
            manager: ManagerState::default(),
            manager_rx: None,
        };
        if app
            .port_status
            .as_ref()
            .is_some_and(PortStatus::is_installed)
        {
            app.refresh_plan();
        }
        app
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
    fn current_port(&self) -> &dyn PortAdapter {
        self.ports[self.selected_port].as_ref()
    }
    fn select_port(&mut self, index: usize) {
        if self.busy.is_none() && index < self.ports.len() && index != self.selected_port {
            self.selected_port = index;
            self.show_log = false;
            self.logs.clear();
            self.status.clear();
            self.progress.reset();
            self.refresh_status();
            self.refresh_plan();
        }
    }
    fn move_selection(&mut self, direction: i8) {
        if self.busy.is_some() || self.ports.is_empty() {
            return;
        }
        let next = stepped_index(self.selected_port, self.ports.len(), direction);
        if next != self.selected_port {
            self.select_port(next);
            self.transition.start(direction);
        }
    }
    fn handle_nav(&mut self, action: input::NavAction) -> Task<Message> {
        use input::NavAction;
        if !self.window_focused {
            return Task::none();
        }
        if self.confirm_packages.is_some() {
            return match action {
                NavAction::Back => self.update(Message::CancelInstall),
                NavAction::Confirm => self.update(Message::ConfirmInstall),
                _ => Task::none(),
            };
        }
        if self.fusion_prompt_open {
            return match action {
                NavAction::Back => self.update(Message::CancelOpenFusion),
                NavAction::Confirm => self.update(Message::ConfirmOpenFusion),
                _ => Task::none(),
            };
        }
        if self.updates_open {
            return if action == NavAction::Back {
                self.update(Message::CloseUpdates)
            } else {
                Task::none()
            };
        }
        if let Some(page) = self.legal_page {
            if action == NavAction::Back {
                let back = if page == LegalPage::About {
                    None
                } else if page == LegalPage::ThirdPartyFull {
                    Some(LegalPage::ThirdParty)
                } else {
                    Some(LegalPage::About)
                };
                return self.update(Message::LegalPage(back));
            }
            return Task::none();
        }
        if self.show_log && action == NavAction::Back {
            self.show_log = false;
            return Task::none();
        }
        if self.busy.is_some() {
            return Task::none();
        }
        match action {
            NavAction::Left | NavAction::Up => {
                self.move_selection(-1);
                Task::none()
            }
            NavAction::Right | NavAction::Down => {
                self.move_selection(1);
                Task::none()
            }
            NavAction::Confirm => {
                let confirmed = if self
                    .port_status
                    .as_ref()
                    .is_some_and(PortStatus::is_installed)
                {
                    Message::Open
                } else {
                    Message::Install
                };
                self.update(confirmed)
            }
            NavAction::Back => Task::none(),
        }
    }
    fn line(&mut self, text: &str) {
        for line in text.lines() {
            if self.logs.len() >= MAX_TERMINAL_LINES {
                self.logs.pop_front();
            }
            self.logs
                .push_back(line.chars().take(MAX_LINE_CHARS).collect());
        }
    }
    fn refresh_status(&mut self) {
        self.port_status = self.current_port().status().ok();
    }
    fn refresh_plan(&mut self) {
        self.missing_packages.clear();
        self.missing_tools.clear();
        self.deps_supported = true;
        if !self
            .port_status
            .as_ref()
            .is_some_and(PortStatus::is_installed)
        {
            return;
        }
        match crate::core::dependencies::plan(self.current_port()) {
            Ok(plan) if plan.supported => {
                self.missing_packages = plan.missing_packages;
                self.missing_tools = plan.missing_tools;
            }
            Ok(_) => self.deps_supported = false,
            Err(_) => self.deps_supported = false,
        }
    }
    fn save(&mut self) -> Result<(), String> {
        self.config.validate().map_err(|e| e.to_string())?;
        store().save(&self.config).map_err(|e| e.to_string())
    }
    fn update(&mut self, message: Message) -> Task<Message> {
        #[cfg(feature = "devtools")]
        devtools::message(&message, self);
        let task = self.update_inner(message);
        #[cfg(feature = "devtools")]
        devtools::message_done(self);
        task
    }
    fn update_inner(&mut self, message: Message) -> Task<Message> {
        match message {
            Message::Tick => {
                self.progress.tick();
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
                                    self.refresh_status();
                                    self.refresh_plan();
                                    self.start_manager_refresh();
                                }
                                Err(err) => {
                                    if self.manager.data_prompt.is_some() {
                                        self.manager.set_prompt_error(err);
                                    } else {
                                        let prefix =
                                            if self.config.language == crate::i18n::Language::English {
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
                let events: Vec<_> = self
                    .rx
                    .as_ref()
                    .map(|rx| rx.try_iter().collect())
                    .unwrap_or_default();
                for event in events {
                    #[cfg(feature = "devtools")]
                    devtools::event(&event, self);
                    match event {
                        Event::Line(line) => {
                            self.status = line.chars().take(240).collect();
                            self.progress.advance_from_line(&line);
                            self.line(&line);
                        }
                        Event::ConfirmPackages(packages, tools, after) => {
                            self.busy = None;
                            self.confirm_packages = Some(PendingInstall {
                                packages,
                                tools,
                                after,
                            });
                            self.status = "Autorize a instalação do que falta.".into();
                            self.progress.pause_for_confirm(self.status.clone());
                        }
                        Event::UpdateAvailable(info) => {
                            self.busy = None;
                            self.status = format!("Atualização disponível: {}", info.version);
                            self.progress.reset();
                            self.line(&self.status.clone());
                            self.available_update = Some(info.clone());
                            self.config.last_update_check = Some(updater::now_epoch());
                            let _ = self.save();
                            if self.config.auto_update && host::inside_flatpak() {
                                self.start_update_install(info);
                            }
                        }
                        Event::Done(result) => {
                            let action = self.busy.take();
                            if action == Some(Action::UpdateCheck) {
                                self.config.last_update_check = Some(updater::now_epoch());
                                let _ = self.save();
                            }
                            let succeeded = result.is_ok();
                            self.status = result.unwrap_or_else(|e| format!("Erro: {e}"));
                            if matches!(
                                action,
                                Some(Action::Install | Action::Dependencies | Action::UpdateInstall)
                            ) {
                                self.progress.finish(succeeded, self.status.clone());
                            } else {
                                self.progress.reset();
                            }
                            if !succeeded {
                                self.show_log = true;
                            }
                            if action == Some(Action::UpdateInstall) && succeeded {
                                self.update_installed = true;
                                self.available_update = None;
                            }
                            self.line(&self.status.clone());
                            self.refresh_status();
                            self.refresh_plan();
                        }
                    }
                }
                if self.busy.is_none()
                    && self.confirm_packages.is_none()
                    && self.config.auto_update
                    && self.config.update_due(updater::now_epoch())
                {
                    self.start_update_check();
                }
            }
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
                    let _ = host::command("/usr/bin/xdg-open").arg(link.url()).status();
                });
            }
            Message::Language(language) => {
                if self.busy.is_none() {
                    let previous = self.config.language;
                    self.config.language = language;
                    if let Err(error) = self.save() {
                        self.config.language = previous;
                        self.status = format!("Falha ao salvar o idioma: {error}");
                    }
                }
            }
            Message::AnimTick => {}
            Message::WindowFocus(focused) => self.window_focused = focused,
            Message::ToggleMusic => self.music.toggle(),
            Message::ToggleLog => self.show_log = !self.show_log,
            Message::Nav(action) => return self.handle_nav(action),
            Message::Install => {
                if self.busy.is_none() && self.confirm_packages.is_none() {
                    self.logs.clear();
                    self.start_task(Action::Install, false, AfterAction::InstallPort);
                }
            }
            Message::InstallDependencies => {
                if self.busy.is_none() && self.confirm_packages.is_none() {
                    self.start_task(Action::Dependencies, false, AfterAction::RepairDependencies);
                }
            }
            Message::ConfirmInstall => {
                if let Some(pending) = self.confirm_packages.take()
                    && self.busy.is_none()
                {
                    let action = match pending.after {
                        AfterAction::InstallPort => Action::Install,
                        AfterAction::RepairDependencies => Action::Dependencies,
                        AfterAction::OpenPort => Action::Open,
                    };
                    self.start_task(action, true, pending.after);
                }
            }
            Message::CancelInstall => {
                if self.busy.is_none() {
                    self.confirm_packages = None;
                    self.progress.reset();
                    self.status = "Instalação cancelada.".into();
                }
            }
            Message::Open => {
                if self.busy.is_none() && self.confirm_packages.is_none() {
                    self.start_task(Action::Open, false, AfterAction::OpenPort);
                }
            }
            Message::OpenUpdates => {
                if self.legal_page.is_none() {
                    self.updates_open = true;
                }
            }
            Message::CloseUpdates => {
                self.updates_open = false;
            }
            Message::OpenManager => {
                if self.busy.is_none() && self.confirm_packages.is_none() {
                    self.manager.open = true;
                    self.manager.status.clear();
                    self.start_manager_refresh();
                }
            }
            Message::Manager(msg) => {
                self.handle_manager_message(msg);
            }
            Message::OpenFusionPrompt => {
                if self.busy.is_none()
                    && self.confirm_packages.is_none()
                    && self.legal_page.is_none()
                    && !self.updates_open
                {
                    self.fusion_prompt_open = true;
                }
            }
            Message::CancelOpenFusion => {
                self.fusion_prompt_open = false;
            }
            Message::ConfirmOpenFusion => {
                if self.busy.is_none() && self.fusion_prompt_open {
                    self.fusion_prompt_open = false;
                    match fusion::launch() {
                        Ok(()) => {
                            self.music.shutdown();
                            return iced::exit();
                        }
                        Err(error) => {
                            self.status = format!("Não foi possível abrir o Fusion: {error}");
                            self.line(&self.status.clone());
                        }
                    }
                }
            }
            Message::ToggleAutoUpdate(enabled) => {
                if self.busy.is_none() {
                    self.config.auto_update = enabled;
                    if let Err(error) = self.save() {
                        self.status = format!("Falha ao salvar a preferência: {error}");
                    } else if enabled
                        && self.config.update_due(updater::now_epoch())
                        && self.busy.is_none()
                    {
                        self.start_update_check();
                    }
                }
            }
            Message::CheckUpdates => {
                if self.busy.is_none() && self.confirm_packages.is_none() {
                    self.start_update_check();
                }
            }
            Message::InstallUpdate => {
                if self.busy.is_none()
                    && self.confirm_packages.is_none()
                    && let Some(info) = self.available_update.clone()
                {
                    self.start_update_install(info);
                }
            }
            Message::RestartUpdate => {
                if self.update_installed && self.busy.is_none() {
                    match updater::restart() {
                        Ok(()) => {
                            self.music.shutdown();
                            return iced::exit();
                        }
                        Err(error) => self.status = format!("Erro ao reiniciar: {error}"),
                    }
                }
            }
            Message::CopyLog => {
                let text = self.logs.iter().cloned().collect::<Vec<_>>().join("\n");
                let text = if text.is_empty() {
                    self.status.clone()
                } else {
                    text
                };
                self.status = "Log copiado.".into();
                return iced::clipboard::write(text);
            }
            Message::Close => {
                if self.busy.is_some() {
                    self.status = "Aguarde a operação terminar antes de fechar.".into();
                } else {
                    let _ = self.save();
                    self.music.shutdown();
                    return iced::exit();
                }
            }
        }
        Task::none()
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
        let english = self.config.language == crate::i18n::Language::English;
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
                    .map(|p| std::path::PathBuf::from(p.input.trim()))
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
                    let result = sen614_core::services::folder_picker::pick_folder(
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
                    let path = std::path::PathBuf::from(&trimmed);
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

    fn subscription(&self) -> Subscription<Message> {
        let interval = if self.busy.is_some() || self.manager.busy {
            Duration::from_millis(150)
        } else {
            Duration::from_secs(2)
        };
        let mut subscriptions = vec![
            iced::time::every(interval).map(|_| Message::Tick),
            iced::window::close_requests().map(|_| Message::Close),
            input::keyboard_subscription().map(Message::Nav),
            input::gamepad_subscription().map(Message::Nav),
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
}

fn stepped_index(current: usize, len: usize, direction: i8) -> usize {
    if len == 0 {
        return 0;
    }
    if direction < 0 {
        (current + len - 1) % len
    } else {
        (current + 1) % len
    }
}

pub fn run() -> Result<(), String> {
    #[cfg(feature = "devtools")]
    devtools::init();
    crate::services::host::require_regular_user().map_err(|e| e.to_string())?;
    sen614_ui_kit::desktop::ensure_local_integration();
    let result = iced::application(
        || {
            let mut app = App::default();
            app.music.start();
            if app.config.auto_update && app.config.update_due(updater::now_epoch()) {
                app.start_update_check();
            }
            app
        },
        App::update,
        App::view,
    )
    .title(crate::DISPLAY_NAME)
    .theme(Theme::TokyoNight)
    .subscription(App::subscription)
    .window(iced::window::Settings {
        platform_specific: iced::window::settings::PlatformSpecific {
            application_id: "io.github.senetico.Sen614".into(),
            ..Default::default()
        },
        icon: iced::window::icon::from_file_data(sen614_ui_kit::APP_ICON, None).ok(),
        ..Default::default()
    })
    .exit_on_close_request(false)
    .window_size((980, 760))
    .run()
    .map_err(|e| e.to_string());
    #[cfg(feature = "devtools")]
    devtools::finish();
    result
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn ui_log_memory_is_bounded() {
        let mut app = App::default();
        for _ in 0..500 {
            app.line(&format!("{}\u{1b}[0m", "x".repeat(3000)));
        }
        assert_eq!(app.logs.len(), MAX_TERMINAL_LINES);
        assert!(app.logs.iter().all(|s| s.len() <= MAX_LINE_CHARS));
        assert!(app.logs.iter().all(|s| !s.contains('\u{1b}')));
    }
    #[test]
    fn language_selection_changes_display() {
        let mut app = App::default();
        app.config.language = crate::i18n::Language::English;
        assert_eq!(app.translate("Instalar PengVIn"), "Install PengVIn");
    }
    #[test]
    fn fusion_prompt_opens_and_cancels_without_launching() {
        let mut app = App::default();
        let _ = app.update(Message::OpenFusionPrompt);
        assert!(app.fusion_prompt_open);
        let _ = app.update(Message::CancelOpenFusion);
        assert!(!app.fusion_prompt_open);
    }
    #[test]
    fn selection_cycles_with_wraparound() {
        assert_eq!(stepped_index(0, 3, 1), 1);
        assert_eq!(stepped_index(2, 3, 1), 0);
        assert_eq!(stepped_index(0, 3, -1), 2);
        assert_eq!(stepped_index(0, 0, 1), 0);
    }
    #[test]
    fn navigation_cancels_fusion_prompt_with_back() {
        let mut app = App::default();
        let _ = app.update(Message::OpenFusionPrompt);
        assert!(app.fusion_prompt_open);
        let _ = app.update(Message::Nav(input::NavAction::Back));
        assert!(!app.fusion_prompt_open);
    }
    #[test]
    fn background_window_ignores_navigation() {
        let mut app = App::default();
        let _ = app.update(Message::OpenFusionPrompt);
        app.window_focused = false;
        let _ = app.update(Message::Nav(input::NavAction::Back));
        assert!(app.fusion_prompt_open);
        let _ = app.update(Message::WindowFocus(true));
        let _ = app.update(Message::Nav(input::NavAction::Back));
        assert!(!app.fusion_prompt_open);
    }
    #[test]
    fn log_starts_hidden_and_back_closes_it() {
        let mut app = App::default();
        assert!(!app.show_log);
        let _ = app.update(Message::ToggleLog);
        assert!(app.show_log);
        let _ = app.update(Message::Nav(input::NavAction::Back));
        assert!(!app.show_log);
    }
}
