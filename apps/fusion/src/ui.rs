use iced::{
    Alignment, Element, Length, Task, Theme,
    widget::{Space, button, column, container, row, text},
};
use sen614_ui_kit::theme;

struct FusionApp;

#[derive(Debug, Clone)]
enum Message {
    Close,
}

impl FusionApp {
    fn update(&mut self, message: Message) -> Task<Message> {
        match message {
            Message::Close => iced::exit(),
        }
    }

    fn view(&self) -> Element<'_, Message> {
        let badge = container(text("EXPERIMENTAL").size(11).color(theme::TEXT_DARK))
            .padding([5, 10])
            .style(|_theme| container::Style {
                background: Some(iced::Background::Color(theme::ACCENT_LIME)),
                border: iced::Border {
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

        let placeholder = container(
            column![
                text("Nenhum port experimental instalado ainda.")
                    .size(17)
                    .color(theme::TEXT_PRIMARY),
                text(
                    "Os ports antigos (Xmem e larp-xmem) e os adaptadores do Fusion serão adicionados nas próximas fases. O Hermes continua separado e só abre ports com launcher oficial.",
                )
                .size(13)
                .color(theme::TEXT_MUTED),
            ]
            .spacing(8),
        )
        .padding(18)
        .width(Length::Fill)
        .style(theme::card);

        let close = button(text("Fechar").size(14))
            .padding([10, 16])
            .style(theme::secondary_button)
            .on_press(Message::Close);

        let body = column![header, placeholder, close]
            .spacing(18)
            .width(Length::Fill);

        container(body)
            .padding(24)
            .width(Length::Fill)
            .height(Length::Fill)
            .style(theme::app_root)
            .into()
    }
}

pub fn run() -> Result<(), String> {
    let _config = crate::config::load_or_init(&crate::paths::config_path())
        .map_err(|error| format!("Falha ao carregar configuração do Fusion: {error}"))?;
    iced::application(FusionApp::default, FusionApp::update, FusionApp::view)
        .title("Sen614 Fusion — Experimental")
        .theme(Theme::TokyoNight)
        .window(iced::window::Settings {
            platform_specific: iced::window::settings::PlatformSpecific {
                application_id: "sen614-fusion".into(),
                ..Default::default()
            },
            icon: iced::window::icon::from_file_data(sen614_ui_kit::APP_ICON, None).ok(),
            ..Default::default()
        })
        .window_size((720, 480))
        .run()
        .map_err(|error| error.to_string())
}

impl Default for FusionApp {
    fn default() -> Self {
        Self
    }
}
