use super::*;
use crate::core::{
    dependencies,
    ports::{self, InstallContext},
};

impl App {
    pub(super) fn start_task(&mut self, action: Action, authorized: bool, after: AfterAction) {
        if self.busy.is_some() {
            return;
        }
        let index = self.selected_port;
        let (tx, rx) = mpsc::channel();
        self.rx = Some(rx);
        self.busy = Some(action);
        self.status = if authorized && after != AfterAction::InstallPort {
            "Instalando dependências…".into()
        } else if action == Action::Install && authorized {
            "Instalando dependências e o PengVIn…".into()
        } else {
            "Verificando dependências…".into()
        };
        if matches!(action, Action::Install | Action::Dependencies) {
            self.progress.start(self.status.clone());
        } else {
            self.progress.reset();
        }
        std::thread::spawn(move || {
            let report = |message: &str| {
                let _ = tx.send(Event::Line(message.into()));
            };
            let ports = ports::catalog();
            let Some(port) = ports.get(index) else {
                let _ = tx.send(Event::Done(Err("Port selecionado não existe".into())));
                return;
            };
            if after == AfterAction::OpenPort
                && !port
                    .status()
                    .map(|status| status.is_installed())
                    .unwrap_or(false)
            {
                let _ = tx.send(Event::Done(Err("Instale o PengVIn antes de abrir".into())));
                return;
            }
            if !authorized {
                match dependencies::plan(port.as_ref()) {
                    Ok(plan) if !plan.supported => {
                        let _ = tx.send(Event::Done(Err(
                            "Distro não suportada para instalação automática de pacotes. Suportadas: Fedora/Nobara, Debian/Ubuntu/Mint/Pop, Arch/Manjaro/EndeavourOS/CachyOS e openSUSE.".into(),
                        )));
                        return;
                    }
                    Ok(plan)
                        if !plan.missing_packages.is_empty() || !plan.missing_tools.is_empty() =>
                    {
                        let _ = tx.send(Event::ConfirmPackages(
                            plan.missing_packages,
                            plan.missing_tools,
                            after,
                        ));
                        return;
                    }
                    Err(error) => {
                        let _ = tx.send(Event::Done(Err(error.to_string())));
                        return;
                    }
                    _ => {}
                }
            }
            let result = match after {
                AfterAction::InstallPort => port
                    .install(&InstallContext { authorized }, &report)
                    .map_err(|error| error.to_string()),
                AfterAction::RepairDependencies => {
                    dependencies::ensure(port.as_ref(), authorized, &report)
                        .map(|()| "Dependências instaladas. Tudo pronto.".to_string())
                        .map_err(|error| error.to_string())
                }
                AfterAction::OpenPort => dependencies::ensure(port.as_ref(), authorized, &report)
                    .and_then(|()| port.open())
                    .map(|()| "Launcher do port aberto.".to_string())
                    .map_err(|error| error.to_string()),
            };
            let _ = tx.send(Event::Done(result));
        });
    }
}

impl App {
    pub(super) fn start_update_check(&mut self) {
        if self.busy.is_some() {
            return;
        }
        let (tx, rx) = mpsc::channel();
        self.rx = Some(rx);
        self.busy = Some(Action::UpdateCheck);
        self.status = "Verificando atualizações…".into();
        std::thread::spawn(move || {
            let result = updater::check();
            match result {
                Ok(Some(info)) => {
                    let _ = tx.send(Event::UpdateAvailable(info));
                }
                Ok(None) => {
                    let _ = tx.send(Event::Done(Ok("Você está na versão mais recente.".into())));
                }
                Err(error) => {
                    let _ = tx.send(Event::Done(Err(format!(
                        "Não foi possível verificar atualizações: {error}"
                    ))));
                }
            }
        });
    }

    pub(super) fn start_update_install(&mut self, info: UpdateInfo) {
        if self.busy.is_some() {
            return;
        }
        let (tx, rx) = mpsc::channel();
        self.rx = Some(rx);
        self.busy = Some(Action::UpdateInstall);
        self.status = "Baixando atualização…".into();
        self.progress.start(self.status.clone());
        std::thread::spawn(move || {
            let report = |message: &str| {
                let _ = tx.send(Event::Line(message.into()));
            };
            let result = updater::install(&info, &report)
                .map(|()| "Atualização instalada. Reinicie o Sen614.".to_string())
                .map_err(|error| error.to_string());
            let _ = tx.send(Event::Done(result));
        });
    }
}
