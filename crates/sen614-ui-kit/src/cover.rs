use std::sync::OnceLock;

use iced::{
    Element, Length,
    widget::{image, image::Handle},
};

pub const PORT_COVER: &[u8] = include_bytes!("../assets/images/port-cover.jpg");

/// Shared decoded/encoded image handle for every port card.
///
/// Keeping a single handle avoids creating a new image id and re-uploading the
/// cover on every frame in both Hermes and Fusion.
pub fn handle() -> Handle {
    static HANDLE: OnceLock<Handle> = OnceLock::new();
    HANDLE
        .get_or_init(|| Handle::from_bytes(PORT_COVER))
        .clone()
}

pub fn cover_image<'a, Message: 'a>(width: Length, height: Length) -> Element<'a, Message> {
    image(handle())
        .width(width)
        .height(height)
        .content_fit(iced::ContentFit::Cover)
        .border_radius(10.0)
        .into()
}
