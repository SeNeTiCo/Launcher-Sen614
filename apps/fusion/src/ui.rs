use std::{
    sync::mpsc::{self, Receiver},
    time::Duration,
};

use iced::{
    Alignment, Background, Border, Color, Element, Length, Subscription, Task, Theme,
    widget::{Space, button, column, container, row, scrollable, text},
};
use sen614_ui_kit::theme;

use crate::preflight::{self, Check, Report, ReportStatus};

struct FusionApp {
    report: Option<Report>,
    error: Option<String>,
    rx: Option<Receiver<Result<Report, String>>>,
    busy: bool,
}

#[derive(Debug, Clone)]
enum Message {
    Tick,
    Refresh,
    Close,
}

impl Default for FusionApp {
    fn default() -> Self {
        let mut app = Self {
            report: None,
            error: None,
            rx: None,
            busy: false,
        };
        app.start_check();
        app
    }
}

impl FusionApp {
    fn start_check(&mut self) {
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
                Task::none()
            }
            Message::Refresh => {
                if !self.busy {
                    self.start_check();
                }
                Task::none()
            }
            Message::Close => iced::exit(),
        }
    }

    fn subscription(&self) -> Subscription<Message> {
        iced::time::every(Duration::from_millis(150)).map(|_| Message::Tick)
    }

    fn view(&self) -> Element<'_, Message> {
        let status = self.report.as_ref().map(|report| report.status);
        let status_label = if self.busy {
            "VERIFICANDO"
        } else if let Some(status) = status {
            status.label()
        } else {
            "ERRO"
        };
        let status_color = match status {
            Some(ReportStatus::Compatible) => theme::ACCENT_LIME,
            Some(ReportStatus::Missing) => theme::ACCENT_PURPLE,
            Some(ReportStatus::Unsupported) => Color::from_rgb(0.95, 0.38, 0.38),
            None => theme::TEXT_MUTED,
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

        let mut body = column![header].spacing(16).width(Length::Fill);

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
            refresh.on_press(Message::Refresh)
        };
        let close = button(text("Fechar").size(14))
            .padding([10, 16])
            .style(theme::secondary_button)
            .on_press(Message::Close);
        body = body.push(row![refresh, close].spacing(10));

        container(scrollable(body).width(Length::Fill).height(Length::Fill))
            .padding(24)
            .width(Length::Fill)
            .height(Length::Fill)
            .style(theme::app_root)
            .into()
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
        .window_size((860, 720))
        .run()
        .map_err(|error| error.to_string())
}
