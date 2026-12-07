use iced::{
    Background, Border, Color, Theme,
    widget::{button, container, text_input},
};

pub const BG_APP: Color = Color::from_rgb(0.047, 0.043, 0.067);
pub const BG_CARD: Color = Color::from_rgb(0.078, 0.071, 0.114);
pub const BG_CARD_ALT: Color = Color::from_rgb(0.075, 0.068, 0.114);
pub const BG_INPUT: Color = Color::from_rgb(0.063, 0.059, 0.098);
pub const BORDER_SUBTLE: Color = Color::from_rgb(0.153, 0.137, 0.220);
pub const ACCENT_PURPLE: Color = Color::from_rgb(0.545, 0.361, 0.965);
pub const ACCENT_LIME: Color = Color::from_rgb(0.620, 0.941, 0.102);
pub const ACCENT_LIME_HOVER: Color = Color::from_rgb(0.700, 0.980, 0.220);
pub const TEXT_PRIMARY: Color = Color::from_rgb(0.953, 0.957, 0.980);
pub const TEXT_MUTED: Color = Color::from_rgb(0.635, 0.620, 0.725);
pub const TEXT_DARK: Color = Color::from_rgb(0.055, 0.055, 0.075);
pub const DANGER_BG: Color = Color::from_rgb(0.560, 0.140, 0.200);
pub const DANGER_HOVER: Color = Color::from_rgb(0.680, 0.180, 0.250);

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

pub fn danger_button(_theme: &Theme, status: button::Status) -> button::Style {
    let (bg, text_color) = match status {
        button::Status::Disabled => (Color::from_rgb(0.24, 0.14, 0.16), TEXT_MUTED),
        button::Status::Hovered | button::Status::Pressed => (DANGER_HOVER, TEXT_PRIMARY),
        button::Status::Active => (DANGER_BG, TEXT_PRIMARY),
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

pub fn star_pill(_theme: &Theme, status: button::Status) -> button::Style {
    let (bg, border) = match status {
        button::Status::Hovered | button::Status::Pressed => {
            (Color::from_rgb(0.19, 0.14, 0.30), ACCENT_LIME)
        }
        _ => (Color::from_rgb(0.12, 0.10, 0.19), ACCENT_PURPLE),
    };
    button::Style {
        background: Some(Background::Color(bg)),
        text_color: TEXT_PRIMARY,
        border: Border {
            color: border,
            width: 1.0,
            radius: 999.0.into(),
        },
        ..Default::default()
    }
}

pub fn dark_input(_theme: &Theme, status: text_input::Status) -> text_input::Style {
    let border_color = match status {
        text_input::Status::Focused { .. } => ACCENT_PURPLE,
        text_input::Status::Hovered => Color::from_rgb(0.32, 0.28, 0.48),
        _ => BORDER_SUBTLE,
    };
    text_input::Style {
        background: Background::Color(BG_INPUT),
        border: Border {
            color: border_color,
            width: 1.0,
            radius: 8.0.into(),
        },
        icon: TEXT_MUTED,
        placeholder: TEXT_MUTED,
        value: TEXT_PRIMARY,
        selection: ACCENT_PURPLE,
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

pub fn language_menu(_theme: &Theme) -> iced::overlay::menu::Style {
    iced::overlay::menu::Style {
        background: BG_CARD.into(),
        border: Border {
            color: ACCENT_PURPLE,
            width: 1.0,
            radius: 10.0.into(),
        },
        text_color: TEXT_PRIMARY,
        selected_text_color: TEXT_PRIMARY,
        selected_background: BG_CARD_ALT.into(),
        shadow: Default::default(),
    }
}
