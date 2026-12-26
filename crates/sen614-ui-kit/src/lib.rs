pub mod cover;
pub mod desktop;
pub mod icons;
pub mod input;
pub mod legal;
pub mod music;
pub mod progress;
pub mod theme;
pub mod transition;

pub const APP_ICON: &[u8] = include_bytes!("../assets/images/app-icon.png");
pub const APP_ICON_128: &[u8] = include_bytes!("../assets/images/app-icon-128.png");
pub const APP_ICON_64: &[u8] = include_bytes!("../assets/images/app-icon-64.png");
pub const APP_ICON_256: &[u8] = include_bytes!("../assets/images/app-icon-256.png");
// Release display names (single source of truth). Internal binary/crate names
// (`victory-xmem-launcher`, `sen614-fusion`) stay stable for compatibility.
pub const HERMES_DISPLAY_NAME: &str = concat!("Sen614 ", env!("CARGO_PKG_VERSION"), " \"Hermes\"");
pub const FUSION_DISPLAY_NAME: &str = concat!(
    "Sen614 ",
    env!("CARGO_PKG_VERSION"),
    " \"Super Saiyajin 2\""
);
pub use cover::PORT_COVER;

use std::sync::OnceLock;

use iced::{
    Element, Length,
    widget::{image, image::Handle},
};

/// Shared handle for the Sen614 application icon rendered inside the UI.
pub fn app_icon<'a, Message: 'a>(size: f32) -> Element<'a, Message> {
    static HANDLE: OnceLock<Handle> = OnceLock::new();
    let handle = HANDLE.get_or_init(|| Handle::from_bytes(APP_ICON)).clone();
    image(handle)
        .width(Length::Fixed(size))
        .height(Length::Fixed(size))
        .content_fit(iced::ContentFit::Contain)
        .border_radius(size * 0.2)
        .into()
}
