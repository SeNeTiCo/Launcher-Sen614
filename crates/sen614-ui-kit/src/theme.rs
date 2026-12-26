use iced::{
    Background, Border, Color, Theme,
    widget::{button, container},
};

pub const BG_APP: Color = Color::from_rgb(0.047, 0.043, 0.067);
pub const BG_CARD: Color = Color::from_rgb(0.078, 0.071, 0.114);
pub const BG_CARD_ALT: Color = Color::from_rgb(0.075, 0.068, 0.114);
pub const BORDER_SUBTLE: Color = Color::from_rgb(0.153, 0.137, 0.220);
pub const ACCENT_PURPLE: Color = Color::from_rgb(0.545, 0.361, 0.965);
pub const ACCENT_LIME: Color = Color::from_rgb(0.620, 0.941, 0.102);
pub const ACCENT_LIME_HOVER: Color = Color::from_rgb(0.700, 0.980, 0.220);
pub const TEXT_PRIMARY: Color = Color::from_rgb(0.953, 0.957, 0.980);
pub const TEXT_MUTED: Color = Color::from_rgb(0.635, 0.620, 0.725);
pub const TEXT_DARK: Color = Color::from_rgb(0.055, 0.055, 0.075);

pub fn app_root(_theme: &Theme) -> container::Style {
    container::Style {
        background: Some(Background::Color(BG_APP)),
        text_color: Some(TEXT_PRIMARY),
        ..Default::default()
    }
}

pub fn card(_theme: &Theme) -> container::Style {
    container::Style {
        background: Some(Background::Color(BG_CARD)),
        text_color: Some(TEXT_PRIMARY),
        border: Border {
            color: BORDER_SUBTLE,
            width: 1.0,
            radius: 14.0.into(),
        },
        ..Default::default()
    }
}

pub fn sidebar(_theme: &Theme) -> container::Style {
    container::Style {
        background: Some(Background::Color(BG_CARD_ALT)),
        text_color: Some(TEXT_PRIMARY),
        border: Border {
            color: BORDER_SUBTLE,
            width: 1.0,
            radius: 14.0.into(),
        },
        ..Default::default()
    }
}

pub fn cover_card(active: bool) -> impl Fn(&Theme, button::Status) -> button::Style {
    move |_theme, status| {
        let (bg, border, width) = if active {
            (Color::from_rgb(0.13, 0.11, 0.21), ACCENT_LIME, 2.0)
        } else {
            match status {
                button::Status::Hovered | button::Status::Pressed => {
                    (Color::from_rgb(0.13, 0.11, 0.20), ACCENT_PURPLE, 1.5)
                }
                button::Status::Disabled => (BG_CARD_ALT, BORDER_SUBTLE, 1.0),
                button::Status::Active => (BG_CARD, BORDER_SUBTLE, 1.0),
            }
        };
        button::Style {
            background: Some(Background::Color(bg)),
            text_color: TEXT_PRIMARY,
            border: Border {
                color: border,
                width,
                radius: 16.0.into(),
            },
            ..Default::default()
        }
    }
}

pub fn port_card(active: bool) -> impl Fn(&Theme, button::Status) -> button::Style {
    move |_theme, status| {
        let (bg, border) = if active {
            (Color::from_rgb(0.13, 0.11, 0.21), ACCENT_LIME)
        } else {
            match status {
                button::Status::Hovered | button::Status::Pressed => {
                    (Color::from_rgb(0.13, 0.11, 0.20), ACCENT_PURPLE)
                }
                _ => (BG_CARD, BORDER_SUBTLE),
            }
        };
        button::Style {
            background: Some(Background::Color(bg)),
            text_color: TEXT_PRIMARY,
            border: Border {
                color: border,
                width: if active { 1.0 } else { 0.0 },
                radius: 14.0.into(),
            },
            ..Default::default()
        }
    }
}

pub fn terminal_box(_theme: &Theme) -> container::Style {
    container::Style {
        background: Some(Background::Color(BG_CARD_ALT)),
        text_color: Some(TEXT_PRIMARY),
        border: Border {
            color: BORDER_SUBTLE,
            width: 1.0,
            radius: 10.0.into(),
        },
        ..Default::default()
    }
}

