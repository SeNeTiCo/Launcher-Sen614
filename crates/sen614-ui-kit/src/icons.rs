use iced::{
    Element,
    widget::{row, svg, text},
};
use std::{collections::HashMap, sync::OnceLock};

pub fn icon<'a, Message: 'a>(name: &str) -> Element<'a, Message> {
    icon_sized(name, 18.0)
}

pub fn icon_sized<'a, Message: 'a>(name: &str, size: f32) -> Element<'a, Message> {
    static HANDLES: OnceLock<HashMap<&'static str, svg::Handle>> = OnceLock::new();
    let handles = HANDLES.get_or_init(|| {
        HashMap::from([
            (
                "speaker",
                svg::Handle::from_memory(include_bytes!("../assets/icons/speaker.svg").as_slice()),
            ),
            (
                "speaker-muted",
                svg::Handle::from_memory(
                    include_bytes!("../assets/icons/speaker-muted.svg").as_slice(),
                ),
            ),
            (
                "library",
                iced::widget::svg::Handle::from_memory(
                    include_bytes!("../assets/icons/library.svg").as_slice(),
                ),
            ),
            (
                "play",
                iced::widget::svg::Handle::from_memory(
                    include_bytes!("../assets/icons/play.svg").as_slice(),
                ),
            ),
            (
                "play-dark",
                iced::widget::svg::Handle::from_memory(
                    include_bytes!("../assets/icons/play-dark.svg").as_slice(),
                ),
            ),
            (
                "shader",
                iced::widget::svg::Handle::from_memory(
                    include_bytes!("../assets/icons/shader.svg").as_slice(),
                ),
            ),
            (
                "download",
                iced::widget::svg::Handle::from_memory(
                    include_bytes!("../assets/icons/download.svg").as_slice(),
                ),
            ),
            (
                "refresh",
                iced::widget::svg::Handle::from_memory(
                    include_bytes!("../assets/icons/refresh.svg").as_slice(),
                ),
            ),
            (
                "history",
                iced::widget::svg::Handle::from_memory(
                    include_bytes!("../assets/icons/history.svg").as_slice(),
                ),
            ),
            (
                "folder",
                iced::widget::svg::Handle::from_memory(
                    include_bytes!("../assets/icons/folder.svg").as_slice(),
                ),
            ),
            (
                "check",
                iced::widget::svg::Handle::from_memory(
                    include_bytes!("../assets/icons/check.svg").as_slice(),
                ),
            ),
            (
                "copy",
                iced::widget::svg::Handle::from_memory(
                    include_bytes!("../assets/icons/copy.svg").as_slice(),
                ),
            ),
            (
                "star",
                iced::widget::svg::Handle::from_memory(
                    include_bytes!("../assets/icons/star.svg").as_slice(),
                ),
            ),
            (
                "terminal",
                iced::widget::svg::Handle::from_memory(
                    include_bytes!("../assets/icons/terminal.svg").as_slice(),
                ),
            ),
            (
                "settings",
                iced::widget::svg::Handle::from_memory(
                    include_bytes!("../assets/icons/settings.svg").as_slice(),
                ),
            ),
            (
                "stop",
                iced::widget::svg::Handle::from_memory(
                    include_bytes!("../assets/icons/stop.svg").as_slice(),
                ),
            ),
            (
                "lock",
                iced::widget::svg::Handle::from_memory(
                    include_bytes!("../assets/icons/lock.svg").as_slice(),
                ),
            ),
        ])
    });
    svg(handles.get(name).unwrap_or(&handles["library"]).clone())
        .width(size)
        .height(size)
        .into()
}

pub fn label<'a, Message: 'a>(name: &str, caption: String, size: u32) -> Element<'a, Message> {
    row![icon(name), text(caption).size(size)]
        .spacing(9)
        .align_y(iced::Alignment::Center)
        .into()
}
