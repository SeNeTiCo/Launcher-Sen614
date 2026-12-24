use std::sync::OnceLock;

use iced::{
    Element, Length, Vector,
    widget::{float, image, image::Handle},
};

use crate::transition::Frame;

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
    cover_image_animated(width, height, Frame::default())
}

pub fn cover_image_animated<'a, Message: 'a>(
    width: Length,
    height: Length,
    frame: Frame,
) -> Element<'a, Message> {
    let image = image(handle())
        .width(width)
        .height(height)
        .content_fit(iced::ContentFit::Cover)
        .border_radius(10.0)
        .opacity(frame.opacity())
        .scale(frame.scale());
    let slide = frame.slide_x(72.0);
    if slide == 0.0 {
        image.into()
    } else {
        float(image)
            .translate(move |_, _| Vector::new(slide, 0.0))
            .into()
    }
}