pub fn modal_card(_theme: &Theme) -> container::Style {
    container::Style {
        background: Some(Background::Color(BG_CARD)),
        text_color: Some(TEXT_PRIMARY),
        border: Border {
            color: ACCENT_PURPLE,
            width: 1.5,
            radius: 16.0.into(),
        },
        ..Default::default()
    }
}

pub fn play_button(_theme: &Theme, status: button::Status) -> button::Style {
    let (bg, text_color) = match status {
        button::Status::Disabled => (Color::from_rgb(0.18, 0.22, 0.14), TEXT_MUTED),
        button::Status::Hovered | button::Status::Pressed => (ACCENT_LIME_HOVER, TEXT_DARK),
        button::Status::Active => (ACCENT_LIME, TEXT_DARK),
    };
    button::Style {
        background: Some(Background::Color(bg)),
        text_color,
        border: Border {
            color: Color::TRANSPARENT,
            width: 0.0,
            radius: 10.0.into(),
        },
        ..Default::default()
    }
}

pub fn purple_button(_theme: &Theme, status: button::Status) -> button::Style {
    let (bg, border, text_color) = match status {
        button::Status::Disabled => (BG_CARD_ALT, BORDER_SUBTLE, TEXT_MUTED),
        button::Status::Hovered | button::Status::Pressed => (
            Color::from_rgb(0.22, 0.15, 0.36),
            ACCENT_PURPLE,
            TEXT_PRIMARY,
        ),
        button::Status::Active => (
            Color::from_rgb(0.15, 0.11, 0.25),
            ACCENT_PURPLE,
            TEXT_PRIMARY,
        ),
    };
    button::Style {
        background: Some(Background::Color(bg)),
        text_color,
        border: Border {
            color: border,
            width: 1.5,
            radius: 10.0.into(),
        },
        ..Default::default()
    }
}

pub fn secondary_button(_theme: &Theme, status: button::Status) -> button::Style {
    let (bg, border, text_color) = match status {
        button::Status::Disabled => (BG_CARD_ALT, Color::from_rgb(0.14, 0.13, 0.20), TEXT_MUTED),
        button::Status::Hovered | button::Status::Pressed => (
            Color::from_rgb(0.16, 0.15, 0.24),
            ACCENT_PURPLE,
            TEXT_PRIMARY,
        ),
        button::Status::Active => (BG_CARD_ALT, BORDER_SUBTLE, TEXT_PRIMARY),
    };
    button::Style {
        background: Some(Background::Color(bg)),
        text_color,
        border: Border {
            color: border,
            width: 1.0,
            radius: 9.0.into(),
        },
        ..Default::default()
    }
}

pub fn language_picker(
    _theme: &Theme,
    status: iced::widget::pick_list::Status,
) -> iced::widget::pick_list::Style {
    iced::widget::pick_list::Style {
        text_color: TEXT_PRIMARY,
        placeholder_color: TEXT_MUTED,
        handle_color: TEXT_MUTED,
        background: BG_CARD.into(),
        border: Border {
            color: match status {
                iced::widget::pick_list::Status::Active => BORDER_SUBTLE,
                _ => ACCENT_PURPLE,
            },
            width: 1.0,
            radius: 10.0.into(),
        },
    }
}

pub fn danger_button(_theme: &Theme, status: button::Status) -> button::Style {
    let background = match status {
        button::Status::Hovered => Color::from_rgb(0.86, 0.24, 0.34),
        button::Status::Pressed => Color::from_rgb(0.68, 0.16, 0.25),
        button::Status::Disabled => Color::from_rgba(0.76, 0.20, 0.30, 0.40),
        button::Status::Active => Color::from_rgb(0.76, 0.20, 0.30),
    };
    button::Style {
        background: Some(Background::Color(background)),
        text_color: Color::WHITE,
        border: Border {
            color: Color::from_rgba(1.0, 0.45, 0.55, 0.45),
            width: 1.0,
            radius: 10.0.into(),
        },
        ..Default::default()
    }
}

pub fn language_menu(_theme: &Theme) -> iced::overlay::menu::Style {
    iced::overlay::menu::Style {
        background: BG_CARD.into(),
        border: Border {
            color: ACCENT_PURPLE,
            width: 1.0,
            radius: 10.0.into(),
        },
        text_color: TEXT_PRIMARY,
        selected_text_color: Color::WHITE,
        selected_background: Color::from_rgba(0.65, 0.35, 0.98, 0.32).into(),
        shadow: Default::default(),
    }
}
