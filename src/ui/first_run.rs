//! First-installation screen using the existing installer.
use super::{App, Message, Port, theme};
use iced::{
    Alignment, Background, Border, Color, Element, Length, Shadow, Theme, Vector,
    widget::{Space, button, column, container, image},
};

impl App {
    pub(super) fn view_first_run(&self) -> Element<'_, Message> {
        static COVER: std::sync::OnceLock<image::Handle> = std::sync::OnceLock::new();
        let artwork = image(
            COVER
                .get_or_init(|| {
                    image::Handle::from_bytes(
                        include_bytes!("../../assets/images/port-cover.png").as_slice(),
                    )
                })
                .clone(),
        )
        .width(344)
        .height(460)
        .content_fit(iced::ContentFit::Contain)
        .border_radius(12);

        let cover = button(artwork)
            .padding(8)
            .on_press(Message::SelectPort(Port::Xmem))
            .style(|_: &Theme, status| {
                let hovered = matches!(status, button::Status::Hovered | button::Status::Pressed);
                button::Style {
                    background: Some(Background::Color(theme::BG_CARD)),
                    border: Border {
                        color: if hovered {
                            theme::ACCENT_LIME
                        } else {
                            theme::ACCENT_PURPLE
                        },
                        width: 2.0,
                        radius: 20.0.into(),
                    },
                    shadow: Shadow {
                        color: Color::from_rgba(
                            0.36,
                            0.15,
                            0.75,
                            if hovered { 0.38 } else { 0.22 },
                        ),
                        offset: Vector::new(0.0, 14.0),
                        blur_radius: 70.0,
                    },
                    ..Default::default()
                }
            });
        let installing = self.busy.is_some();
        let caption = if installing {
            self.status.as_str()
        } else {
            "Instalar"
        };
        let install = button(
            container(
                self.localized_text(caption)
                    .size(if installing { 17 } else { 22 }),
            )
            .center_x(Length::Fill),
        )
        .width(360)
        .padding([18, 24])
        .style(theme::play_button);
        let install = if installing {
            install
        } else {
            install.on_press(Message::FirstInstall)
        };

        let mut center = column![cover, Space::new().height(10), install]
            .spacing(18)
            .align_x(Alignment::Center);
        if self.first_install_attempted {
            center = center.push(
                self.localized_text(self.status.as_str())
                    .size(13)
                    .width(360)
                    .color(theme::TEXT_MUTED),
            );
        }
        container(center)
            .center_x(Length::Fill)
            .center_y(Length::Fill)
            .padding(32)
            .style(|_: &Theme| container::Style {
                background: Some(Background::Gradient(
                    iced::gradient::Linear::new(iced::Radians(0.45))
                        .add_stop(0.0, theme::BG_APP)
                        .add_stop(0.52, Color::from_rgb(0.095, 0.055, 0.16))
                        .add_stop(1.0, theme::BG_APP)
                        .into(),
                )),
                ..Default::default()
            })
            .into()
    }
}
