use super::*;
impl App {
    pub(super) fn run(&mut self, action: Action) {
        let port = self.port;
        if self.busy.is_some() || !port.supports(action) {
            return;
        }
        if matches!(
            action,
            Action::Play
                | Action::Prepare
                | Action::Install
                | Action::Reinstall
                | Action::Uninstall
                | Action::Update
        ) && let Err(e) = self.save()
        {
            self.status = e;
            return;
        }
        let root = PathBuf::from(&self.root);
        let game = self.game.clone();
        let packages = self.packages;
        let language = self.config.language;
        let cancel = Arc::new(AtomicBool::new(false));
        self.cancel = cancel.clone();
        self.cancelling = false;
        let terminal = self.terminal.clone();
        if action == Action::Play {
            self.music.pause();
            if let Ok(mut buf) = terminal.lock() {
                buf.clear();
            }
            self.terminal_text.clear();
            self.terminal_version = 0;
            self.window_active = true;
        }
        let (tx, rx) = mpsc::sync_channel(128);
        self.rx = Some(rx);
        self.busy = Some(action);
        self.progress = None;
        self.status = if action == Action::Play {
            "Iniciando jogo…".into()
        } else {
            "Operação em andamento…".into()
        };
        if action == Action::Play {
            self.show_star_popup = false;
        }
        std::thread::spawn(move || {
            let report = |s: &str| {
                let _ = tx.try_send(Event::Line(s.into()));
            };
            let confirm = |current: &str, candidate: &str| {
                let prompt = language.translate("Aplicar esta atualização ao port selecionado?");
                let current_label = language.translate("Versão em uso");
                let candidate_label = language.translate("Versão disponível");
                let title = language.translate("Verificar e atualizar");
                let message = format!(
                    "{prompt}\n\n{current_label}\n{current}\n\n{candidate_label}\n{candidate}"
                );
                let status = processes::command("/usr/bin/kdialog")
                    .args(["--title", &title, "--yesno", &message])
                    .status()
                    .map_err(|e| crate::error::LauncherError::io("/usr/bin/kdialog", e))?;
                match status.code() {
                    Some(0) => Ok(true),
                    Some(1) => Ok(false),
                    _ => Err(crate::error::LauncherError::Validation(
                        "Não foi possível abrir a confirmação de atualização".into(),
                    )),
                }
            };
            let result: Result<String, String> = (|| {
                match action {
                    Action::Confirm => {
                        execution::select_game(&root, std::path::Path::new(&game))
                            .map_err(|e| e.to_string())?;
                        let _ = tx.send(Event::Selected(game.clone()));
                    }
                    Action::Select => {
                        let selected = processes::command("/usr/bin/kdialog")
                            .args(
                                [
                                    "--title",
                                    "Selecionar pasta do jogo",
                                    "--getexistingdirectory",
                                ]
                                .map(|arg| language.translate(arg)),
                            )
                            .output()
                            .map_err(|e| e.to_string())?;
                        if !selected.status.success() {
                            return Ok("Seleção cancelada".into());
                        }
                        let path = String::from_utf8(selected.stdout)
                            .map_err(|e| e.to_string())?
                            .trim_end_matches('\n')
                            .to_owned();
                        execution::select_game(&root, std::path::Path::new(&path))
                            .map_err(|e| e.to_string())?;
                        let _ = tx.send(Event::Selected(path));
                    }
                    Action::Install if port == Port::LarpCity => {
                        return crate::core::larpcity::install(&root, packages, report)
                            .map_err(|e| e.to_string());
                    }
                    Action::Install | Action::Reinstall | Action::Uninstall => {
                        let config = ConfigStore::new(root.join("config.toml"))
                            .load()
                            .map_err(|e| e.to_string())?;
                        if action == Action::Uninstall {
                            let confirmed = processes::command("/usr/bin/kdialog")
                                .args(["--title", "Desinstalar port", "--yesno", "Remover somente o executável do port selecionado? Dependências, extras, código-fonte, caches, jogo e saves serão preservados."].map(|arg| language.translate(arg)))
                                .status().map_err(|e| e.to_string())?;
                            if !confirmed.success() {
                                return Ok("Desinstalação cancelada".into());
                            }
                        }
                        if action != Action::Install || crate::core::port::retained(&root, &config)
                        {
                            crate::core::port::maintain(&root, action != Action::Uninstall, report)
                                .map_err(|e| e.to_string())?;
                            return Ok(if action == Action::Uninstall {
                                "Port desinstalado. Dependências, extras, jogo e saves preservados."
                            } else {
                                "Port reinstalado. Dependências e extras preservados."
                            }
                            .into());
                        }
                        Installer::new(root.clone())
                            .and_then(|i| i.run(packages, report))
                            .map_err(|e| e.to_string())?;
                    }
                    Action::Update | Action::UpdateTest => {
                        if port == Port::LarpCity {
                            return crate::core::larpcity::update(
                                &root,
                                action == Action::UpdateTest,
                                report,
                                confirm,
                            )
                            .map_err(|e| e.to_string());
                        }
                        return crate::core::updates::apply_main(&root, report, confirm)
                            .map_err(|e| e.to_string());
                    }
                    Action::Rollback => {
                        if port == Port::LarpCity {
                            return crate::core::larpcity::rollback(&root)
                                .map_err(|e| e.to_string());
                        }
                        return crate::core::port_updates::rollback(&root, report)
                            .map_err(|e| e.to_string());
                    }
                    Action::Runtime(operation) => {
                        let port = if port == Port::LarpCity {
                            graphics_runtime::Port::LarpCity
                        } else {
                            graphics_runtime::Port::Xmem
                        };
                        return graphics_runtime::run(&root, port, operation, confirm, report)
                            .map_err(|e| e.to_string());
                    }
                    Action::Play | Action::Prepare => {
                        let task = if port == Port::LarpCity {
                            crate::core::larpcity::start(root.clone())
                        } else {
                            execution::start(
                                root.clone(),
                                if action == Action::Play {
                                    vec![RunMode::Play]
                                } else {
                                    vec![RunMode::Shaders, RunMode::Warm]
                                },
                            )
                        };
                        loop {
                            if cancel.load(Ordering::Relaxed) {
                                task.cancel();
                            }
                            match task.events.recv_timeout(Duration::from_millis(200)) {
                                Ok(SessionEvent::Started {
                                    low_resource: true, ..
                                }) => {
                                    let _ = tx.send(Event::Playing);
                                }
                                Ok(SessionEvent::Output(line)) => {
                                    if action == Action::Play {
                                        if let Ok(mut buf) = terminal.lock() {
                                            buf.push(&line);
                                        }
                                    } else {
                                        report(&line);
                                    }
                                }
                                Ok(SessionEvent::Progress {
                                    completed,
                                    total,
                                    unit,
                                }) if action != Action::Play => {
                                    let _ = tx.try_send(Event::Progress(completed, total));
                                    report(&format!(
                                        "{unit}: {completed} / {}",
                                        total.map(|n| n.to_string()).unwrap_or_else(|| "?".into())
                                    ));
                                }
                                Err(mpsc::RecvTimeoutError::Disconnected) => break,
                                _ => {}
                            }
                        }
                        let outcome = task.wait().map_err(|e| e.to_string())?;
                        if outcome.cancelled {
                            return Ok(if action == Action::Play {
                                "Jogo encerrado pelo usuário.".into()
                            } else {
                                "Operação cancelada pelo usuário.".into()
                            });
                        }
                        if !outcome.success {
                            return Err(format!(
                                "Encerrado inesperadamente (código {:?}). Log: {}",
                                outcome.code,
                                outcome.log.display()
                            ));
                        }
                        if action == Action::Play {
                            return Ok("Jogo encerrado.".into());
                        }
                    }
                }
                if crate::core::reference::selected(&root) {
                    return Ok(
                        "Ambiente existente: LauncherDoRafa/xmem · saves e runtime originais"
                            .into(),
                    );
                }
                let version = versions::load(&root)
                    .map(|s| format!("Versão ativa: {}", s.current.commit))
                    .unwrap_or_else(|e| e.to_string());
                let _ = game;
                Ok(version)
            })();
            let _ = tx.send(Event::Done(result));
        });
    }
}
