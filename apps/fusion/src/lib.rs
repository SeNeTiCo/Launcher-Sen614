pub mod config;
pub mod folder_picker;
pub mod i18n;
pub mod packages;
pub mod paths;
pub mod ports;
pub mod preflight;
pub mod scripts;
pub mod settings;
pub mod tools;
pub mod ui;

pub const DISPLAY_NAME: &str = concat!(
    "Sen614 ",
    env!("CARGO_PKG_VERSION"),
    " \"Super Saiyajin 2\""
);
