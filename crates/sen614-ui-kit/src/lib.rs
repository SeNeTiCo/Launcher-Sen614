pub mod cover;
pub mod icons;
pub mod input;
pub mod legal;
pub mod music;
pub mod theme;
pub mod transition;

pub const APP_ICON: &[u8] = include_bytes!("../assets/images/app-icon.png");
pub use cover::PORT_COVER;
